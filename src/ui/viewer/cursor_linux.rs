use crate::platform::Pixels;
use crate::proto::CursorShape;
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, CustomCursor, Window};

#[derive(Default)]
pub struct Cursor {
    shape: Option<CustomCursor>,
    has_changed: bool,
    is_remote: bool,
}

impl Cursor {
    pub fn load(&mut self, event_loop: &ActiveEventLoop, shape: Option<&CursorShape>) {
        self.has_changed = true;
        self.shape = shape.and_then(|s| {
            let factor = (s.scale.round() as usize).max(1);
            let small = shrink(s, factor)?;
            let (w, h) = (small.w as u16, small.h as u16);
            let hot_x = (s.hot_x as usize / factor).min(usize::from(w) - 1) as u16;
            let hot_y = (s.hot_y as usize / factor).min(usize::from(h) - 1) as u16;
            let source = CustomCursor::from_rgba(small.rgba, w, h, hot_x, hot_y).ok()?;
            Some(event_loop.create_custom_cursor(source))
        });
    }

    pub fn apply(&mut self, window: &Window, is_remote: bool) {
        if is_remote && (!self.is_remote || self.has_changed) {
            match &self.shape {
                Some(shape) => window.set_cursor(shape.clone()),
                None => window.set_cursor(CursorIcon::Default),
            }
            self.has_changed = false;
        } else if !is_remote && self.is_remote {
            window.set_cursor(CursorIcon::Default);
        }
        self.is_remote = is_remote;
    }
}

fn shrink(s: &CursorShape, factor: usize) -> Option<Pixels> {
    let row = s.w as usize;
    let (w, h) = (row / factor, s.h as usize / factor);
    if w == 0 || h == 0 || s.rgba.len() < row * s.h as usize * 4 {
        return None;
    }
    let pixels = s.rgba.as_chunks::<4>().0;
    let area = (factor * factor) as u32;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (mut colors, mut opacity) = ([0u32; 3], 0u32);
            for from_y in y * factor..(y + 1) * factor {
                for from_x in x * factor..(x + 1) * factor {
                    let [r, g, b, alpha] = pixels[from_y * row + from_x].map(u32::from);
                    colors[0] += r * alpha;
                    colors[1] += g * alpha;
                    colors[2] += b * alpha;
                    opacity += alpha;
                }
            }
            rgba.extend(colors.map(|c| c.checked_div(opacity).unwrap_or(0) as u8));
            rgba.push((opacity / area) as u8);
        }
    }
    Some(Pixels {
        w: w as u32,
        h: h as u32,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_without_dark_edges() {
        let (red, clear) = ([200, 0, 0, 255], [0, 0, 0, 0]);
        let shape = CursorShape {
            w: 2,
            h: 2,
            hot_x: 0,
            hot_y: 0,
            scale: 2.0,
            rgba: [red, clear, red, clear].concat(),
        };
        let small = shrink(&shape, 2).unwrap();
        assert_eq!((small.w, small.h), (1, 1));
        assert_eq!(small.rgba, [200, 0, 0, 127]);
        assert!(shrink(&shape, 3).is_none());
    }
}
