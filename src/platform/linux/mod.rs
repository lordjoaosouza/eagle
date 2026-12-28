mod audio;
mod autostart;
mod capture;
mod clipboard;
mod decode;
mod encode;
mod input;
mod look;
mod mutter;
mod network;
mod permissions;
mod pods;
mod power;
mod update;
mod virtual_display;

pub use audio::{Player, start_audio};
pub use autostart::{autostart, set_autostart};
pub use capture::start_video;
pub use clipboard::{host_clipboard, viewer_clipboard};
pub use decode::{Decoder, viewer_codecs};
pub use input::{open_input, press_paste};
pub use look::{accent, font, prefers_dark, symbol};
pub use mutter::displays;
pub use network::lan_cards;
pub use permissions::{
    PermissionReport, can_capture, can_clipboard, can_control, must_reopen, reopen,
    request_permission,
};
pub use power::keep_awake;
pub use update::{install, package};
pub use virtual_display::{add_virtual, can_virtual, remove_virtual};

pub fn stay_open() -> Result<(), crate::i18n::Msg> {
    loop {
        std::thread::park();
    }
}
