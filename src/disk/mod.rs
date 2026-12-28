mod paths;
mod remote;
mod scratch;

#[cfg(target_os = "linux")]
#[path = "dav/mod.rs"]
mod mounted;
#[cfg(target_os = "macos")]
#[path = "nfs/mod.rs"]
mod mounted;

pub use mounted::{close, close_all, is_open};

use crate::computers::Target;
use crate::i18n::Msg;
use crate::msg;
use remote::{Failure, Remote};

pub fn open(computer: &Target) -> Result<(), Msg> {
    match Remote::new(computer.addr).stat("/") {
        Ok(_) => mounted::open(computer),
        Err(Failure::Unreachable(e)) => Err(e.into()),
        Err(Failure::Refused(_)) => Err(msg!(
            "{} não liberou os arquivos",
            "{} did not give access to its files",
            computer.name
        )),
    }
}
