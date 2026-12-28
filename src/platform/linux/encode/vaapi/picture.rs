use super::bits::{Element, Unit, fixed, flag, golomb};
use super::display::{Display, Handle};
use super::layout::{Id, PackedHeader, Plain, Setting, buffer};
use super::library::Failure;
use std::sync::Arc;

pub const NO_PERIODIC_KEYS: u32 = u16::MAX as u32;
pub const USUAL_QP: u8 = 26;
const UNSPECIFIED_SOURCE: u32 = 5;
const BT709: u32 = 1;
const SRGB: u32 = 13;

pub struct Picture {
    pub is_key: bool,
    pub keys_before: u32,
    pub since_key: u32,
    pub target: Id,
    pub reference: Id,
    pub output: Id,
    pub bitrate: u32,
}

#[derive(Clone, Copy)]
pub struct Dimensions {
    pub visible: (u32, u32),
    pub coded: (u32, u32),
}

impl Dimensions {
    pub fn hidden_chroma(&self) -> (u32, u32) {
        (
            (self.coded.0 - self.visible.0) / 2,
            (self.coded.1 - self.visible.1) / 2,
        )
    }

    pub fn cropping(&self) -> Vec<Element> {
        let (right, bottom) = self.hidden_chroma();
        if (right, bottom) == (0, 0) {
            return vec![("cropping_flag", flag(false))];
        }
        vec![
            ("cropping_flag", flag(true)),
            ("left_offset", golomb(0)),
            ("right_offset", golomb(right)),
            ("top_offset", golomb(0)),
            ("bottom_offset", golomb(bottom)),
        ]
    }
}

pub fn colors() -> [Element; 10] {
    [
        ("aspect_ratio_info_present_flag", flag(false)),
        ("overscan_info_present_flag", flag(false)),
        ("video_signal_type_present_flag", flag(true)),
        ("video_format", fixed(3, UNSPECIFIED_SOURCE)),
        ("video_full_range_flag", flag(false)),
        ("colour_description_present_flag", flag(true)),
        ("colour_primaries", fixed(8, BT709)),
        ("transfer_characteristics", fixed(8, SRGB)),
        ("matrix_coefficients", fixed(8, BT709)),
        ("chroma_loc_info_present_flag", flag(false)),
    ]
}

pub struct Level {
    pub code: u8,
    pub samples_per_picture: u64,
    pub samples_per_second: u64,
}

impl Level {
    pub fn smallest(levels: &[Level], size: (u32, u32), fps: u32) -> Result<u8, Failure> {
        let samples = u64::from(size.0) * u64::from(size.1);
        let fits = |level: &&Level| {
            samples <= level.samples_per_picture
                && samples * u64::from(fps) <= level.samples_per_second
        };
        let level = levels.iter().find(fits);
        level
            .map(|l| l.code)
            .ok_or(Failure::NotOffered("level for this size"))
    }
}

pub fn when(condition: bool, bits: u32) -> u32 {
    if condition { bits } else { 0 }
}

pub trait Format: Send {
    fn describe(&self, picture: &Picture, request: &mut Request) -> Result<(), Failure>;
}

pub struct Request<'a> {
    display: &'a Arc<Display>,
    context: &'a Handle,
    pub buffers: Vec<Handle>,
}

impl<'a> Request<'a> {
    pub fn new(display: &'a Arc<Display>, context: &'a Handle) -> Self {
        Request {
            display,
            context,
            buffers: vec![],
        }
    }

    pub fn add<T: Plain>(&mut self, kind: u32, content: &T) -> Result<(), Failure> {
        let buffer = self.display.buffer(self.context, kind, content)?;
        self.buffers.push(buffer);
        Ok(())
    }

    pub fn setting<T: Plain>(&mut self, kind: u32, value: T) -> Result<(), Failure> {
        self.add(buffer::SETTING, &Setting { kind, value })
    }

    pub fn header(&mut self, kind: u32, unit: &Unit) -> Result<(), Failure> {
        let header = PackedHeader {
            kind,
            bits: unit.bits,
            is_escaped: 1,
            ..PackedHeader::blank()
        };
        self.add(buffer::PACKED_HEADER, &header)?;
        let data = self
            .display
            .bytes(self.context, buffer::PACKED_HEADER_DATA, &unit.bytes)?;
        self.buffers.push(data);
        Ok(())
    }
}

pub mod header {
    pub const SEQUENCE: u32 = 1;
    pub const PICTURE: u32 = 2;
    pub const SLICE: u32 = 3;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_smallest_level_that_fits() {
        let level = |code, samples_per_picture, samples_per_second| Level {
            code,
            samples_per_picture,
            samples_per_second,
        };
        let levels = [
            level(1, 100, 1000),
            level(2, 100, 2000),
            level(3, 400, 9000),
        ];
        let smallest = |size, fps| Level::smallest(&levels, size, fps).ok();
        assert_eq!(smallest((10, 10), 10), Some(1));
        assert_eq!(smallest((10, 10), 11), Some(2));
        assert_eq!(smallest((20, 20), 10), Some(3));
        assert_eq!(smallest((20, 21), 10), None);
    }
}
