use crate::i18n::Msg;
use crate::msg;

pub fn can_virtual() -> bool {
    false
}

pub fn add_virtual(_width: u32, _height: u32, _scale: f32) -> Result<String, Msg> {
    Err(msg!(
        "Telas virtuais ainda não funcionam em computadores Linux",
        "Virtual displays do not work on Linux computers yet"
    ))
}

pub fn remove_virtual() {}
