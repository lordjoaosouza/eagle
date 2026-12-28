mod bits;
mod convert;
mod display;
mod h264;
mod hevc;
mod layout;
mod library;
mod picture;
#[cfg(test)]
mod tests;

use super::{Frame, even};
use crate::platform::Sink;
use crate::proto::Codec;
use crate::{log, t};
use convert::Converter;
use display::{Display, Handle, render_nodes};
use h264::H264;
use hevc::Hevc;
use layout::{
    CONSTANT_BITRATE, ConfigAttribute, DecoderBuffer, FrameRate, NV12, PACKED_PICTURE,
    PACKED_SEQUENCE, PACKED_SLICE, Plain, RateControl, SurfaceAttribute, VARIABLE_BITRATE, YUV420,
    attribute, entrypoint, profile, setting, surface_attribute,
};
use library::Failure;
use picture::{Dimensions, Format, Picture, Request};
use std::path::Path;
use std::sync::Arc;

const NEEDED_HEADERS: u32 = PACKED_SEQUENCE | PACKED_PICTURE | PACKED_SLICE;
const BUFFERED_MS: u32 = 200;

pub struct HardwareEncoder {
    codec: Codec,
    fps: u32,
    size: (u32, u32),
    format: Box<dyn Format>,
    converter: Converter,
    context: Handle,
    _config: Handle,
    input: Handle,
    kept: [Handle; 2],
    output: Handle,
    keys: u32,
    since_key: u32,
    bitrate: Option<u32>,
    display: Arc<Display>,
    sink: Arc<dyn Sink>,
}

impl HardwareEncoder {
    pub fn new(codec: Codec, size: (u32, u32), fps: u32, sink: Arc<dyn Sink>) -> Option<Self> {
        let mut failure = Failure::NotOffered("graphics card");
        for node in render_nodes() {
            match Self::open(&node, codec, even(size), fps, sink.clone()) {
                Ok(encoder) => return Some(encoder),
                Err(e) => failure = e,
            }
        }
        report(failure);
        None
    }

    fn open(
        node: &Path,
        codec: Codec,
        size: (u32, u32),
        fps: u32,
        sink: Arc<dyn Sink>,
    ) -> Result<Self, Failure> {
        let display = Display::open(node)?;
        let profile = match codec {
            Codec::H264 => profile::H264_HIGH,
            Codec::Hevc => profile::HEVC_MAIN,
        };
        let (entrypoint, rate_control) = offered(&display, profile, size)?;
        let attributes = [
            (attribute::SURFACE_FORMAT, YUV420),
            (attribute::RATE_CONTROL, rate_control),
            (attribute::PACKED_HEADERS, NEEDED_HEADERS),
        ]
        .map(|(kind, value)| ConfigAttribute { kind, value });
        let config = display.config(profile, entrypoint, &attributes)?;

        let (across, down) = display.alignment(&config);
        let align = |length: u32, step: u32| length.next_multiple_of(step.max(h264::BLOCK));
        let dimensions = Dimensions {
            visible: size,
            coded: (align(size.0, across), align(size.1, down)),
        };
        let format: Box<dyn Format> = match codec {
            Codec::H264 => Box::new(H264::new(dimensions, fps)?),
            Codec::Hevc => Box::new(Hevc::new(&display, entrypoint, dimensions, fps)?),
        };

        let nv12 = SurfaceAttribute::integer(surface_attribute::PIXEL_FORMAT, NV12 as i32);
        let surface = || display.surface(YUV420, dimensions.coded, &mut [nv12]);
        let (input, kept) = (surface()?, [surface()?, surface()?]);
        let context = display.context(
            &config,
            dimensions.coded,
            &[input.id, kept[0].id, kept[1].id],
        )?;
        let uncompressed = dimensions.coded.0 as usize * dimensions.coded.1 as usize * 3 / 2;
        Ok(HardwareEncoder {
            codec,
            fps,
            size,
            format,
            converter: Converter::new(&display, size, dimensions.coded)?,
            output: display.coded_buffer(&context, uncompressed)?,
            context,
            _config: config,
            input,
            kept,
            keys: 0,
            since_key: 0,
            bitrate: None,
            display,
            sink,
        })
    }

