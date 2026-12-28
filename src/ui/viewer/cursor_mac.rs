use crate::proto::CursorShape;
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSBitmapImageRep, NSCursor, NSDeviceRGBColorSpace, NSImage};
use objc2_foundation::{NSPoint, NSSize};
use std::ptr::null_mut;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

const SCALES: std::ops::RangeInclusive<f32> = 0.5..=4.0;

#[derive(Default)]
pub struct Cursor {
    shape: Option<Retained<NSCursor>>,
    is_remote: bool,
}

impl Cursor {
    pub fn load(&mut self, _: &ActiveEventLoop, shape: Option<&CursorShape>) {
        self.shape = shape.and_then(system_cursor);
    }

    pub fn apply(&mut self, _: &Window, is_remote: bool) {
        if is_remote != self.is_remote {
            self.is_remote = is_remote;
            let_windows_reset_the_cursor(!is_remote);
            if !is_remote {
                NSCursor::arrowCursor().set();
            }
        }
        if is_remote {
            match &self.shape {
                Some(shape) => shape.set(),
                None => NSCursor::arrowCursor().set(),
            }
        }
    }
}

fn let_windows_reset_the_cursor(allowed: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    for window in &NSApplication::sharedApplication(mtm).windows() {
        if allowed {
            window.enableCursorRects();
        } else {
            window.disableCursorRects();
        }
    }
}

fn system_cursor(s: &CursorShape) -> Option<Retained<NSCursor>> {
    let (w, h) = (s.w as usize, s.h as usize);
    if w == 0 || h == 0 || s.rgba.len() != w * h * 4 {
        return None;
    }
    let bitmap = bitmap(w, h)?;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bitmap.bitmapData(), s.rgba.len()) };
    pixels.copy_from_slice(&s.rgba);
    premultiply(pixels);
    let scale = f64::from(s.scale.clamp(*SCALES.start(), *SCALES.end()));
    let size = NSSize::new(w as f64 / scale, h as f64 / scale);
    bitmap.setSize(size);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&bitmap);
    let hot_spot = NSPoint::new(f64::from(s.hot_x) / scale, f64::from(s.hot_y) / scale);
    let cursor = NSCursor::initWithImage_hotSpot(NSCursor::alloc(), &image, hot_spot);
    Some(cursor)
}

fn bitmap(w: usize, h: usize) -> Option<Retained<NSBitmapImageRep>> {
    unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            null_mut(),
            w as isize,
            h as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            (w * 4) as isize,
            32,
        )
    }
}

fn premultiply(rgba: &mut [u8]) {
    for [r, g, b, alpha] in rgba.as_chunks_mut::<4>().0 {
        for c in [r, g, b] {
            *c = (u16::from(*c) * u16::from(*alpha) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_becomes_a_cursor_of_the_same_size() {
        let shape = CursorShape {
            w: 4,
            h: 2,
            hot_x: 2,
            hot_y: 0,
            scale: 2.0,
            rgba: vec![255; 4 * 2 * 4],
        };
        let cursor = system_cursor(&shape).unwrap();
        assert_eq!(cursor.image().size(), NSSize::new(2.0, 1.0));
        assert_eq!(cursor.hotSpot(), NSPoint::new(1.0, 0.0));
        let short = CursorShape {
            rgba: vec![255; 5],
            ..shape
        };
        assert!(system_cursor(&short).is_none());
    }

    #[test]
    fn colors_follow_alpha() {
        let mut rgba = [255, 100, 0, 128, 9, 9, 9, 0];
        premultiply(&mut rgba);
        assert_eq!(rgba, [128, 50, 0, 128, 0, 0, 0, 0]);
    }
}
