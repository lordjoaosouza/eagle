use crate::platform::{Pixels, unpremultiply};
use objc2::AnyThread;
use objc2_app_kit::{
    NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage, NSImageInterpolation,
};
use objc2_foundation::NSRect;
use std::ptr::null_mut;
use std::slice;

const BYTES_PER_PIXEL: usize = 4;

pub fn draw(image: &NSImage, (w, h): (usize, usize), rect: NSRect) -> Option<Pixels> {
    unsafe {
        let bitmap = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            null_mut(),
            w as isize,
            h as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            (w * BYTES_PER_PIXEL) as isize,
            32,
        )?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        context.setImageInterpolation(NSImageInterpolation::High);
        image.drawInRect(rect);
        NSGraphicsContext::restoreGraphicsState_class();
        let mut rgba = slice::from_raw_parts(bitmap.bitmapData(), w * h * BYTES_PER_PIXEL).to_vec();
        unpremultiply(&mut rgba);
        Some(Pixels {
            w: w as u32,
            h: h as u32,
            rgba,
        })
    }
}