    pub fn encode(&mut self, frame: &Frame, key: bool) -> bool {
        let is_key = key || self.keys == 0;
        match self.packet(frame, is_key) {
            Ok(data) => {
                self.sink.packet(self.codec, is_key, self.size, data);
                true
            }
            Err(failure) => {
                report(failure);
                false
            }
        }
    }

    fn packet(&mut self, frame: &Frame, is_key: bool) -> Result<Vec<u8>, Failure> {
        self.converter.convert(frame, &self.input)?;
        self.since_key = if is_key { 0 } else { self.since_key + 1 };
        let bitrate = self.sink.bitrate();
        let [target, reference] = &self.kept;
        let picture = Picture {
            is_key,
            keys_before: self.keys,
            since_key: self.since_key,
            target: target.id,
            reference: reference.id,
            output: self.output.id,
            bitrate,
        };
        let mut request = Request::new(&self.display, &self.context);
        self.format.describe(&picture, &mut request)?;
        if is_key || self.bitrate != Some(bitrate) {
            ask_for_bitrate(&mut request, bitrate, self.fps)?;
            self.bitrate = Some(bitrate);
        }
        self.display
            .run(&self.context, &self.input, &request.buffers)?;
        self.display.wait(&self.input)?;
        self.kept.swap(0, 1);
        self.keys += u32::from(is_key);
        self.display.coded_bytes(&self.output)
    }
}

fn report(failure: Failure) {
    log::report(t!("codificador de vídeo", "video encoder"), failure);
}

fn offered(
    display: &Display,
    profile: i32,
    (width, height): (u32, u32),
) -> Result<(u32, u32), Failure> {
    let ask = |entrypoint, kind| display.attribute(profile, entrypoint, kind);
    let entrypoint = [entrypoint::ENCODE, entrypoint::ENCODE_LOW_POWER]
        .into_iter()
        .find(|e| ask(*e, attribute::SURFACE_FORMAT).is_some_and(|f| f & YUV420 != 0))
        .ok_or(Failure::NotOffered("encoder for this format"))?;
    let ask = |kind| ask(entrypoint, kind);
    let fits = |length, limit| ask(limit).is_none_or(|most| length <= most);
    if !fits(width, attribute::MAX_WIDTH) || !fits(height, attribute::MAX_HEIGHT) {
        return Err(Failure::NotOffered("encoder for this size"));
    }
    if ask(attribute::PACKED_HEADERS).unwrap_or(0) & NEEDED_HEADERS != NEEDED_HEADERS {
        return Err(Failure::NotOffered("control over the video headers"));
    }
    let modes = ask(attribute::RATE_CONTROL).unwrap_or(0);
    let rate_control = [CONSTANT_BITRATE, VARIABLE_BITRATE]
        .into_iter()
        .find(|mode| modes & mode != 0)
        .ok_or(Failure::NotOffered("control over the bitrate"))?;
    Ok((entrypoint, rate_control))
}

fn ask_for_bitrate(request: &mut Request, bitrate: u32, fps: u32) -> Result<(), Failure> {
    let buffered = (u64::from(bitrate) * u64::from(BUFFERED_MS) / 1000) as u32;
    request.setting(
        setting::FRAME_RATE,
        FrameRate {
            frames_per_second: fps,
            ..FrameRate::blank()
        },
    )?;
    request.setting(
        setting::RATE_CONTROL,
        RateControl {
            bits_per_second: bitrate,
            target_percentage: 100,
            window_ms: BUFFERED_MS,
            flags: RateControl::NEVER_PAD,
            ..RateControl::blank()
        },
    )?;
    request.setting(
        setting::DECODER_BUFFER,
        DecoderBuffer {
            bits: buffered,
            initial_bits: buffered / 2,
            ..DecoderBuffer::blank()
        },
    )
}
