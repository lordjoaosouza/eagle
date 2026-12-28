use super::SendCf;
use crate::i18n::Msg;
use crate::proto::PORT;
use crate::{log, msg, t};
use dispatch2::DispatchQueue;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, NSObject};
use objc2::{AnyThread, extern_class, extern_methods};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained};
use objc2_core_graphics::{
    CGDisplayCopyAllDisplayModes, CGDisplayCopyDisplayMode, CGDisplayMode, CGDisplaySetDisplayMode,
    CGError, kCGDisplayShowDuplicateLowResolutionModes,
};
use objc2_foundation::{NSArray, NSPoint, NSSize, NSString, ns_string};
use std::f32::consts::SQRT_2;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const SMALLEST_POINTS: (u32, u32) = (1024, 640);
const LARGEST_PIXELS: (u32, u32) = (6016, 3384);
const RETINA: u32 = 2;
const POINTS_PER_INCH: f64 = 110.0;
const MILLIMETERS_PER_INCH: f64 = 25.4;
const REFRESH_RATE: f64 = 60.0;
const VENDOR: u32 = u32::from_be_bytes(*b"Eagl");
const PRODUCT: u16 = u16::from_be_bytes(*b"VD");
const SERIAL: u16 = PORT;
const READY_TIMEOUT: Duration = Duration::from_secs(1);
const READY_POLL: Duration = Duration::from_millis(20);

const RED: NSPoint = NSPoint::new(0.640, 0.330);
const GREEN: NSPoint = NSPoint::new(0.300, 0.600);
const BLUE: NSPoint = NSPoint::new(0.150, 0.060);
const WHITE: NSPoint = NSPoint::new(0.3127, 0.3290);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "CGVirtualDisplayDescriptor"]
    struct Descriptor;
);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "CGVirtualDisplayMode"]
    struct Mode;
);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "CGVirtualDisplaySettings"]
    struct Settings;
);

extern_class!(
    #[unsafe(super(NSObject))]
    #[name = "CGVirtualDisplay"]
    struct VirtualDisplay;
);

impl Descriptor {
    extern_methods!(
        #[unsafe(method(new))]
        fn new() -> Retained<Self>;
        #[unsafe(method(setVendorID:))]
        fn set_vendor(&self, vendor: u32);
        #[unsafe(method(setProductID:))]
        fn set_product(&self, product: u32);
        #[unsafe(method(setSerialNum:))]
        fn set_serial(&self, serial: u32);
        #[unsafe(method(setName:))]
        fn set_name(&self, name: &NSString);
        #[unsafe(method(setSizeInMillimeters:))]
        fn set_millimeters(&self, size: NSSize);
        #[unsafe(method(setMaxPixelsWide:))]
        fn set_pixels_wide(&self, pixels: u32);
        #[unsafe(method(setMaxPixelsHigh:))]
        fn set_pixels_high(&self, pixels: u32);
        #[unsafe(method(setRedPrimary:))]
        fn set_red(&self, point: NSPoint);
        #[unsafe(method(setGreenPrimary:))]
        fn set_green(&self, point: NSPoint);
        #[unsafe(method(setBluePrimary:))]
        fn set_blue(&self, point: NSPoint);
        #[unsafe(method(setWhitePoint:))]
        fn set_white(&self, point: NSPoint);
        #[unsafe(method(setQueue:))]
        fn set_queue(&self, queue: &DispatchQueue);
    );
}

impl Mode {
    extern_methods!(
        #[unsafe(method(initWithWidth:height:refreshRate:))]
        fn init(this: Allocated<Self>, width: u32, height: u32, rate: f64) -> Retained<Self>;
    );
}

impl Settings {
    extern_methods!(
        #[unsafe(method(new))]
        fn new() -> Retained<Self>;
        #[unsafe(method(setModes:))]
        fn set_modes(&self, modes: &NSArray<Mode>);
        #[unsafe(method(setHiDPI:))]
        fn set_retina(&self, is_retina: u32);
    );
}

impl VirtualDisplay {
    extern_methods!(
        #[unsafe(method(initWithDescriptor:))]
        fn init(this: Allocated<Self>, descriptor: &Descriptor) -> Option<Retained<Self>>;
        #[unsafe(method(applySettings:))]
        fn apply(&self, settings: &Settings) -> bool;
        #[unsafe(method(displayID))]
        fn id(&self) -> u32;
    );
}

static CURRENT: Mutex<Option<SendCf<Retained<VirtualDisplay>>>> = Mutex::new(None);

fn current() -> MutexGuard<'static, Option<SendCf<Retained<VirtualDisplay>>>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, PartialEq)]
struct Shape {
    points: (u32, u32),
    pixels_per_point: u32,
}

impl Shape {
    fn of_window((width, height): (u32, u32), scale: f32) -> Self {
        let pixels_per_point = if scale >= SQRT_2 { RETINA } else { 1 };
        let side = |pixels: u32, smallest: u32, largest: u32| {
            (pixels / pixels_per_point).clamp(smallest, largest / pixels_per_point)
        };
        Shape {
            points: (
                side(width, SMALLEST_POINTS.0, LARGEST_PIXELS.0),
                side(height, SMALLEST_POINTS.1, LARGEST_PIXELS.1),
            ),
            pixels_per_point,
        }
    }

    fn pixels(&self) -> (u32, u32) {
        let (width, height) = self.points;
        (
            width * self.pixels_per_point,
            height * self.pixels_per_point,
        )
    }

