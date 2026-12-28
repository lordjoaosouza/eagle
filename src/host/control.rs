use super::Host;
use super::session::{Session, pick};
use super::stream::Stream;
use crate::media::audio::Encoder;
use crate::platform::{self, Input, Sink};
use crate::proto::{ClipData, Display, HostMsg, SessionReq, ViewerMsg};
use crate::{log, t, transfer};
use std::any::Any;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const CHECK_DISPLAYS_EVERY: Duration = Duration::from_secs(3);
const VIRTUAL_DISPLAY_TIMEOUT: Duration = Duration::from_secs(3);
const VIRTUAL_DISPLAY_POLL: Duration = Duration::from_millis(100);

pub struct Control<'a> {
    host: &'a Host,
    session: &'a Arc<Session>,
    stream: Stream,
    audio: Option<Box<dyn Any>>,
    input: Box<dyn Input>,
    displays: Vec<Display>,
    displays_checked: Option<Instant>,
}

impl Drop for Control<'_> {
    fn drop(&mut self) {
        self.input.release_all();
    }
}

impl<'a> Control<'a> {
    pub fn start(
        host: &'a Host,
        session: &'a Arc<Session>,
        request: SessionReq,
        displays: Vec<Display>,
        display: Display,
    ) -> Self {
        post_displays(session, &displays, &display);
        let stream = Stream::start(
            session.clone(),
            request.codecs,
            request.quality,
            display.clone(),
        );
        let mut control = Control {
            host,
            session,
            stream,
            input: platform::open_input(&display),
            audio: None,
            displays,
            displays_checked: Some(Instant::now()),
        };
        control.set_audio(request.audio);
        control
    }

    pub fn handle(&mut self, msg: ViewerMsg) {
        match msg {
            ViewerMsg::Ack(frame) => {
                self.session.acknowledged(frame);
                if let Some(v) = self.stream.video() {
                    v.poke();
                }
            }
            ViewerMsg::Keyframe => {
                if let Some(v) = self.stream.video() {
                    v.keyframe();
                }
            }
            ViewerMsg::SetDisplay(id) => self.set_display(&id),
            ViewerMsg::SetQuality(q) => self.stream.set_quality(q),
            ViewerMsg::SetAudio(on) => self.set_audio(on),
            ViewerMsg::Clip(c) => {
                if let Err(e) = self.host.clipboard.set(&c) {
                    log::report(t!("área de transferência", "clipboard"), e);
                }
            }
            ViewerMsg::PasteFiles(files) => self.paste(files),
            ViewerMsg::AddVirtual { w, h, scale } => self.add_virtual_display(w, h, scale),
            ViewerMsg::RemoveVirtual => {
                platform::remove_virtual();
                self.displays_checked = None;
            }
            ViewerMsg::Ping(sent) => {
                self.session.post(&HostMsg::Pong(sent));
                let is_recent = |at: Instant| at.elapsed() <= CHECK_DISPLAYS_EVERY;
                if !self.displays_checked.is_some_and(is_recent) {
                    self.check_displays();
                }
            }
            input => self.input.handle(&input),
        }
    }

    fn set_audio(&mut self, on: bool) {
        self.audio = None;
        if !on {
            return;
        }
        let session = self.session.clone();
        let Some(mut encoder) = Encoder::new(move |packet| session.post(&HostMsg::Audio(packet)))
        else {
            return;
        };
        match platform::start_audio(Box::new(move |samples| encoder.push(samples))) {
            Ok(a) => self.audio = Some(a),
            Err(e) => log::report(t!("áudio", "audio"), e),
        }
    }

    fn paste(&mut self, files: Vec<String>) {
        if !files.iter().all(|f| transfer::is_staged(Path::new(f))) {
            return;
        }
        let clip = ClipData {
            files,
            ..Default::default()
        };
        if self.host.clipboard.set(&clip).is_ok() {
            platform::press_paste(self.input.as_mut());
        }
    }

    fn learn_displays(&mut self, list: Vec<Display>) {
        self.displays = list;
        post_displays(self.session, &self.displays, self.stream.display());
    }

    fn show(&mut self, display: Display) {
        self.input.set_display(&display);
        self.stream.show(display);
    }

    fn set_display(&mut self, id: &str) {
        let list = platform::displays().unwrap_or_default();
        if let Some(d) = list.iter().find(|d| d.id == id).cloned() {
            self.input.release_all();
            self.show(d);
            self.learn_displays(list);
        }
    }

    fn add_virtual_display(&mut self, w: u32, h: u32, scale: f32) {
        match platform::add_virtual(w, h, scale) {
            Ok(id) => {
                let list = wait_for_display(&id);
                if let Some(d) = list.iter().find(|d| d.id == id).cloned() {
                    self.show(d);
                }
                self.learn_displays(list);
            }
            Err(e) => self.session.notice(e),
        }
    }

    fn check_displays(&mut self) {
        self.displays_checked = Some(Instant::now());
        let list = platform::displays().unwrap_or_default();
        let Some(next) = pick(&list, Some(&self.stream.display().id)) else {
            return;
        };
        if next != *self.stream.display() {
            self.show(next);
        } else if !self.stream.is_alive() {
            self.stream.restart();
        }
        if list != self.displays {
            self.learn_displays(list);
        }
    }
}

fn post_displays(session: &Session, list: &[Display], current: &Display) {
    session.post(&HostMsg::Displays {
        list: list.to_vec(),
        current: current.id.clone(),
    });
}

fn wait_for_display(id: &str) -> Vec<Display> {
    let asked = Instant::now();
    loop {
        let list = platform::displays().unwrap_or_default();
        if list.iter().any(|d| d.id == id) || asked.elapsed() > VIRTUAL_DISPLAY_TIMEOUT {
            return list;
        }
        thread::sleep(VIRTUAL_DISPLAY_POLL);
    }
}
