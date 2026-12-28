use crate::proto::Display;
use crate::ui::appkit::{ns, symbol};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSFont, NSFontAttributeName, NSFontWeightRegular, NSFontWeightSemibold,
    NSImage, NSImageSymbolConfiguration, NSStringDrawing,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize};

const SPEAKER_POINTS: f64 = 15.0;
const SPEAKER_SIZE: NSSize = NSSize::new(24.0, 18.0);
const NUMBER_POINTS: f64 = 9.5;
const OUTLINE_LONG_SIDE: f64 = 21.0;
const OUTLINE_SHORTEST_SIDE: f64 = 13.0;
const OUTLINE_RADIUS: f64 = 2.5;
const LINE: f64 = 1.5;

pub fn speaker(is_on: bool, about: &str) -> Option<Retained<NSImage>> {
    let name = if is_on {
        "speaker.wave.2"
    } else {
        "speaker.slash"
    };
    let config =
        NSImageSymbolConfiguration::configurationWithPointSize_weight(SPEAKER_POINTS, unsafe {
            NSFontWeightRegular
        });
    let image = symbol(name, about)?.imageWithSymbolConfiguration(&config)?;
    let place = centered(image.size(), SPEAKER_SIZE);
    Some(template(SPEAKER_SIZE, about, move || {
        image.drawInRect(place);
    }))
}

pub fn outline(number: usize, d: &Display) -> Retained<NSImage> {
    let size = outline_size(d.w, d.h);
    let about = format!("{number}, {}", d.name);
    template(size, &about, move || {
        let edge = NSRect::new(
            NSPoint::new(LINE / 2.0, LINE / 2.0),
            NSSize::new(size.width - LINE, size.height - LINE),
        );
        let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            edge,
            OUTLINE_RADIUS,
            OUTLINE_RADIUS,
        );
        path.setLineWidth(LINE);
        NSColor::blackColor().set();
        path.stroke();
        draw_number(number, size);
    })
}

fn draw_number(number: usize, size: NSSize) {
    let weight = unsafe { NSFontWeightSemibold };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(NUMBER_POINTS, weight);
    let font: &AnyObject = font.as_ref();
    let attributes = NSDictionary::from_slices(&[unsafe { NSFontAttributeName }], &[font]);
    let text = ns(&number.to_string());
    unsafe {
        let place = centered(text.sizeWithAttributes(Some(&attributes)), size);
        text.drawAtPoint_withAttributes(place.origin, Some(&attributes));
    }
}

fn template(size: NSSize, about: &str, draw: impl Fn() + 'static) -> Retained<NSImage> {
    let draw = RcBlock::new(move |_: NSRect| {
        draw();
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(&ns(about)));
    image
}

fn centered(inner: NSSize, outer: NSSize) -> NSRect {
    let x = (outer.width - inner.width) / 2.0;
    let y = (outer.height - inner.height) / 2.0;
    NSRect::new(NSPoint::new(x, y), inner)
}

fn outline_size(w: u32, h: u32) -> NSSize {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let scale = OUTLINE_LONG_SIDE / w.max(h);
    let side = |v: f64| (v * scale).round().max(OUTLINE_SHORTEST_SIDE);
    NSSize::new(side(w), side(h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_follows_the_display() {
        let size = |w, h| {
            let s = outline_size(w, h);
            (s.width, s.height)
        };
        assert_eq!(size(1920, 1080), (21.0, 13.0));
        assert_eq!(size(1080, 1920), (13.0, 21.0));
        assert_eq!(size(1600, 1200), (21.0, 16.0));
        assert_eq!(size(3440, 1440), (21.0, 13.0));
        assert_eq!(size(0, 0), (21.0, 21.0));
    }
}
