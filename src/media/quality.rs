use crate::proto::Quality;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub fps: u32,
    pub max_width: Option<u32>,
    pub floor: u32,
    pub start: u32,
    pub ceiling: u32,
}

impl From<Quality> for Limits {
    fn from(quality: Quality) -> Self {
        match quality {
            Quality::Auto => Limits {
                fps: 60,
                max_width: None,
                floor: 800_000,
                start: 8_000_000,
                ceiling: 30_000_000,
            },
            Quality::Max => Limits {
                fps: 60,
                max_width: None,
                floor: 3_000_000,
                start: 40_000_000,
                ceiling: 90_000_000,
            },
            Quality::Saver => Limits {
                fps: 20,
                max_width: Some(1600),
                floor: 400_000,
                start: 2_000_000,
                ceiling: 2_000_000,
            },
        }
    }
}
