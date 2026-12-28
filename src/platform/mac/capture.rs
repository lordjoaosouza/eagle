use super::encode::Encoder;
use super::screen_capture::{begin, shareable_displays, system_message, whole_display};
use super::{SendCf, cursor};
use crate::i18n::Msg;
use crate::media::pacer::{Action, Pacer};
use crate::platform::{Sink, Video, VideoConfig};
use crate::{log, msg, t};
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGDisplayCopyDisplayMode, CGDisplayMode, kCGColorSpaceSRGB,
    kCGDisplayStreamYCbCrMatrix_ITU_R_709_2,
};
use objc2_core_media::{CMSampleBuffer, kCMTimeZero};
use objc2_core_video::{CVPixelBuffer, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange};
use objc2_foundation::{NSError, NSObject};
use objc2_screen_capture_kit::{
    SCDisplay, SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamOutput,
    SCStreamOutputType,
};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const WIDEST_PICTURE: u32 = 4096;
const PICTURES_IN_USE: isize = 4;
const IDLE_WAIT: Duration = Duration::from_secs(1);
const CURSOR_INTERVAL: Duration = Duration::from_millis(40);

#[derive(Default)]
struct Slot {
    frame: Option<SendCf<CFRetained<CVPixelBuffer>>>,
    is_fresh: bool,
    key_wanted: bool,
    poked: bool,
}

struct Shared {
    slot: Mutex<Slot>,
    wake: Condvar,
    stopping: AtomicBool,
    dead: AtomicBool,
    sink: Arc<dyn Sink>,
}

impl Shared {
    fn change(&self, f: impl FnOnce(&mut Slot)) {
        f(&mut self.slot.lock().unwrap());
        self.wake.notify_one();
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "EagleCapture"]
    #[ivars = Arc<Shared>]
    struct Output;

    unsafe impl NSObjectProtocol for Output {}

    unsafe impl SCStreamOutput for Output {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn output(&self, _stream: &SCStream, sample: &CMSampleBuffer, _kind: SCStreamOutputType) {
            if let Some(image) = unsafe { sample.image_buffer() } {
                self.ivars().change(|slot| {
                    slot.frame = Some(SendCf(image));
                    slot.is_fresh = true;
                });
            }
        }
    }

    unsafe impl SCStreamDelegate for Output {
        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _stream: &SCStream, error: &NSError) {
            log::report(
                t!("captura interrompida", "capture interrupted"),
                error.localizedDescription(),
            );
            self.ivars().dead.store(true, Relaxed);
        }
    }
);

impl Output {
    fn new(shared: Arc<Shared>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(shared);
        unsafe { msg_send![super(this), init] }
    }
}

struct MacVideo {
    shared: Arc<Shared>,
    stream: SendCf<Retained<SCStream>>,
    _output: SendCf<Retained<Output>>,
    encoding: Option<JoinHandle<()>>,
}

impl Video for MacVideo {
    fn keyframe(&self) {
        self.shared.change(|slot| slot.key_wanted = true);
    }

    fn poke(&self) {
        self.shared.change(|slot| slot.poked = true);
    }

    fn is_alive(&self) -> bool {
        !self.shared.dead.load(Relaxed)
    }
}

impl Drop for MacVideo {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Relaxed);
        self.shared.wake.notify_all();
        unsafe { self.stream.0.stopCaptureWithCompletionHandler(None) };
        if let Some(t) = self.encoding.take() {
            let _ = t.join();
        }
    }
}

pub fn start_video(cfg: VideoConfig, sink: Arc<dyn Sink>) -> Result<Box<dyn Video>, Msg> {
    let id: u32 = cfg
        .display
        .parse()
        .map_err(|_| msg!("Tela inválida", "Invalid display"))?;
    let display = shareable_displays()?
        .iter()
        .find(|d| unsafe { d.displayID() } == id)
        .ok_or_else(|| {
            msg!(
                "Essa tela não está mais disponível",
                "That display is no longer available"
            )
        })?;
    let native =
        native_pixels(id).ok_or_else(|| msg!("Essa tela está desligada", "That display is off"))?;
    let size = scaled_down(native, cfg.max_width.unwrap_or(WIDEST_PICTURE));

    let shared = Arc::new(Shared {
        slot: Default::default(),
        wake: Condvar::new(),
        stopping: false.into(),
        dead: false.into(),
        sink: sink.clone(),
    });
    let output = Output::new(shared.clone());
    let stream = open_stream(&display, &output, size)?;
    let encoder = Encoder::new(cfg.codec, size, sink.clone())?;
    begin(&stream)?;
    sink.notice(Msg::default());

    let encoding = thread::Builder::new().name("encoder".into()).spawn({
        let shared = shared.clone();
        move || encode_frames(&shared, encoder, cfg.fps)
    })?;
    thread::spawn({
        let shared = shared.clone();
        move || follow_cursor(&shared)
    });
    Ok(Box::new(MacVideo {
        shared,
        stream: SendCf(stream),
        _output: SendCf(output),
        encoding: Some(encoding),
    }))
}

