use crate::i18n::Msg;
use crate::proto::{ClipData, Codec, CursorShape, Display, ViewerMsg};
use crate::{log, msg};
use serde::{Deserialize, Serialize};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, io};

#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod imp;

pub use imp::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Permission {
    Screen,
    Control,
    Clipboard,
}

pub struct VideoConfig {
    pub display: String,
    pub fps: u32,
    pub codec: Codec,
    #[cfg(target_os = "macos")]
    pub max_width: Option<u32>,
}

pub trait Sink: Send + Sync + 'static {
    fn has_room(&self) -> bool;
    fn bitrate(&self) -> u32;
    fn packet(&self, codec: Codec, key: bool, size: (u32, u32), data: Vec<u8>);
    fn cursor(&self, shape: Option<CursorShape>);
    fn notice(&self, text: Msg);
}

pub trait Video: Send {
    fn keyframe(&self);
    fn poke(&self);
    fn is_alive(&self) -> bool;
}

pub trait Input: Send {
    fn handle(&mut self, msg: &ViewerMsg);
    fn set_display(&mut self, d: &Display);
    fn release_all(&mut self);
}

pub trait Clipboard: Send {
    fn poll(&mut self) -> Option<ClipData>;
    fn set(&mut self, c: &ClipData) -> Result<(), Msg>;
}

#[derive(Debug, PartialEq)]
pub struct NeedsKeyframe;

pub type AudioCallback = Box<dyn FnMut(&[f32]) + Send>;

pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub struct Package {
    pub before: &'static str,
    pub after: &'static str,
}

pub fn this_program() -> io::Result<PathBuf> {
    const SUFFIX_OF_A_REPLACED_FILE: &str = " (deleted)";
    let exe = env::current_exe()?;
    let replaced = exe
        .to_str()
        .and_then(|p| p.strip_suffix(SUFFIX_OF_A_REPLACED_FILE));
    Ok(replaced.map(PathBuf::from).unwrap_or(exe))
}

pub fn run_again() -> io::Result<()> {
    let arguments = env::args_os().skip(1);
    Err(Command::new(this_program()?).args(arguments).exec())
}

fn run(command: &mut Command) -> Result<String, Msg> {
    let out = command.stdin(Stdio::null()).output()?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let why = String::from_utf8_lossy(&out.stderr);
    log::report(&command.get_program().to_string_lossy(), why.trim());
    Err(msg!(
        "A atualização não pôde ser instalada",
        "The update could not be installed"
    ))
}

fn must_be(program: &Path, version: &str) -> Result<(), Msg> {
    if run(Command::new(program).arg("--version"))?.trim() == version {
        return Ok(());
    }
    Err(msg!(
        "O pacote não traz a versão {version}",
        "The package does not have version {version}"
    ))
}

fn parse_mac_address(text: &str) -> Option<[u8; 6]> {
    let bytes: Result<Vec<u8>, _> = text.split(':').map(|h| u8::from_str_radix(h, 16)).collect();
    bytes.ok()?.try_into().ok()
}

fn unpremultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [r, g, b, alpha] = pixel;
        if (1..u8::MAX).contains(alpha) {
            for c in [r, g, b] {
                *c = (u32::from(*c) * 255 / u32::from(*alpha)).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_addresses() {
        assert_eq!(
            parse_mac_address("a0:b1:c2:d3:e4:05"),
            Some([0xa0, 0xb1, 0xc2, 0xd3, 0xe4, 5])
        );
        for bad in [
            "",
            "a0:b1:c2:d3:e4",
            "a0:b1:c2:d3:e4:05:06",
            "x0:b1:c2:d3:e4:05",
        ] {
            assert_eq!(parse_mac_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn colors_become_independent_of_alpha() {
        let mut px = [100, 50, 0, 128, 9, 9, 9, 0, 7, 8, 9, 255];
        unpremultiply(&mut px);
        assert_eq!(px, [199, 99, 0, 128, 9, 9, 9, 0, 7, 8, 9, 255]);
    }
}
