use crate::logos;
use crate::proto::Os;
use objc2_foundation::NSBundle;
use std::path::PathBuf;

pub const ICON_FILE: &str = "/.VolumeIcon.icns";
pub const FLAGS_FILE: &str = "/._.";

const FLAGS_SIZE: usize = 4096;

pub fn logo(os: Os) -> Option<Vec<u8>> {
    let resources = NSBundle::mainBundle().resourcePath()?;
    let file = format!("{}.icns", logos::host_name(os));
    std::fs::read(PathBuf::from(resources.to_string()).join(file)).ok()
}

pub fn has_custom_icon() -> Vec<u8> {
    const FINDER_INFO_AT: u8 = 0x32;
    const FINDER_INFO_SIZE: [u8; 2] = [0x0e, 0xb0];
    const RESOURCE_FORK_AT: [u8; 2] = [0x0e, 0xe2];
    const RESOURCE_FORK_SIZE: [u8; 2] = [1, 0x1e];
    const CUSTOM_ICON: u8 = 0x04;
    const EMPTY_RESOURCE_MAP: [u8; 16] = [0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0x1e];

    let mut file = vec![0u8; FLAGS_SIZE];
    let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
    let entry = |id: u8, at: [u8; 2], size: [u8; 2]| {
        [0, 0, 0, id, 0, 0, at[0], at[1], 0, 0, size[0], size[1]]
    };
    put(0, &[0, 5, 22, 7, 0, 2, 0, 0]);
    put(8, b"Mac OS X        ");
    put(24, &[0, 2]);
    put(26, &entry(9, [0, FINDER_INFO_AT], FINDER_INFO_SIZE));
    put(38, &entry(2, RESOURCE_FORK_AT, RESOURCE_FORK_SIZE));
    put(0x3a, &[CUSTOM_ICON]);
    put(0x54, b"ATTR");
    put(0x5c, &[0, 0, 0x0e, 0xe2, 0, 0, 0, 0x78]);
    put(0xee2, &EMPTY_RESOURCE_MAP);
    put(0xef2, b"This resource fork intentionally left blank   ");
    put(0xfe2, &EMPTY_RESOURCE_MAP);
    put(0xffb, &[0x1c, 0, 0x1e, 0xff, 0xff]);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_double_with_a_custom_icon() {
        let file = has_custom_icon();
        assert_eq!(file.len(), FLAGS_SIZE);
        let number = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap());
        assert_eq!((number(0), number(4)), (0x0005_1607, 0x0002_0000));
        let (finder, fork) = (26, 38);
        assert_eq!((number(finder), number(fork)), (9, 2));
        assert_eq!(number(finder + 4) + number(finder + 8), number(fork + 4));
        assert_eq!((number(fork + 4) + number(fork + 8)) as usize, FLAGS_SIZE);
    }
}
