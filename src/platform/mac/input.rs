use crate::keys::{self, Modifier};
use crate::platform::Input;
use crate::proto::{Display, ViewerMsg};
use objc2_app_kit::NSEvent;
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton,
    CGScrollEventUnit,
};
use std::time::{Duration, Instant};

const LEFT: u8 = 0;
const RIGHT: u8 = 1;
const BUTTONS: u8 = 5;
const SAME_SPOT: f64 = 8.0;
const LONGEST_SCROLL: f32 = 5000.0;

mod gesture {
    use objc2_core_graphics::{CGEventField, CGEventType};

    pub const EVENT: CGEventType = CGEventType(29);
    pub const KIND: CGEventField = CGEventField(110);
    pub const ZOOM_VALUE: CGEventField = CGEventField(113);
    pub const PHASE: CGEventField = CGEventField(132);

    pub const ZOOM: i64 = 8;

    pub const BEGAN: i64 = 1;
    pub const CHANGED: i64 = 2;
    pub const ENDED: i64 = 4;
}

fn held_flags() -> CGEventFlags {
    CGEventFlags::MaskShift
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate
        | CGEventFlags::MaskCommand
        | CGEventFlags::MaskAlphaShift
}

#[derive(Default)]
struct Bounds {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

struct LastClick {
    button: u8,
    at: Instant,
    position: CGPoint,
    count: i64,
}

struct MacInput {
    bounds: Bounds,
    position: CGPoint,
    buttons: u8,
    keys: Vec<u16>,
    last_click: Option<LastClick>,
    scroll_rest: (f32, f32),
}

pub fn open_input(d: &Display) -> Box<dyn Input> {
    let mut input = MacInput {
        bounds: Bounds::default(),
        position: CGEvent::location(CGEvent::new(None).as_deref()),
        buttons: 0,
        keys: vec![],
        last_click: None,
        scroll_rest: (0.0, 0.0),
    };
    input.set_display(d);
    Box::new(input)
}

pub fn press_paste(input: &mut dyn Input) {
    for (code, down) in [
        (keys::LEFT_META, true),
        (keys::V, true),
        (keys::V, false),
        (keys::LEFT_META, false),
    ] {
        input.handle(&ViewerMsg::Key { code, down });
    }
}

fn post(e: &CGEvent) {
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(e));
}

fn distance(a: CGPoint, b: CGPoint) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

impl MacInput {
    fn flags(&self) -> CGEventFlags {
        self.keys
            .iter()
            .filter_map(|k| {
                Some(match keys::modifier(*k)? {
                    Modifier::Shift => CGEventFlags::MaskShift,
                    Modifier::Ctrl => CGEventFlags::MaskControl,
                    Modifier::Alt => CGEventFlags::MaskAlternate,
                    Modifier::Meta => CGEventFlags::MaskCommand,
                    Modifier::CapsLock => return None,
                })
            })
            .fold(CGEventFlags::empty(), |all, flag| all | flag)
    }

    fn move_to(&mut self, x: u16, y: u16) {
        let share = |v: u16| f64::from(v) / f64::from(u16::MAX);
        let target = CGPoint::new(
            self.bounds.x + share(x) * (self.bounds.w - 1.0),
            self.bounds.y + share(y) * (self.bounds.h - 1.0),
        );
        let delta = (target.x - self.position.x, target.y - self.position.y);
        self.position = target;
        let (kind, button) = match self.buttons.trailing_zeros() as u8 {
            LEFT => (CGEventType::LeftMouseDragged, LEFT),
            RIGHT => (CGEventType::RightMouseDragged, RIGHT),
            b if b < BUTTONS => (CGEventType::OtherMouseDragged, b),
            _ => (CGEventType::MouseMoved, LEFT),
        };
        self.post_mouse(kind, button, 0, delta);
    }

    fn post_mouse(&self, kind: CGEventType, button: u8, clicks: i64, delta: (f64, f64)) {
        let cg_button = match button {
            LEFT => CGMouseButton::Left,
            RIGHT => CGMouseButton::Right,
            _ => CGMouseButton::Center,
        };
        let Some(e) = CGEvent::new_mouse_event(None, kind, self.position, cg_button) else {
            return;
        };
        let set = |field, value| CGEvent::set_integer_value_field(Some(&e), field, value);
        if button > RIGHT {
            set(CGEventField::MouseEventButtonNumber, i64::from(button));
        }
        if clicks > 0 {
            set(CGEventField::MouseEventClickState, clicks);
        }
        set(CGEventField::MouseEventDeltaX, delta.0 as i64);
        set(CGEventField::MouseEventDeltaY, delta.1 as i64);
        CGEvent::set_flags(Some(&e), self.flags());
        post(&e);
    }

