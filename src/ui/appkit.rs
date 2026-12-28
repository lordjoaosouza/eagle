use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSControlStateValue, NSControlStateValueOff, NSControlStateValueOn, NSImage,
};
use objc2_foundation::{NSData, NSSize, NSString};

pub fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

pub fn has_glass() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some()
}

pub fn state(on: bool) -> NSControlStateValue {
    if on {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    }
}

pub fn symbol(name: &str, about: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(name), Some(&ns(about)))
}

pub fn template_image(png: &[u8], size: f64) -> Option<Retained<NSImage>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png))?;
    image.setSize(NSSize::new(size, size));
    image.setTemplate(true);
    Some(image)
}

pub fn bring_to_front(mtm: MainThreadMarker) {
    #[allow(deprecated)]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}
