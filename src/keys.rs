use crate::proto::Os;

pub const LEFT_CTRL: u16 = 29;
pub const V: u16 = 47;
const LEFT_SHIFT: u16 = 42;
const RIGHT_SHIFT: u16 = 54;
const LEFT_ALT: u16 = 56;
const CAPS_LOCK: u16 = 58;
const RIGHT_CTRL: u16 = 97;
const RIGHT_ALT: u16 = 100;
pub const LEFT_META: u16 = 125;
const RIGHT_META: u16 = 126;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modifier {
    Shift,
    Ctrl,
    Alt,
    Meta,
    CapsLock,
}

pub fn modifier(code: u16) -> Option<Modifier> {
    Some(match code {
        LEFT_SHIFT | RIGHT_SHIFT => Modifier::Shift,
        LEFT_CTRL | RIGHT_CTRL => Modifier::Ctrl,
        LEFT_ALT | RIGHT_ALT => Modifier::Alt,
        LEFT_META | RIGHT_META => Modifier::Meta,
        CAPS_LOCK => Modifier::CapsLock,
        _ => return None,
    })
}

pub fn translate_shortcut(code: u16, viewer: Os, host: Os) -> u16 {
    match (viewer == Os::Mac, host == Os::Mac) {
        (true, false) if code == LEFT_META => LEFT_CTRL,
        (false, true) if code == LEFT_CTRL => LEFT_META,
        _ => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_follow_the_host() {
        let from_mac = |code| translate_shortcut(code, Os::Mac, Os::Ubuntu);
        assert_eq!(from_mac(LEFT_META), LEFT_CTRL);
        assert_eq!(from_mac(RIGHT_META), RIGHT_META);
        assert_eq!(from_mac(LEFT_CTRL), LEFT_CTRL);
        let to_mac = |code| translate_shortcut(code, Os::Ubuntu, Os::Mac);
        assert_eq!(to_mac(LEFT_CTRL), LEFT_META);
        assert_eq!(to_mac(RIGHT_CTRL), RIGHT_CTRL);
        assert_eq!(translate_shortcut(LEFT_META, Os::Mac, Os::Mac), LEFT_META);
    }
}
