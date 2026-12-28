use super::session::Session;
use crate::media::quality::Limits;
use crate::platform::{self, Sink, Video, VideoConfig};
use crate::proto::{Codec, Display, Quality};
use crate::{log, msg, t};
use std::sync::Arc;

pub struct Stream {
    session: Arc<Session>,
    codecs: Vec<Codec>,
    quality: Quality,
    display: Display,
    video: Option<Box<dyn Video>>,
}

impl Stream {
    pub fn start(
        session: Arc<Session>,
        codecs: Vec<Codec>,
        quality: Quality,
        display: Display,
    ) -> Self {
        let mut stream = Stream {
            session,
            codecs,
            quality,
            display,
            video: None,
        };
        stream.restart();
        stream
    }

    pub fn display(&self) -> &Display {
        &self.display
    }

    pub fn video(&self) -> Option<&dyn Video> {
        self.video.as_deref()
    }

    pub fn is_alive(&self) -> bool {
        self.video().is_some_and(Video::is_alive)
    }

    pub fn show(&mut self, display: Display) {
        self.display = display;
        self.restart();
    }

    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
        self.restart();
    }

    pub fn restart(&mut self) {
        self.video = None;
        let limits = Limits::from(self.quality);
        self.session.start_rate(limits);
        let mut error = msg!(
            "Os dois computadores não têm um formato de vídeo em comum",
            "The two computers have no video format in common"
        );
        for &codec in &self.codecs {
            let cfg = VideoConfig {
                display: self.display.id.clone(),
                fps: limits.fps,
                codec,
                #[cfg(target_os = "macos")]
                max_width: limits.max_width,
            };
            match platform::start_video(cfg, self.session.clone()) {
                Ok(v) => {
                    self.video = Some(v);
                    return;
                }
                Err(e) => error = e,
            }
        }
        log::report(t!("vídeo", "video"), &error);
        self.session.notice(error);
    }
}
