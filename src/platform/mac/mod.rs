mod audio;
mod autostart;
mod bitmap;
mod capture;
mod clipboard;
mod cursor;
mod decode;
mod displays;
mod encode;
mod input;
mod look;
mod network;
mod permissions;
mod power;
mod screen_capture;
mod update;
mod virtual_display;

pub use audio::{Player, start_audio};
pub use autostart::{autostart, set_autostart};
pub use capture::start_video;
pub use clipboard::{host_clipboard, viewer_clipboard};
pub use decode::{Decoder, viewer_codecs};
pub use displays::displays;
pub use input::{open_input, press_paste};
pub use look::{accent, font, symbol};
pub use network::lan_cards;
pub use permissions::{
    PermissionReport, can_capture, can_clipboard, can_control, must_reopen, reopen,
    request_permission,
};
pub use power::keep_awake;
pub use update::{install, package, update_keeps_permissions};
pub use virtual_display::{add_virtual, can_virtual, remove_virtual};

use crate::i18n::Msg;
use crate::msg;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

struct SendCf<T>(T);

unsafe impl<T> Send for SendCf<T> {}
unsafe impl<T> Sync for SendCf<T> {}

pub fn stay_open() -> Result<(), Msg> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| msg!("fora da thread principal", "not on the main thread"))?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    app.run();
    Ok(())
}

pub fn open_path(path: &str) {
    let _ = std::process::Command::new("/usr/bin/open")
        .arg(path)
        .spawn();
}
