use super::bitmap;
use crate::proto::CursorShape;
use objc2_app_kit::NSCursor;
use objc2_foundation::{NSPoint, NSRect, NSSize};

const SCALE: f64 = 2.0;
const LARGEST_SIDE: usize = 512;

pub fn current() -> Option<CursorShape> {
    #[expect(
        deprecated,
        reason = "the only call that sees the cursor of other apps"
    )]
    let cursor = NSCursor::currentSystemCursor()?;
    let image = cursor.image();
    let (size, hot_spot) = (image.size(), cursor.hotSpot());
    let w = (size.width * SCALE).round() as usize;
    let h = (size.height * SCALE).round() as usize;
    if w == 0 || h == 0 || w > LARGEST_SIDE || h > LARGEST_SIDE {
        return None;
    }
    let whole = NSRect::new(NSPoint::ZERO, NSSize::new(w as f64, h as f64));
    let pixels = bitmap::draw(&image, (w, h), whole)?;
    Some(CursorShape {
        w: w as u16,
        h: h as u16,
        hot_x: (hot_spot.x * SCALE) as u16,
        hot_y: (hot_spot.y * SCALE) as u16,
        scale: SCALE as f32,
        rgba: pixels.rgba,
    })
}