    fn millimeters(&self) -> NSSize {
        let side = |points: u32| f64::from(points) / POINTS_PER_INCH * MILLIMETERS_PER_INCH;
        NSSize::new(side(self.points.0), side(self.points.1))
    }

    fn descriptor(&self) -> Retained<Descriptor> {
        let (wide, high) = self.pixels();
        let descriptor = Descriptor::new();
        descriptor.set_vendor(VENDOR);
        descriptor.set_product(PRODUCT.into());
        descriptor.set_serial(SERIAL.into());
        descriptor.set_name(ns_string!("Eagle"));
        descriptor.set_millimeters(self.millimeters());
        descriptor.set_pixels_wide(wide);
        descriptor.set_pixels_high(high);
        descriptor.set_red(RED);
        descriptor.set_green(GREEN);
        descriptor.set_blue(BLUE);
        descriptor.set_white(WHITE);
        descriptor.set_queue(DispatchQueue::main());
        descriptor
    }

    fn settings(&self) -> Retained<Settings> {
        let (width, height) = self.points;
        let mode = Mode::init(Mode::alloc(), width, height, REFRESH_RATE);
        let settings = Settings::new();
        settings.set_modes(&NSArray::from_retained_slice(&[mode]));
        settings.set_retina(u32::from(self.pixels_per_point == RETINA));
        settings
    }

    fn is_shown_by(&self, mode: &CGDisplayMode) -> bool {
        let mode = Some(mode);
        let side = |length: usize| u32::try_from(length).unwrap_or_default();
        let points = (
            side(CGDisplayMode::width(mode)),
            side(CGDisplayMode::height(mode)),
        );
        let pixels = (
            side(CGDisplayMode::pixel_width(mode)),
            side(CGDisplayMode::pixel_height(mode)),
        );
        (points, pixels) == (self.points, self.pixels())
    }

    fn show_on(&self, id: u32) -> bool {
        let asked = Instant::now();
        while asked.elapsed() < READY_TIMEOUT {
            if CGDisplayCopyDisplayMode(id).is_some_and(|mode| self.is_shown_by(&mode)) {
                return true;
            }
            if let Some(mode) = modes(id).iter().find(|mode| self.is_shown_by(mode)) {
                let answer = unsafe { CGDisplaySetDisplayMode(id, Some(&mode), None) };
                if answer != CGError::Success {
                    return false;
                }
            }
            thread::sleep(READY_POLL);
        }
        false
    }
}

fn modes(id: u32) -> CFRetained<CFArray<CGDisplayMode>> {
    let with_retina = CFDictionary::from_slices(
        &[unsafe { kCGDisplayShowDuplicateLowResolutionModes }],
        &[CFBoolean::new(true)],
    );
    unsafe { CGDisplayCopyAllDisplayModes(id, Some(with_retina.as_opaque())) }.map_or_else(
        || CFArray::from_objects(&[]),
        |modes| unsafe { CFRetained::cast_unchecked(modes) },
    )
}

pub fn can_virtual() -> bool {
    [
        c"CGVirtualDisplay",
        c"CGVirtualDisplayDescriptor",
        c"CGVirtualDisplayMode",
        c"CGVirtualDisplaySettings",
    ]
    .into_iter()
    .all(|name| AnyClass::get(name).is_some())
}

pub fn current_id() -> Option<u32> {
    current().as_ref().map(|display| display.0.id())
}

pub fn remove_virtual() {
    current().take();
}

pub fn add_virtual(w: u32, h: u32, scale: f32) -> Result<String, Msg> {
    if !can_virtual() {
        return Err(msg!(
            "Esse Mac não oferece telas virtuais",
            "That Mac does not offer virtual displays"
        ));
    }
    let mut current = current();
    current.take();
    let shape = Shape::of_window((w, h), scale);
    let display = VirtualDisplay::init(VirtualDisplay::alloc(), &shape.descriptor())
        .filter(|display| display.apply(&shape.settings()))
        .ok_or_else(|| {
            msg!(
                "Esse Mac não conseguiu criar a tela virtual",
                "That Mac could not create the virtual display"
            )
        })?;
    let id = display.id();
    if !shape.show_on(id) {
        log::report(
            t!("tela virtual", "virtual display"),
            t!(
                "o macOS escolheu outra resolução",
                "macOS chose another resolution"
            ),
        );
    }
    *current = Some(SendCf(display));
    Ok(id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_window_in_the_density_of_its_screen() {
        let plain = Shape::of_window((1920, 1080), 1.25);
        assert_eq!((plain.points, plain.pixels()), ((1920, 1080), (1920, 1080)));
        let retina = Shape::of_window((2880, 1800), 2.0);
        assert_eq!(
            (retina.points, retina.pixels()),
            ((1440, 900), (2880, 1800))
        );
    }

    #[test]
    fn stays_within_what_the_mac_survives() {
        for scale in [1.0, 2.0, f32::NAN, f32::INFINITY] {
            let largest = Shape::of_window((u32::MAX, u32::MAX), scale);
            assert_eq!(largest.pixels(), LARGEST_PIXELS);
            let smallest = Shape::of_window((0, 0), scale);
            assert_eq!(smallest.points, SMALLEST_POINTS);
        }
    }

    #[test]
    fn this_macos_has_the_classes() {
        assert!(can_virtual());
    }
}
