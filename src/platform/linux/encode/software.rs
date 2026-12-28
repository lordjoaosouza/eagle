use super::even;
use crate::media::annexb::nal_units;
use crate::platform::Sink;
use crate::proto::Codec;
use openh264::OpenH264API;
use openh264::encoder::{BitRate, Encoder, EncoderConfig, FrameRate, UsageType};
use openh264::formats::YUVBuffer;
use std::sync::Arc;

const PIXEL_BYTES: usize = 4;
const NAL_TYPE_MASK: u8 = 0x1f;
const KEYFRAME_NAL: u8 = 5;

pub struct SoftwareEncoder {
    encoder: Box<Encoder>,
    bitrate: u32,
    fps: u32,
    size: (u32, u32),
    i420: Vec<u8>,
    sink: Arc<dyn Sink>,
}

fn new_encoder(bitrate: u32, fps: u32) -> Option<Box<Encoder>> {
    let config = EncoderConfig::new()
        .bitrate(BitRate::from_bps(bitrate))
        .max_frame_rate(FrameRate::from_hz(fps as f32))
        .usage_type(UsageType::ScreenContentRealTime)
        .skip_frames(false);
    let encoder = Encoder::with_api_config(OpenH264API::from_source(), config);
    encoder.ok().map(Box::new)
}

impl SoftwareEncoder {
    pub fn new(size: (u32, u32), fps: u32, sink: Arc<dyn Sink>) -> Option<Self> {
        let bitrate = sink.bitrate();
        Some(SoftwareEncoder {
            encoder: new_encoder(bitrate, fps)?,
            bitrate,
            fps,
            size: even(size),
            i420: vec![],
            sink,
        })
    }

    pub fn encode(&mut self, bgrx: &[u8], stride: usize, mut key: bool) -> bool {
        let bitrate = self.sink.bitrate();
        if bitrate.abs_diff(self.bitrate) > self.bitrate / 4 {
            let Some(encoder) = new_encoder(bitrate, self.fps) else {
                return false;
            };
            (self.encoder, self.bitrate, key) = (encoder, bitrate, true);
        }
        if key {
            self.encoder.force_intra_frame();
        }
        let (width, height) = (self.size.0 as usize, self.size.1 as usize);
        bgrx_to_i420(bgrx, stride, (width, height), &mut self.i420);
        let picture = YUVBuffer::from_vec(std::mem::take(&mut self.i420), width, height);
        let Ok(stream) = self.encoder.encode(&picture) else {
            return false;
        };
        let data = stream.to_vec();
        if !data.is_empty() {
            let is_key = nal_units(&data)
                .filter_map(|unit| unit.first())
                .any(|header| header & NAL_TYPE_MASK == KEYFRAME_NAL);
            self.sink.packet(Codec::H264, is_key, self.size, data);
        }
        true
    }
}

fn bgrx_to_i420(bgrx: &[u8], stride: usize, (width, height): (usize, usize), out: &mut Vec<u8>) {
    out.resize(width * height * 3 / 2, 0);
    let (y, uv) = out.split_at_mut(width * height);
    let (u, v) = uv.split_at_mut(width * height / 4);
    let rows: Vec<&[[u8; PIXEL_BYTES]]> = bgrx
        .chunks(stride)
        .take(height)
        .map(|row| row[..width * PIXEL_BYTES].as_chunks().0)
        .collect();
    for (luma, row) in y.chunks_exact_mut(width).zip(&rows) {
        for (out, [b, g, r, _]) in luma.iter_mut().zip(*row) {
            let [b, g, r] = [*b, *g, *r].map(u32::from);
            *out = ((47 * r + 157 * g + 16 * b + 4224) >> 8) as u8;
        }
    }
    let chroma = u
        .chunks_exact_mut(width / 2)
        .zip(v.chunks_exact_mut(width / 2));
    for ((u, v), pair) in chroma.zip(rows.as_chunks::<2>().0) {
        let blocks = pair[0]
            .as_chunks::<2>()
            .0
            .iter()
            .zip(pair[1].as_chunks::<2>().0);
        for ((u, v), (above, below)) in u.iter_mut().zip(v).zip(blocks) {
            let average = |channel: usize| {
                let pixels = above.iter().chain(below);
                pixels.map(|p| i32::from(p[channel])).sum::<i32>() / 4
            };
            let (b, g, r) = (average(0), average(1), average(2));
            *u = ((-26 * r - 87 * g + 112 * b + 32896) >> 8) as u8;
            *v = ((112 * r - 102 * g - 10 * b + 32896) >> 8) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Msg;
    use crate::proto::CursorShape;
    use std::sync::Mutex;

    #[test]
    fn colors() {
        let mut out = vec![];
        for (bgrx, want) in [
            ([255, 255, 255, 0], [235, 128, 128]),
            ([0, 0, 0, 0], [16, 128, 128]),
            ([0, 0, 255, 0], [63, 102, 240]),
        ] {
            bgrx_to_i420(&bgrx.repeat(16), 16, (4, 4), &mut out);
            for (at, want) in [0, 16, 20].into_iter().zip(want) {
                assert!(out[at].abs_diff(want) <= 1, "{bgrx:?}: {out:?}");
            }
        }
    }

    #[test]
    fn chroma_is_the_average_of_four_pixels() {
        let (black, white) = ([0, 0, 0, 0], [255, 255, 255, 0]);
        let blue = [255, 0, 0, 0];
        let padding = [9; 4];
        let rows = [blue, blue, white, black, padding].concat();
        let mut out = vec![];
        bgrx_to_i420(&rows.repeat(2), 20, (4, 2), &mut out);
        assert_eq!(out.len(), 12);
        assert_eq!(out[..4], out[4..8]);
        let (u, v) = ([out[8], out[9]], [out[10], out[11]]);
        assert!(u[0] > 230 && v[0] < 128);
        assert_eq!((u[1], v[1]), (128, 128));
    }

    #[derive(Default)]
    struct Collect(Mutex<Vec<(bool, (u32, u32))>>);

    impl Sink for Collect {
        fn has_room(&self) -> bool {
            true
        }
        fn bitrate(&self) -> u32 {
            2_000_000
        }
        fn packet(&self, _: Codec, key: bool, size: (u32, u32), _: Vec<u8>) {
            self.0.lock().unwrap().push((key, size));
        }
        fn cursor(&self, _: Option<CursorShape>) {}
        fn notice(&self, _: Msg) {}
    }

    #[test]
    fn sends_keyframes_when_asked() {
        let sink = Arc::new(Collect::default());
        let mut encoder = SoftwareEncoder::new((65, 48), 30, sink.clone()).unwrap();
        let picture = [120u8; 65 * 4 * 48];
        for key in [true, false, true] {
            assert!(encoder.encode(&picture, 65 * 4, key));
        }
        let size = (64, 48);
        assert_eq!(
            *sink.0.lock().unwrap(),
            [(true, size), (false, size), (true, size)]
        );
    }
}
