mod software;
mod vaapi;

use crate::i18n::Msg;
use crate::msg;
use crate::platform::Sink;
use crate::proto::Codec;
use software::SoftwareEncoder;
use std::sync::Arc;
use vaapi::HardwareEncoder;

pub enum Source<'a> {
    DmaBuf { fd: i32, number: u64, modifier: u64 },
    Memory(&'a [u8]),
}

pub struct Frame<'a> {
    pub size: (u32, u32),
    pub stride: u32,
    pub source: Source<'a>,
}

enum Kind {
    Hardware(Box<HardwareEncoder>),
    Software(SoftwareEncoder),
}

pub struct Encoder {
    kind: Kind,
    pub size: (u32, u32),
}

fn even((width, height): (u32, u32)) -> (u32, u32) {
    (width & !1, height & !1)
}

impl Encoder {
    pub fn new(codec: Codec, size: (u32, u32), fps: u32, sink: Arc<dyn Sink>) -> Result<Self, Msg> {
        let kind = HardwareEncoder::new(codec, size, fps, sink.clone())
            .map(|encoder| Kind::Hardware(Box::new(encoder)))
            .or_else(|| {
                let software =
                    (codec == Codec::H264).then(|| SoftwareEncoder::new(size, fps, sink));
                software.flatten().map(Kind::Software)
            })
            .ok_or_else(|| {
                msg!(
                    "A placa de vídeo desse computador não codifica nesse formato",
                    "That computer's graphics card cannot encode this format"
                )
            })?;
        Ok(Encoder { kind, size })
    }

    pub fn is_hardware(&self) -> bool {
        matches!(self.kind, Kind::Hardware(_))
    }

    pub fn encode(&mut self, frame: &Frame, key: bool) -> bool {
        match (&mut self.kind, &frame.source) {
            (Kind::Hardware(encoder), _) => encoder.encode(frame, key),
            (Kind::Software(encoder), Source::Memory(bgrx)) => {
                encoder.encode(bgrx, frame.stride as usize, key)
            }
            (Kind::Software(_), Source::DmaBuf { .. }) => false,
        }
    }
}
