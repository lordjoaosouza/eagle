use super::pods::{OwnedPod, id, property};
use crate::i18n::Msg;
use crate::media::audio::{CHANNELS, JitterBuffer, SAMPLE_RATE};
use crate::platform::AudioCallback;
use crate::{log, t};
use pipewire as pw;
use pw::buffer::Buffer;
use pw::spa::pod::{Value, ValueArray};
use pw::spa::sys::*;
use pw::spa::utils::{Direction, Id};
use pw::stream::{Stream, StreamBox, StreamFlags};
use std::any::Any;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

const SAMPLE_BYTES: usize = size_of::<f32>();
const FRAME_BYTES: usize = SAMPLE_BYTES * CHANNELS;
const FRAMES_AT_ONCE: usize = SAMPLE_RATE as usize / 100;

struct Running {
    stop: pw::channel::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn start(
    direction: Direction,
    each_buffer: impl FnMut(&mut Buffer<'_>) + Send + 'static,
) -> Result<Running, Msg> {
    let (stop, stopped) = pw::channel::channel();
    let thread = thread::Builder::new().name("audio".into()).spawn(move || {
        if let Err(e) = run(direction, each_buffer, stopped) {
            log::report(t!("áudio", "audio"), e);
        }
    })?;
    Ok(Running {
        stop,
        thread: Some(thread),
    })
}

fn run(
    direction: Direction,
    mut each_buffer: impl FnMut(&mut Buffer<'_>) + 'static,
    stopped: pw::channel::Receiver<()>,
) -> Result<(), pw::Error> {
    pw::init();
    let main = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&main, None)?;
    let core = context.connect_rc(None)?;
    let _stopped = stopped.attach(main.loop_(), {
        let main = main.clone();
        move |()| main.quit()
    });
    let is_capture = direction == Direction::Input;
    let stream = StreamBox::new(&core, "eagle-audio", properties(is_capture))?;
    let on_process = RefCell::new(move |stream: &Stream| {
        while let Some(mut buffer) = stream.dequeue_buffer() {
            each_buffer(&mut buffer);
            if !is_capture {
                break;
            }
        }
    });
    let _listener = stream
        .add_local_listener::<()>()
        .process(move |stream, ()| (on_process.borrow_mut())(stream))
        .register()?;
    stream.connect(
        direction,
        None,
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
        &mut [stereo_format().as_pod()],
    )?;
    main.run();
    Ok(())
}

fn properties(is_capture: bool) -> pw::properties::PropertiesBox {
    let mut properties = pw::properties::properties! {
        *pw::keys::MEDIA_TYPE => "Audio",
        *pw::keys::MEDIA_ROLE => "Screen",
        *pw::keys::NODE_LATENCY => format!("{FRAMES_AT_ONCE}/{SAMPLE_RATE}"),
    };
    if is_capture {
        properties.insert(*pw::keys::MEDIA_CATEGORY, "Capture");
        properties.insert(*pw::keys::STREAM_CAPTURE_SINK, "true");
    } else {
        properties.insert(*pw::keys::MEDIA_CATEGORY, "Playback");
    }
    properties
}

fn stereo_format() -> OwnedPod {
    let positions = vec![Id(SPA_AUDIO_CHANNEL_FL), Id(SPA_AUDIO_CHANNEL_FR)];
    OwnedPod::object(
        SPA_TYPE_OBJECT_Format,
        SPA_PARAM_EnumFormat,
        vec![
            property(SPA_FORMAT_mediaType, id(SPA_MEDIA_TYPE_audio)),
            property(SPA_FORMAT_mediaSubtype, id(SPA_MEDIA_SUBTYPE_raw)),
            property(SPA_FORMAT_AUDIO_format, id(SPA_AUDIO_FORMAT_F32_LE)),
            property(SPA_FORMAT_AUDIO_rate, Value::Int(SAMPLE_RATE as i32)),
            property(SPA_FORMAT_AUDIO_channels, Value::Int(CHANNELS as i32)),
            property(
                SPA_FORMAT_AUDIO_position,
                Value::ValueArray(ValueArray::Id(positions)),
            ),
        ],
    )
}

pub fn start_audio(mut callback: AudioCallback) -> Result<Box<dyn Any>, Msg> {
    let mut samples = vec![];
    let capture = start(Direction::Input, move |buffer| {
        let Some(data) = buffer.datas_mut().first_mut() else {
            return;
        };
        let start = data.chunk().offset() as usize;
        let end = start + data.chunk().size() as usize;
        if let Some(bytes) = data.data().and_then(|d| d.get(start..end)) {
            let words = bytes.as_chunks::<SAMPLE_BYTES>().0;
            samples.clear();
            samples.extend(words.iter().map(|w| f32::from_le_bytes(*w)));
            callback(&samples);
        }
    })?;
    Ok(Box::new(capture))
}

pub struct Player {
    jitter: Arc<Mutex<JitterBuffer>>,
    _stream: Running,
}

impl Player {
    pub fn new() -> Option<Player> {
        let jitter = Arc::new(Mutex::new(JitterBuffer::default()));
        let source = jitter.clone();
        let mut samples = vec![];
        let stream = start(Direction::Output, move |buffer| {
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            let Some(out) = data.data() else { return };
            let frames = (out.len() / FRAME_BYTES).min(FRAMES_AT_ONCE);
            samples.resize(frames * CHANNELS, 0.0);
            source.lock().unwrap().pull(&mut samples);
            for (word, sample) in out.as_chunks_mut().0.iter_mut().zip(&samples) {
                *word = sample.to_le_bytes();
            }
            let chunk = data.chunk_mut();
            *chunk.offset_mut() = 0;
            *chunk.stride_mut() = FRAME_BYTES as i32;
            *chunk.size_mut() = (frames * FRAME_BYTES) as u32;
        });
        Some(Player {
            jitter,
            _stream: stream.ok()?,
        })
    }

    pub fn push(&self, samples: &[f32]) {
        self.jitter.lock().unwrap().push(samples);
    }
}
