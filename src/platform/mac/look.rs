use super::bitmap;
use crate::platform::Pixels;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSColor, NSColorSpace, NSFontWeightMedium, NSImage, NSImageSymbolConfiguration,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

const DEFAULT_ACCENT: [u8; 3] = [0, 122, 255];
const SAN_FRANCISCO: &str = "/System/Library/Fonts/SFNS.ttf";
const SYMBOL_POINTS: f64 = 46.0;
const SYMBOL_PIXELS: usize = 72;

pub fn accent() -> [u8; 3] {
    let color = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace());
    color.map_or(DEFAULT_ACCENT, |c| {
        [c.redComponent(), c.greenComponent(), c.blueComponent()].map(|v| (v * 255.0).round() as u8)
    })
}

pub fn font() -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    Some((std::fs::read(SAN_FRANCISCO).ok()?, None))
}

pub fn symbol(name: &str) -> Option<Pixels> {
    autoreleasepool(|_| {
        let config =
            NSImageSymbolConfiguration::configurationWithPointSize_weight(SYMBOL_POINTS, unsafe {
                NSFontWeightMedium
            });
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(name),
            None,
        )?
        .imageWithSymbolConfiguration(&config)?;
        let mut pixels = bitmap::draw(
            &image,
            (SYMBOL_PIXELS, SYMBOL_PIXELS),
            centered(image.size()),
        )?;
        for [r, g, b, _] in pixels.rgba.as_chunks_mut::<4>().0 {
            [*r, *g, *b] = [255; 3];
        }
        Some(pixels)
    })
}

fn centered(size: NSSize) -> NSRect {
    let side = SYMBOL_PIXELS as f64;
    let origin = NSPoint::new((side - size.width) / 2.0, (side - size.height) / 2.0);
    NSRect::new(origin, size)
}
