mod ffmpeg;

use crate::media::picture::{Picture, Plane, Planes};
use crate::platform::NeedsKeyframe;
use crate::proto::Codec;
use openh264::formats::YUVSource;

pub enum Decoder {
    Ffmpeg(ffmpeg::Decoder),
    OpenH264(Box<openh264::decoder::Decoder>),
}

pub fn viewer_codecs() -> Vec<Codec> {
    if ffmpeg::can_decode(Codec::Hevc) {
        vec![Codec::Hevc, Codec::H264]
    } else {
        vec![Codec::H264]
    }
}

impl Decoder {
    pub fn new(codec: Codec) -> Option<Self> {
        ffmpeg::Decoder::new(codec)
            .map(Decoder::Ffmpeg)
            .or_else(|| {
                if codec != Codec::H264 {
                    return None;
                }
                let decoder = openh264::decoder::Decoder::new().ok()?;
                Some(Decoder::OpenH264(Box::new(decoder)))
            })
    }

    pub fn decode(&mut self, data: &[u8]) -> Result<Option<Picture>, NeedsKeyframe> {
        match self {
            Decoder::Ffmpeg(decoder) => decoder.decode(data),
            Decoder::OpenH264(decoder) => {
                let decoded = decoder.decode(data).map_err(|_| NeedsKeyframe)?;
                Ok(decoded.map(|yuv| copy(&yuv)))
            }
        }
    }
}

fn copy(yuv: &impl YUVSource) -> Picture {
    let (width, height) = yuv.dimensions();
    let plane = |data: &[u8], stride: usize| Plane {
        data: data.to_vec(),
        stride: stride as u32,
    };
    let (y, u, v) = yuv.strides();
    Picture {
        w: width as u32,
        h: height as u32,
        planes: Planes::I420 {
            y: plane(yuv.y(), y),
            u: plane(yuv.u(), u),
            v: plane(yuv.v(), v),
        },
    }
}
