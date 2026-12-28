use super::mutter::RemoteInput;
use crate::keys::{self, LEFT_CTRL, Modifier, V};
use crate::platform::Input;
use crate::proto::{Display, ViewerMsg};
use crate::{log, t};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

const RETRY_EVERY: Duration = Duration::from_secs(1);
const LAST_KEY: u16 = 255;
const KEY_WITHOUT_MEANING: u32 = 240;
const FIRST_BUTTON: i32 = 0x110;
const BUTTONS: u8 = 5;
const FASTEST_SCROLL: f32 = 5000.0;
const ZOOM_AT_ONCE: RangeInclusive<f32> = -0.5..=1.0;
const ZOOM_OF_A_NOTCH: f64 = 1.1;
const SCROLL_OF_A_NOTCH: f64 = 10.0;
const CONTINUOUS_SCROLL: u32 = 8;

struct GnomeInput {
    display: String,
    open: Option<RemoteInput>,
    retry_at: Instant,
    keys: BTreeSet<u16>,
    buttons: u8,
}

pub fn open_input(d: &Display) -> Box<dyn Input> {
    let mut input = GnomeInput {
        display: d.id.clone(),
        open: None,
        retry_at: Instant::now(),
        keys: BTreeSet::new(),
        buttons: 0,
    };
    input.remote();
    Box::new(input)
}

pub fn press_paste(input: &mut dyn Input) {
    for (code, down) in [(LEFT_CTRL, true), (V, true), (V, false), (LEFT_CTRL, false)] {
        input.handle(&ViewerMsg::Key { code, down });
    }
}

fn absorb_the_lost_first_key(remote: &RemoteInput) {
    for down in [true, false] {
        let press = (KEY_WITHOUT_MEANING, down);
        remote.session.notify("NotifyKeyboardKeycode", &press);
    }
}

fn scroll_that_zooms(amount: f32) -> f64 {
    let growth = 1.0 + f64::from(amount.clamp(*ZOOM_AT_ONCE.start(), *ZOOM_AT_ONCE.end()));
    growth.log(ZOOM_OF_A_NOTCH) * SCROLL_OF_A_NOTCH
}

impl GnomeInput {
    fn remote(&mut self) -> Option<&RemoteInput> {
        if self.open.as_ref().is_some_and(|o| o.session.is_closed()) {
            self.open = None;
        }
        if self.open.is_none() && Instant::now() >= self.retry_at {
            self.keys.clear();
            self.buttons = 0;
            match RemoteInput::open(&self.display) {
                Ok(opened) => {
                    absorb_the_lost_first_key(&opened);
                    self.open = Some(opened);
                }
                Err(e) => {
                    log::report(t!("entrada", "input"), e);
                    self.retry_at = Instant::now() + RETRY_EVERY;
                }
            }
        }
        self.open.as_ref()
    }

    fn move_to(&mut self, x: u16, y: u16) {
        let Some(remote) = self.remote() else { return };
        let place =
            |v: u16, size: u32| f64::from(v) / f64::from(u16::MAX) * (f64::from(size) - 1.0);
        let (width, height) = remote.size;
        remote.session.notify(
            "NotifyPointerMotionAbsolute",
            &(remote.stream.as_str(), place(x, width), place(y, height)),
        );
    }

    fn press_key(&mut self, code: u16, down: bool) {
        if !(1..=LAST_KEY).contains(&code) || self.keys.contains(&code) == down {
            return;
        }
        let Some(remote) = self.remote() else { return };
        let press = (u32::from(code), down);
        remote.session.notify("NotifyKeyboardKeycode", &press);
        if down {
            self.keys.insert(code);
        } else {
            self.keys.remove(&code);
        }
    }

    fn press_button(&mut self, button: u8, down: bool) {
        if button >= BUTTONS || (self.buttons & 1 << button != 0) == down {
            return;
        }
        let Some(remote) = self.remote() else { return };
        let press = (FIRST_BUTTON + i32::from(button), down);
        remote.session.notify("NotifyPointerButton", &press);
        self.buttons ^= 1 << button;
    }

    fn scroll(&mut self, dx: f64, dy: f64) {
        if let Some(remote) = self.remote() {
            let scroll = (dx, dy, CONTINUOUS_SCROLL);
            remote.session.notify("NotifyPointerAxis", &scroll);
        }
    }

    fn zoom(&mut self, amount: f32) {
        let is_ctrl = |code: &u16| keys::modifier(*code) == Some(Modifier::Ctrl);
        let must_press = !self.keys.iter().any(is_ctrl);
        if must_press {
            self.press_key(LEFT_CTRL, true);
        }
        self.scroll(0.0, -scroll_that_zooms(amount));
        if must_press {
            self.press_key(LEFT_CTRL, false);
        }
    }
}

impl Input for GnomeInput {
    fn set_display(&mut self, d: &Display) {
        if d.id != self.display {
            self.display = d.id.clone();
            self.open = None;
        }
    }

    fn handle(&mut self, msg: &ViewerMsg) {
        match *msg {
            ViewerMsg::Move { x, y } => self.move_to(x, y),
            ViewerMsg::Button { button, down } => self.press_button(button, down),
            ViewerMsg::Scroll { dx, dy } if dx.is_finite() && dy.is_finite() => {
                let limited = |v: f32| f64::from(v.clamp(-FASTEST_SCROLL, FASTEST_SCROLL));
                self.scroll(limited(dx), limited(dy));
            }
            ViewerMsg::Zoom(amount) if amount.is_finite() && amount != 0.0 => self.zoom(amount),
            ViewerMsg::Key { code, down } => self.press_key(code, down),
            ViewerMsg::ReleaseAll => self.release_all(),
            _ => {}
        }
    }

    fn release_all(&mut self) {
        if self.open.is_none() {
            return;
        }
        for button in 0..BUTTONS {
            self.press_button(button, false);
        }
        for code in self.keys.clone() {
            self.press_key(code, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinch_zooms_as_much_as_it_opens() {
        assert_eq!(scroll_that_zooms(0.0), 0.0);
        assert!((scroll_that_zooms(0.1) - SCROLL_OF_A_NOTCH).abs() < 0.001);
        assert!((scroll_that_zooms(1.0) + scroll_that_zooms(-0.5)).abs() < 0.001);
        assert_eq!(scroll_that_zooms(50.0), scroll_that_zooms(1.0));
        assert!(scroll_that_zooms(-50.0).is_finite());
    }
}