fn native_pixels(id: u32) -> Option<(u32, u32)> {
    let mode = CGDisplayCopyDisplayMode(id);
    let w = CGDisplayMode::pixel_width(mode.as_deref()) as u32;
    let h = CGDisplayMode::pixel_height(mode.as_deref()) as u32;
    (w > 0 && h > 0).then_some((w, h))
}

fn scaled_down((w, h): (u32, u32), widest: u32) -> (u32, u32) {
    let (w, h) = if w > widest {
        (widest, h * widest / w)
    } else {
        (w, h)
    };
    (w & !1, h & !1)
}

fn ask_for_what_the_encoder_takes(c: &SCStreamConfiguration, (width, height): (u32, u32)) {
    unsafe {
        c.setPixelFormat(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange);
        c.setColorMatrix(kCGDisplayStreamYCbCrMatrix_ITU_R_709_2);
        c.setColorSpaceName(kCGColorSpaceSRGB);
        c.setHeight(height as usize);
        c.setWidth(width as usize);
    }
}

fn open_stream(
    display: &SCDisplay,
    output: &Output,
    size: (u32, u32),
) -> Result<Retained<SCStream>, Msg> {
    unsafe {
        let c = SCStreamConfiguration::new();
        ask_for_what_the_encoder_takes(&c, size);
        c.setShowsCursor(false);
        c.setQueueDepth(PICTURES_IN_USE);
        c.setMinimumFrameInterval(kCMTimeZero);
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &whole_display(display),
            &c,
            Some(ProtocolObject::from_ref(output)),
        );
        let queue = DispatchQueue::new("eagle.capture", None);
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(output),
                SCStreamOutputType::Screen,
                Some(&queue),
            )
            .map_err(|e| system_message(&e))?;
        Ok(stream)
    }
}

fn encode_frames(shared: &Shared, mut encoder: Encoder, fps: u32) {
    let mut pacer = Pacer::new(fps, Instant::now());
    let mut wait = IDLE_WAIT;
    while !shared.stopping.load(Relaxed) {
        let frame = wait_for_news(shared, wait, &mut pacer);
        wait = match pacer.poll(Instant::now(), shared.sink.has_room()) {
            Action::Encode { key } => {
                if let Some(frame) = frame {
                    encoder.set_bitrate(shared.sink.bitrate());
                    if !encoder.encode(&frame, key) {
                        log::report(
                            t!("codificador", "encoder"),
                            t!("parou; recomeçando", "stopped; restarting"),
                        );
                        shared.dead.store(true, Relaxed);
                        return;
                    }
                }
                Duration::ZERO
            }
            Action::Wait(d) => d,
            Action::Idle => IDLE_WAIT,
        };
    }
}

fn wait_for_news(
    shared: &Shared,
    wait: Duration,
    pacer: &mut Pacer,
) -> Option<CFRetained<CVPixelBuffer>> {
    let mut slot = shared.slot.lock().unwrap();
    if !slot.is_fresh && !slot.key_wanted && !slot.poked {
        slot = shared.wake.wait_timeout(slot, wait).unwrap().0;
    }
    slot.poked = false;
    if std::mem::take(&mut slot.is_fresh) {
        pacer.frame();
    }
    if std::mem::take(&mut slot.key_wanted) {
        pacer.want_key();
    }
    slot.frame.as_ref().map(|f| f.0.clone())
}

fn follow_cursor(shared: &Shared) {
    let mut last = None;
    while !shared.stopping.load(Relaxed) && !shared.dead.load(Relaxed) {
        let now = autoreleasepool(|_| cursor::current());
        if now.is_some() && now != last {
            shared.sink.cursor(now.clone());
            last = now;
        }
        thread::sleep(CURSOR_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::scaled_down;

    #[test]
    fn pictures_keep_their_shape_and_even_sides() {
        assert_eq!(scaled_down((3024, 1964), 4096), (3024, 1964));
        assert_eq!(scaled_down((5120, 2880), 4096), (4096, 2304));
        assert_eq!(scaled_down((3024, 1964), 1600), (1600, 1038));
        assert_eq!(scaled_down((1081, 721), 4096), (1080, 720));
    }
}
