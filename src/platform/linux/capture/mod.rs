mod buffers;
mod cursor;
mod formats;
mod stream;

use super::encode::Encoder;
use super::mutter::ScreenCast;
use crate::i18n::Msg;
use crate::platform::{Sink, Video, VideoConfig};
use crate::{log, t};
use pipewire::channel::{Sender, channel};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use stream::{Capture, Command};

struct GnomeVideo {
    commands: Sender<Command>,
    has_ended: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Video for GnomeVideo {
    fn keyframe(&self) {
        let _ = self.commands.send(Command::Keyframe);
    }

    fn poke(&self) {
        let _ = self.commands.send(Command::LookAgain);
    }

    fn is_alive(&self) -> bool {
        !self.has_ended.load(Relaxed)
    }
}

impl Drop for GnomeVideo {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn start_video(cfg: VideoConfig, sink: Arc<dyn Sink>) -> Result<Box<dyn Video>, Msg> {
    let cast = ScreenCast::open(&cfg.display)?;
    let encoder = Encoder::new(cfg.codec, cast.size, cfg.fps, sink.clone())?;
    sink.notice(Msg::default());
    let (commands, received) = channel();
    let has_ended = Arc::new(AtomicBool::new(false));
    let thread = thread::Builder::new().name("capture".into()).spawn({
        let has_ended = has_ended.clone();
        let capture = Capture {
            cast,
            encoder,
            codec: cfg.codec,
            fps: cfg.fps,
            sink,
        };
        move || {
            if let Err(e) = capture.run(received) {
                log::report(t!("captura", "capture"), e);
            }
            has_ended.store(true, Relaxed);
        }
    })?;
    Ok(Box::new(GnomeVideo {
        commands,
        has_ended,
        thread: Some(thread),
    }))
}