    fn button(&mut self, button: u8, down: bool) {
        if button >= BUTTONS || (self.buttons & 1 << button != 0) == down {
            return;
        }
        self.buttons ^= 1 << button;
        if down {
            self.count_click(button);
        }
        let kind = match (button, down) {
            (LEFT, true) => CGEventType::LeftMouseDown,
            (LEFT, false) => CGEventType::LeftMouseUp,
            (RIGHT, true) => CGEventType::RightMouseDown,
            (RIGHT, false) => CGEventType::RightMouseUp,
            (_, true) => CGEventType::OtherMouseDown,
            (_, false) => CGEventType::OtherMouseUp,
        };
        let clicks = self.last_click.as_ref().map_or(1, |c| c.count);
        self.post_mouse(kind, button, clicks, (0.0, 0.0));
    }

    fn count_click(&mut self, button: u8) {
        let in_time = Duration::from_secs_f64(NSEvent::doubleClickInterval());
        let count = match self.last_click.take() {
            Some(last)
                if last.button == button
                    && last.at.elapsed() <= in_time
                    && distance(last.position, self.position) <= SAME_SPOT =>
            {
                last.count + 1
            }
            _ => 1,
        };
        self.last_click = Some(LastClick {
            button,
            at: Instant::now(),
            position: self.position,
            count,
        });
    }

    fn key(&mut self, code: u16, down: bool) {
        let Some(virtual_code) = virtual_key(code) else {
            return;
        };
        let held = self.keys.contains(&code);
        let is_modifier = keys::modifier(code).is_some();
        if (!down && !held) || (down && held && is_modifier) {
            return;
        }
        self.keys.retain(|k| *k != code);
        if down {
            self.keys.push(code);
        }
        let Some(e) = CGEvent::new_keyboard_event(None, virtual_code, down) else {
            return;
        };
        let marks_of_this_key = CGEvent::flags(Some(&e)) - held_flags();
        if is_modifier {
            CGEvent::set_type(Some(&e), CGEventType::FlagsChanged);
        }
        CGEvent::set_flags(Some(&e), self.flags() | marks_of_this_key);
        if held && down {
            CGEvent::set_integer_value_field(Some(&e), CGEventField::KeyboardEventAutorepeat, 1);
        }
        post(&e);
    }

    fn scroll(&mut self, dx: f32, dy: f32) {
        let x = self.scroll_rest.0 + dx.clamp(-LONGEST_SCROLL, LONGEST_SCROLL);
        let y = self.scroll_rest.1 + dy.clamp(-LONGEST_SCROLL, LONGEST_SCROLL);
        self.scroll_rest = (x.fract(), y.fract());
        let (x, y) = (x as i32, y as i32);
        if (x, y) == (0, 0) {
            return;
        }
        let axes = 2;
        if let Some(e) =
            CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, axes, -y, -x, 0)
        {
            CGEvent::set_flags(Some(&e), self.flags());
            post(&e);
        }
    }

    fn zoom(&self, amount: f32) {
        let growth = f64::from(amount);
        self.pinch(gesture::BEGAN, 0.0).as_deref().map(post);
        self.pinch(gesture::CHANGED, growth).as_deref().map(post);
        self.pinch(gesture::ENDED, 0.0).as_deref().map(post);
    }

    fn pinch(&self, phase: i64, growth: f64) -> Option<CFRetained<CGEvent>> {
        let event = CGEvent::new(None)?;
        let e = Some(&*event);
        CGEvent::set_type(e, gesture::EVENT);
        CGEvent::set_double_value_field(e, gesture::ZOOM_VALUE, growth);
        CGEvent::set_integer_value_field(e, gesture::PHASE, phase);
        CGEvent::set_integer_value_field(e, gesture::KIND, gesture::ZOOM);
        CGEvent::set_location(e, self.position);
        Some(event)
    }
}

impl Input for MacInput {
    fn set_display(&mut self, d: &Display) {
        self.bounds = Bounds {
            x: d.x.into(),
            y: d.y.into(),
            w: d.w.into(),
            h: d.h.into(),
        };
    }

