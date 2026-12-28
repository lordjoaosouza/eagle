use super::{Viewer, is_mac};
use crate::keys::{self, Modifier};
use crate::proto::{Dest, Os, ViewerMsg};
use crate::ui::keyboard::evdev_code;
use std::collections::BTreeSet;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::PhysicalKey;
use winit::window::Window;

const POINTS_PER_WHEEL_LINE: f32 = 60.0;

pub struct Input {
    pub is_focused: bool,
    pub is_on_the_picture: bool,
    pointer: (f64, f64),
    buttons: u8,
    keys: BTreeSet<u16>,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            is_focused: true,
            is_on_the_picture: false,
            pointer: (0.0, 0.0),
            buttons: 0,
            keys: BTreeSet::new(),
        }
    }
}

impl Viewer {
    pub(super) fn handle_input(
        &mut self,
        event: &WindowEvent,
        window: &Window,
        ctx: &egui::Context,
    ) -> bool {
        let is_over_interface = ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui();
        let reaches_picture = !is_over_interface && self.is_live();
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.input.pointer = (position.x, position.y);
                #[cfg(target_os = "linux")]
                if self.input.buttons == 0 {
                    self.bar.reveal_if_near(self.input.pointer, window);
                }
                self.move_pointer(reaches_picture);
                false
            }
            WindowEvent::CursorLeft { .. } => {
                self.input.is_on_the_picture = self.input.buttons != 0;
                false
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let Some(button) = wire_button(*button) else {
                    return false;
                };
                match state {
                    ElementState::Pressed => self.press(button, reaches_picture, ctx),
                    ElementState::Released => self.release(button),
                }
            }
            WindowEvent::MouseWheel { delta, .. } if reaches_picture => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (x * POINTS_PER_WHEEL_LINE, y * POINTS_PER_WHEEL_LINE)
                    }
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical(window.scale_factor());
                        (p.x, p.y)
                    }
                };
                let scroll = ViewerMsg::Scroll { dx: -dx, dy: -dy };
                self.connection.send(scroll);
                true
            }
            WindowEvent::PinchGesture { delta, .. } if reaches_picture => {
                self.connection.send(ViewerMsg::Zoom(*delta as f32));
                true
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                if ctx.egui_wants_keyboard_input() || !self.is_live() {
                    return false;
                }
                if !is_synthetic {
                    self.handle_key(event);
                }
                true
            }
            WindowEvent::ModifiersChanged(_) | WindowEvent::Ime(_) => {
                !ctx.egui_wants_keyboard_input()
            }
            _ => false,
        }
    }

    pub(super) fn release_all(&mut self) {
        if !self.input.keys.is_empty() || self.input.buttons != 0 {
            self.input.keys.clear();
            self.input.buttons = 0;
            self.connection.send(ViewerMsg::ReleaseAll);
        }
    }

    fn is_inside_the_picture(&self) -> bool {
        let [left, top, right, bottom] = self.picture_area.map(f64::from);
        let (x, y) = self.input.pointer;
        (left..right).contains(&x) && (top..bottom).contains(&y)
    }

    fn move_pointer(&mut self, reaches_picture: bool) {
        let is_dragging = self.input.buttons != 0;
        self.input.is_on_the_picture =
            self.is_live() && (is_dragging || (reaches_picture && self.is_inside_the_picture()));
        if self.input.is_on_the_picture && self.input.is_focused {
            self.send_position();
        }
    }

    fn send_position(&self) {
        let (x, y) = wire_position(self.input.pointer, self.picture_area);
        self.connection.send(ViewerMsg::Move { x, y });
    }

    fn press(&mut self, button: u8, reaches_picture: bool, ctx: &egui::Context) -> bool {
        if !reaches_picture || !self.is_inside_the_picture() {
            return false;
        }
        self.input.buttons |= 1 << button;
        #[cfg(target_os = "linux")]
        self.bar.tuck_away();
        ctx.memory_mut(egui::Memory::stop_text_input);
        self.send_position();
        let down = true;
        self.connection.send(ViewerMsg::Button { button, down });
        true
    }

    fn release(&mut self, button: u8) -> bool {
        if self.input.buttons & 1 << button == 0 {
            return false;
        }
        self.input.buttons &= !(1 << button);
        let down = false;
        self.connection.send(ViewerMsg::Button { button, down });
        true
    }

    fn handle_key(&mut self, event: &KeyEvent) {
        let PhysicalKey::Code(key) = event.physical_key else {
            return;
        };
        let Some(mut code) = evdev_code(key) else {
            return;
        };
        if self.smart_modifiers {
            code = keys::translate_shortcut(code, Os::current(), self.host.os);
        }
        let down = event.state == ElementState::Pressed;
        if down && code == keys::V && !event.repeat && self.is_holding_paste_modifier() {
            self.send_clipboard();
            if !self.copied_here.is_empty() {
                let files = std::mem::take(&mut self.copied_here);
                self.release_all();
                return self.upload(files, Dest::Clipboard);
            }
        }
        if down {
            self.input.keys.insert(code);
        } else if !self.input.keys.remove(&code) {
            return;
        }
        self.connection.send(ViewerMsg::Key { code, down });
    }

    fn is_holding_paste_modifier(&self) -> bool {
        let wanted = if is_mac(self.host.os) {
            Modifier::Meta
        } else {
            Modifier::Ctrl
        };
        let mut held = self.input.keys.iter();
        held.any(|code| keys::modifier(*code) == Some(wanted))
    }
}

fn wire_button(button: MouseButton) -> Option<u8> {
    match button {
        MouseButton::Left => Some(0),
        MouseButton::Right => Some(1),
        MouseButton::Middle => Some(2),
        MouseButton::Back => Some(3),
        MouseButton::Forward => Some(4),
        MouseButton::Other(_) => None,
    }
}

fn wire_position((x, y): (f64, f64), area: [f32; 4]) -> (u16, u16) {
    let [left, top, right, bottom] = area.map(f64::from);
    let part = |v: f64, start: f64, end: f64| {
        let part = (v - start) / (end - start).max(1.0);
        (part.clamp(0.0, 1.0) * f64::from(u16::MAX)).round() as u16
    };
    (part(x, left, right), part(y, top, bottom))
}

#[cfg(test)]
mod tests {
    use super::wire_position;

    #[test]
    fn positions_are_relative_to_the_picture() {
        let area = [100.0, 50.0, 300.0, 150.0];
        assert_eq!(wire_position((100.0, 50.0), area), (0, 0));
        assert_eq!(wire_position((300.0, 150.0), area), (u16::MAX, u16::MAX));
        assert_eq!(wire_position((200.0, 100.0), area), (32768, 32768));
        assert_eq!(wire_position((0.0, 999.0), area), (0, u16::MAX));
        assert_eq!(wire_position((5.0, 5.0), [0.0; 4]), (u16::MAX, u16::MAX));
    }
}
