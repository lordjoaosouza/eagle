use super::connection::{Change, Connection};
use crate::media::picture::Picture;
use crate::platform::Decoder;
use crate::proto::{Codec, VideoFrame, ViewerMsg};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const ASK_FOR_KEYFRAME_EVERY: Duration = Duration::from_millis(250);
const MEASURE_WINDOW: Duration = Duration::from_secs(1);
const MEGABITS_PER_BYTE: f32 = 8.0 / 1e6;

#[derive(Default)]
struct VideoDecoder {
    open: Option<(Codec, Decoder)>,
    has_reference: bool,
}

impl VideoDecoder {
    fn decode(&mut self, frame: &VideoFrame) -> Option<Picture> {
        if self.open.as_ref().is_none_or(|(c, _)| *c != frame.codec) {
            self.open = Decoder::new(frame.codec).map(|d| (frame.codec, d));
            self.has_reference = false;
        }
        let (_, decoder) = self.open.as_mut()?;
        if !frame.key && !self.has_reference {
            return None;
        }
        let decoded = decoder.decode(&frame.data);
        self.has_reference = decoded.is_ok();
        let mut picture = decoded.ok()??;
        picture.w = picture.w.min(frame.w.into());
        picture.h = picture.h.min(frame.h.into());
        Some(picture)
    }
}

struct Measure {
    started: Instant,
    pictures: u32,
    bytes: usize,
    busy: Duration,
}

impl Measure {
    fn new() -> Self {
        Measure {
            started: Instant::now(),
            pictures: 0,
            bytes: 0,
            busy: Duration::ZERO,
        }
    }

    fn fps(&self, seconds: f32) -> u32 {
        (self.pictures as f32 / seconds).round() as u32
    }

    fn mbps(&self, seconds: f32) -> f32 {
        self.bytes as f32 * MEGABITS_PER_BYTE / seconds
    }

    fn decode_ms(&self) -> f32 {
        self.busy.as_secs_f32() * 1000.0 / self.pictures.max(1) as f32
    }
}

impl Connection {
    pub(super) fn decode_frames(&self, frames: Receiver<VideoFrame>) {
        let mut decoder = VideoDecoder::default();
        let mut keyframe_asked: Option<Instant> = None;
        let mut measure = Measure::new();
        for frame in frames {
            let began = Instant::now();
            let picture = decoder.decode(&frame);
            measure.busy += began.elapsed();
            measure.bytes += frame.data.len();
            measure.pictures += u32::from(picture.is_some());

            self.send(ViewerMsg::Ack(frame.seq));
            let asked_recently =
                keyframe_asked.is_some_and(|t| t.elapsed() <= ASK_FOR_KEYFRAME_EVERY);
            if !decoder.has_reference && !asked_recently {
                keyframe_asked = Some(Instant::now());
                self.send(ViewerMsg::Keyframe);
            }
            if let Some(picture) = picture {
                self.show(picture, frame.codec);
            }
            if measure.started.elapsed() > MEASURE_WINDOW {
                self.publish(&measure);
                measure = Measure::new();
            }
        }
    }

    fn show(&self, picture: Picture, codec: Codec) {
        self.change(Change::Picture, |s| {
            s.stats.w = picture.w;
            s.stats.h = picture.h;
            s.stats.codec = Some(codec);
            s.picture = Some(picture);
        });
    }

    fn publish(&self, measure: &Measure) {
        let seconds = measure.started.elapsed().as_secs_f32();
        let round_trip = self.round_trip();
        let mut state = self.state.lock().unwrap();
        state.stats.fps = measure.fps(seconds);
        state.stats.mbps = measure.mbps(seconds);
        state.stats.rtt_ms = round_trip.as_millis() as u32;
        state.stats.decode_ms = measure.decode_ms();
    }
}