    fn handle(&mut self, msg: &ViewerMsg) {
        match *msg {
            ViewerMsg::Move { x, y } => self.move_to(x, y),
            ViewerMsg::Button { button, down } => self.button(button, down),
            ViewerMsg::Scroll { dx, dy } if dx.is_finite() && dy.is_finite() => {
                self.scroll(dx, dy);
            }
            ViewerMsg::Zoom(amount) if amount.is_finite() => self.zoom(amount),
            ViewerMsg::Key { code, down } => self.key(code, down),
            ViewerMsg::ReleaseAll => self.release_all(),
            _ => {}
        }
    }

    fn release_all(&mut self) {
        for b in 0..BUTTONS {
            self.button(b, false);
        }
        for k in self.keys.clone().into_iter().rev() {
            self.key(k, false);
        }
    }
}

fn virtual_key(evdev: u16) -> Option<u16> {
    #[rustfmt::skip]
    const MAP: &[(u16, u16)] = &[
        (1, 53), (2, 18), (3, 19), (4, 20), (5, 21), (6, 23), (7, 22), (8, 26), (9, 28), (10, 25), (11, 29), (12, 27), (13, 24), (14, 51), (15, 48),
        (16, 12), (17, 13), (18, 14), (19, 15), (20, 17), (21, 16), (22, 32), (23, 34), (24, 31), (25, 35), (26, 33), (27, 30), (28, 36), (29, 59),
        (30, 0), (31, 1), (32, 2), (33, 3), (34, 5), (35, 4), (36, 38), (37, 40), (38, 37), (39, 41), (40, 39), (41, 50), (42, 56), (43, 42),
        (44, 6), (45, 7), (46, 8), (47, 9), (48, 11), (49, 45), (50, 46), (51, 43), (52, 47), (53, 44), (54, 60), (55, 67), (56, 58), (57, 49), (58, 57),
        (59, 122), (60, 120), (61, 99), (62, 118), (63, 96), (64, 97), (65, 98), (66, 100), (67, 101), (68, 109), (87, 103), (88, 111),
        (69, 71), (71, 89), (72, 91), (73, 92), (74, 78), (75, 86), (76, 87), (77, 88), (78, 69), (79, 83), (80, 84), (81, 85), (82, 82), (83, 65),
        (86, 10), (89, 94), (92, 104), (94, 102), (96, 76), (97, 62), (98, 75), (99, 105), (100, 61), (102, 115), (103, 126), (104, 116), (105, 123), (106, 124),
        (107, 119), (108, 125), (109, 121), (110, 114), (111, 117), (113, 74), (114, 73), (115, 72), (117, 81), (121, 95), (124, 93),
        (125, 55), (126, 54), (127, 110), (183, 105), (184, 107), (185, 113), (186, 106), (187, 64), (188, 79), (189, 80), (190, 90),
    ];
    MAP.iter()
        .find(|(from, _)| *from == evdev)
        .map(|(_, to)| *to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_app_kit::{NSEventPhase, NSEventType};

    fn hand_at(x: f64, y: f64) -> MacInput {
        MacInput {
            bounds: Bounds::default(),
            position: CGPoint::new(x, y),
            buttons: 0,
            keys: vec![],
            last_click: None,
            scroll_rest: (0.0, 0.0),
        }
    }

    #[test]
    fn macos_reads_a_pinch() {
        let hand = hand_at(30.0, 40.0);
        for (phase, growth, wanted) in [
            (gesture::BEGAN, 0.0, NSEventPhase::Began),
            (gesture::CHANGED, 0.25, NSEventPhase::Changed),
            (gesture::ENDED, 0.0, NSEventPhase::Ended),
        ] {
            let event = NSEvent::eventWithCGEvent(&hand.pinch(phase, growth).unwrap()).unwrap();
            assert_eq!(event.r#type(), NSEventType::Magnify);
            assert_eq!(event.phase(), wanted);
            assert!((event.magnification() - growth).abs() < 1e-6);
        }
    }

    #[test]
    fn clicks_in_the_same_spot_add_up() {
        let mut hand = hand_at(100.0, 100.0);
        let mut click = |x, button| {
            hand.position.x = x;
            hand.count_click(button);
            hand.last_click.as_ref().unwrap().count
        };
        assert_eq!(click(100.0, LEFT), 1);
        assert_eq!(click(100.0 + SAME_SPOT / 2.0, LEFT), 2);
        assert_eq!(click(100.0, LEFT), 3);
        assert_eq!(click(100.0, RIGHT), 1);
        assert_eq!(click(100.0 + SAME_SPOT * 2.0, RIGHT), 1);
    }
}
