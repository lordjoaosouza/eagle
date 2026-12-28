use super::buffers::{Buffers, Format};
use super::formats::{offers, wanted_buffers, wanted_cursor};
use crate::i18n::Msg;
use crate::media::pacer::{Action, Pacer};
use crate::platform::Sink;
use crate::platform::imp::encode::{Encoder, Source};
use crate::platform::imp::mutter::ScreenCast;
use crate::platform::imp::pods::OwnedPod;
use crate::proto::Codec;
use crate::{log, msg, t};
use pipewire as pw;
use pw::loop_::Timeout;
use pw::spa::param::video::VideoInfoRaw;
use pw::spa::pod::Pod;
use pw::spa::sys::{SPA_FORMAT_VIDEO_modifier, SPA_PARAM_Format, spa_pod_find_prop};
use pw::spa::utils::Direction;
use pw::stream::{Stream, StreamBox, StreamFlags, StreamState};
use std::cell::RefCell;
use std::ptr::null;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

const IDLE_WAIT: Duration = Duration::from_millis(500);
const SHORTEST_WAIT: Duration = Duration::from_millis(1);

static DMABUF_FAILED: AtomicBool = AtomicBool::new(false);

pub enum Command {
    Keyframe,
    LookAgain,
    Stop,
}

pub struct Capture {
    pub cast: ScreenCast,
    pub encoder: Encoder,
    pub codec: Codec,
    pub fps: u32,
    pub sink: Arc<dyn Sink>,
}

struct State {
    pacer: Pacer,
    buffers: Buffers,
    must_stop: bool,
    has_failed: bool,
}

impl From<pw::Error> for Msg {
    fn from(e: pw::Error) -> Self {
        msg!("O PipeWire falhou: {e}", "PipeWire failed: {e}")
    }
}

impl Capture {
    pub fn run(self, commands: pw::channel::Receiver<Command>) -> Result<(), Msg> {
        pw::init();
        let main = pw::main_loop::MainLoopRc::new(None)?;
        let context = pw::context::ContextRc::new(&main, None)?;
        let core = context.connect_rc(None)?;
        let state = Rc::new(RefCell::new(State {
            pacer: Pacer::new(self.fps, Instant::now()),
            buffers: Buffers::new(self.sink.clone()),
            must_stop: false,
            has_failed: false,
        }));
        let _commands = commands.attach(main.loop_(), {
            let state = state.clone();
            move |command| match command {
                Command::Keyframe => state.borrow_mut().pacer.want_key(),
                Command::LookAgain => {}
                Command::Stop => state.borrow_mut().must_stop = true,
            }
        });
        let stream = StreamBox::new(
            &core,
            "eagle-screen",
            pw::properties::properties! {
                *pw::keys::MEDIA_TYPE => "Video",
                *pw::keys::MEDIA_CATEGORY => "Capture",
                *pw::keys::MEDIA_ROLE => "Screen",
            },
        )?;
        let _listener = listen(&stream, &state)?;
        let allow_dmabuf = self.encoder.is_hardware() && !DMABUF_FAILED.load(Relaxed);
        let offers = offers(allow_dmabuf);
        let mut offers: Vec<&Pod> = offers.iter().map(OwnedPod::as_pod).collect();
        stream.connect(
            Direction::Input,
            Some(self.cast.node),
            StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
            &mut offers,
        )?;
        let result = self.encode_until_stopped(&main, &state);
        let _ = stream.disconnect();
        result
    }

    fn encode_until_stopped(
        mut self,
        main: &pw::main_loop::MainLoopRc,
        state: &RefCell<State>,
    ) -> Result<(), Msg> {
        let mut wait = IDLE_WAIT;
        loop {
            main.loop_().iterate(Timeout::Finite(wait));
            let mut state = state.borrow_mut();
            if state.must_stop {
                return Ok(());
            }
            if state.has_failed || self.cast.is_closed() {
                return Err(msg!(
                    "o GNOME encerrou a captura",
                    "GNOME ended the capture"
                ));
            }
            wait = match state.pacer.poll(Instant::now(), self.sink.has_room()) {
                Action::Idle => IDLE_WAIT,
                Action::Wait(delay) => {
                    Duration::from_millis(delay.as_millis() as u64).max(SHORTEST_WAIT)
                }
                Action::Encode { key } => {
                    self = self.encode(&state.buffers, key)?;
                    Duration::ZERO
                }
            };
        }
    }

    fn encode(mut self, buffers: &Buffers, key: bool) -> Result<Self, Msg> {
        let Some(frame) = buffers.newest_frame() else {
            return Ok(self);
        };
        if frame.size != self.encoder.size {
            drop(self.encoder);
            self.encoder = Encoder::new(self.codec, frame.size, self.fps, self.sink.clone())?;
        }
        if self.encoder.encode(&frame, key) {
            return Ok(self);
        }
        if matches!(frame.source, Source::DmaBuf { .. }) {
            DMABUF_FAILED.store(true, Relaxed);
            log::report(
                t!("captura", "capture"),
                t!(
                    "sem DMA-BUF, usando memória comum",
                    "no DMA-BUF, using shared memory"
                ),
            );
        }
        Err(msg!("o codificador falhou", "the encoder failed"))
    }
}

fn listen(
    stream: &Stream,
    state: &Rc<RefCell<State>>,
) -> Result<pw::stream::StreamListener<Rc<RefCell<State>>>, pw::Error> {
    stream
        .add_local_listener_with_user_data(state.clone())
        .state_changed(|_, state, _, new| {
            if matches!(new, StreamState::Error(_) | StreamState::Unconnected)
                && let Ok(mut state) = state.try_borrow_mut()
            {
                state.has_failed = true;
            }
        })
        .param_changed(|stream, state, id, param| {
            if id == SPA_PARAM_Format
                && let Some(format) = param.and_then(negotiated_format)
            {
                state.borrow_mut().buffers.format = Some(format);
                let is_dmabuf = format.dmabuf_modifier.is_some();
                let (buffers, cursor) = (wanted_buffers(is_dmabuf), wanted_cursor());
                let _ = stream.update_params(&mut [buffers.as_pod(), cursor.as_pod()]);
            }
        })
        .add_buffer(|_, state, buffer| state.borrow_mut().buffers.number(buffer))
        .remove_buffer(|_, state, buffer| {
            let mut state = state.borrow_mut();
            if state.buffers.forget(buffer) {
                state.pacer.reset();
            }
        })
        .process(|stream, state| {
            let mut state = state.borrow_mut();
            if state.buffers.take_newest(stream) {
                state.pacer.frame();
            }
        })
        .register()
}

fn negotiated_format(param: &Pod) -> Option<Format> {
    let mut info = VideoInfoRaw::default();
    info.parse(param).ok()?;
    let modifier =
        unsafe { spa_pod_find_prop(param.as_raw_ptr(), null(), SPA_FORMAT_VIDEO_modifier) };
    Some(Format {
        size: (info.size().width, info.size().height),
        dmabuf_modifier: (!modifier.is_null()).then(|| info.modifier()),
    })
}
