use super::SendCf;
use crate::i18n::Msg;
use crate::media::annexb::START_CODE;
use crate::msg;
use crate::platform::Sink;
use crate::proto::Codec;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_media::*;
use objc2_core_video::*;
use objc2_video_toolbox::*;
use std::ffi::{c_int, c_void};
use std::ptr::{NonNull, null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;

const LENGTH_PREFIX: usize = START_CODE.len();
const FAILURES_BEFORE_GIVING_UP: u32 = 3;
const MICROSECONDS: i32 = 1_000_000;

struct Context {
    sink: Arc<dyn Sink>,
    codec: Codec,
    size: (u32, u32),
    failures: AtomicU32,
}

pub struct Encoder {
    session: SendCf<CFRetained<VTCompressionSession>>,
    context: Box<Context>,
    bitrate: u32,
    started: Instant,
}

impl Encoder {
    pub fn new(codec: Codec, size: (u32, u32), sink: Arc<dyn Sink>) -> Result<Self, Msg> {
        let context = Box::new(Context {
            sink,
            codec,
            size,
            failures: AtomicU32::new(0),
        });
        let session = create_session(&context).ok_or_else(|| {
            msg!(
                "Esse Mac não conseguiu iniciar o codificador de vídeo",
                "That Mac could not start the video encoder"
            )
        })?;
        encode_as_pictures_arrive(&session);
        describe_colors(&session);
        Ok(Encoder {
            session: SendCf(session),
            context,
            bitrate: 0,
            started: Instant::now(),
        })
    }

    pub fn set_bitrate(&mut self, bits_per_second: u32) {
        if bits_per_second != self.bitrate {
            self.bitrate = bits_per_second;
            set(
                &self.session.0,
                unsafe { kVTCompressionPropertyKey_AverageBitRate },
                CFNumber::new_i32(bits_per_second as i32).as_ref(),
            );
        }
    }

    pub fn encode(&mut self, image: &CVPixelBuffer, key: bool) -> bool {
        let elapsed = self.started.elapsed().as_micros() as i64;
        let time = unsafe { CMTime::new(elapsed, MICROSECONDS) };
        let options = key.then(|| {
            CFDictionary::from_slices(
                &[unsafe { kVTEncodeFrameOptionKey_ForceKeyFrame }],
                &[CFBoolean::new(true).as_ref() as &CFType],
            )
        });
        let error = unsafe {
            self.session.0.encode_frame(
                image,
                time,
                kCMTimeInvalid,
                options.as_ref().map(|p| p.as_opaque()),
                null_mut(),
                null_mut(),
            )
        };
        error == 0 && self.context.failures.load(Relaxed) < FAILURES_BEFORE_GIVING_UP
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            self.session.0.complete_frames(kCMTimeInvalid);
            self.session.0.invalidate();
        }
    }
}

fn create_session(context: &Context) -> Option<CFRetained<VTCompressionSession>> {
    let low_latency = CFDictionary::from_slices(
        &[unsafe { kVTVideoEncoderSpecification_EnableLowLatencyRateControl }],
        &[CFBoolean::new(true).as_ref() as &CFType],
    );
    open_session(context, Some(low_latency.as_opaque())).or_else(|| open_session(context, None))
}

fn open_session(
    context: &Context,
    wanted: Option<&CFDictionary>,
) -> Option<CFRetained<VTCompressionSession>> {
    let codec = match context.codec {
        Codec::H264 => kCMVideoCodecType_H264,
        Codec::Hevc => kCMVideoCodecType_HEVC,
    };
    let (width, height) = (context.size.0 as i32, context.size.1 as i32);
    let refcon = std::ptr::from_ref(context).cast_mut().cast::<c_void>();
    let mut session = null_mut();
    let error = unsafe {
        VTCompressionSession::create(
            None,
            width,
            height,
            codec,
            wanted,
            None,
            None,
            Some(on_packet),
            refcon,
            NonNull::from(&mut session),
        )
    };
    let session = NonNull::new(session).filter(|_| error == 0)?;
    Some(unsafe { CFRetained::from_raw(session) })
}

fn encode_as_pictures_arrive(session: &VTCompressionSession) {
    unsafe {
        set(
            session,
            kVTCompressionPropertyKey_AllowFrameReordering,
            CFBoolean::new(false).as_ref(),
        );
        set(
            session,
            kVTCompressionPropertyKey_RealTime,
            CFBoolean::new(true).as_ref(),
        );
    }
}

fn describe_colors(session: &VTCompressionSession) {
    unsafe {
        set(
            session,
            kVTCompressionPropertyKey_YCbCrMatrix,
            kCVImageBufferYCbCrMatrix_ITU_R_709_2.as_ref(),
        );
        set(
            session,
            kVTCompressionPropertyKey_TransferFunction,
            kCVImageBufferTransferFunction_sRGB.as_ref(),
        );
        set(
            session,
            kVTCompressionPropertyKey_ColorPrimaries,
            kCVImageBufferColorPrimaries_ITU_R_709_2.as_ref(),
        );
    }
}

fn set(session: &VTCompressionSession, key: &CFString, value: &CFType) {
    unsafe { VTSessionSetProperty(session, key, Some(value)) };
}

unsafe extern "C-unwind" fn on_packet(
    context: *mut c_void,
    _: *mut c_void,
    status: i32,
    info: VTEncodeInfoFlags,
    sample: *mut CMSampleBuffer,
) {
    let context = unsafe { &*(context as *const Context) };
    if status == 0 && info.contains(VTEncodeInfoFlags::FrameDropped) {
        return;
    }
    let Some(sample) = (unsafe { sample.as_ref() }).filter(|_| status == 0) else {
        context.failures.fetch_add(1, Relaxed);
        return;
    };
    let Some(mut data) = (unsafe { sample.data_buffer() }).and_then(|b| copy_block(&b)) else {
        return;
    };
    let key = lengths_to_start_codes(&mut data, context.codec);
    if key && let Some(description) = unsafe { sample.format_description() } {
        data.splice(..0, parameter_sets(&description, context.codec));
    }
    context.failures.store(0, Relaxed);
    context.sink.packet(context.codec, key, context.size, data);
}

fn copy_block(block: &CMBlockBuffer) -> Option<Vec<u8>> {
    let mut data = vec![0u8; unsafe { block.data_length() }];
    let start = NonNull::new(data.as_mut_ptr().cast())?;
    let error = unsafe { block.copy_data_bytes(0, data.len(), start) };
    (error == 0 && !data.is_empty()).then_some(data)
}

fn lengths_to_start_codes(data: &mut [u8], codec: Codec) -> bool {
    let mut has_key = false;
    let mut rest = data;
    while let Some((prefix, unit)) = rest.split_first_chunk_mut::<LENGTH_PREFIX>()
        && !unit.is_empty()
    {
        let length = u32::from_be_bytes(*prefix) as usize;
        *prefix = START_CODE;
        has_key |= match codec {
            Codec::H264 => unit[0] & 0x1f == 5,
            Codec::Hevc => (16..=21).contains(&(unit[0] >> 1 & 0x3f)),
        };
        rest = unit.get_mut(length..).unwrap_or_default();
    }
    has_key
}

fn parameter_sets(description: &CMFormatDescription, codec: Codec) -> Vec<u8> {
    let read = match codec {
        Codec::H264 => CMVideoFormatDescriptionGetH264ParameterSetAtIndex,
        Codec::Hevc => CMVideoFormatDescriptionGetHEVCParameterSetAtIndex,
    };
    let mut out = Vec::new();
    for index in 0.. {
        let (mut set, mut size, mut count): (*const u8, usize, usize) = (null(), 0, 0);
        let error = unsafe {
            read(
                description,
                index,
                &mut set,
                &mut size,
                &mut count,
                null_mut::<c_int>(),
            )
        };
        if error != 0 || set.is_null() {
            break;
        }
        out.extend_from_slice(&START_CODE);
        out.extend_from_slice(unsafe { std::slice::from_raw_parts(set, size) });
        if index + 1 >= count {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::picture::Planes;
    use crate::platform::Decoder;
    use crate::proto::CursorShape;
    use std::sync::Mutex;
    use std::time::Duration;

    const SIZE: (u32, u32) = (640, 360);

    #[derive(Default)]
    struct Collect(Mutex<Vec<(bool, Vec<u8>)>>);

    impl Sink for Collect {
        fn has_room(&self) -> bool {
            true
        }
        fn bitrate(&self) -> u32 {
            8_000_000
        }
        fn packet(&self, _: Codec, key: bool, _: (u32, u32), data: Vec<u8>) {
            self.0.lock().unwrap().push((key, data));
        }
        fn cursor(&self, _: Option<CursorShape>) {}
        fn notice(&self, _: Msg) {}
    }

    fn gray_picture(luma: u8) -> CFRetained<CVPixelBuffer> {
        picture(|_| luma)
    }

    fn noise(seed: u32) -> CFRetained<CVPixelBuffer> {
        let mut state = seed + 1;
        picture(move |_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
    }

    fn picture(mut luma: impl FnMut(usize) -> u8) -> CFRetained<CVPixelBuffer> {
        unsafe {
            let mut p: *mut CVPixelBuffer = null_mut();
            let error = CVPixelBufferCreate(
                None,
                SIZE.0 as usize,
                SIZE.1 as usize,
                kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
                None,
                NonNull::from(&mut p),
            );
            assert_eq!(error, 0);
            let p = CFRetained::from_raw(NonNull::new(p).unwrap());
            CVPixelBufferLockBaseAddress(&p, CVPixelBufferLockFlags(0));
            for plane in 0..2 {
                let bytes = CVPixelBufferGetBytesPerRowOfPlane(&p, plane)
                    * CVPixelBufferGetHeightOfPlane(&p, plane);
                let start = CVPixelBufferGetBaseAddressOfPlane(&p, plane) as *mut u8;
                let samples = std::slice::from_raw_parts_mut(start, bytes);
                for (place, sample) in samples.iter_mut().enumerate() {
                    *sample = if plane == 0 { luma(place) } else { 128 };
                }
            }
            CVPixelBufferUnlockBaseAddress(&p, CVPixelBufferLockFlags(0));
            p
        }
    }

    #[test]
    fn hardware_codec_roundtrip() {
        for codec in [Codec::Hevc, Codec::H264] {
            let sink = Arc::new(Collect::default());
            let mut encoder = Encoder::new(codec, SIZE, sink.clone()).unwrap();
            encoder.set_bitrate(8_000_000);
            let levels = [40u8, 120, 200, 90, 160];
            for (i, luma) in levels.iter().enumerate() {
                assert!(encoder.encode(&gray_picture(*luma), i == 0 || i == 3));
                std::thread::sleep(Duration::from_millis(17));
            }
            drop(encoder);
            let packets = sink.0.lock().unwrap();
            let keys: Vec<bool> = packets.iter().map(|p| p.0).collect();
            assert_eq!(keys, [true, false, false, true, false], "{codec:?}");

            let mut decoder = Decoder::new(codec).unwrap();
            assert!(
                decoder.decode(&packets[1].1).is_err(),
                "needs a keyframe first"
            );
            for ((_, data), luma) in packets.iter().zip(levels) {
                let picture = decoder.decode(data).unwrap().unwrap();
                assert_eq!((picture.w, picture.h), SIZE);
                let Planes::Nv12 { y, .. } = picture.planes;
                let center = y.data[180 * y.stride as usize + 320];
                assert!(center.abs_diff(luma) < 12, "{codec:?}: {center} vs {luma}");
            }
        }
    }

    #[test]
    fn a_picture_left_out_for_the_bitrate_is_no_failure() {
        for codec in [Codec::Hevc, Codec::H264] {
            let sink = Arc::new(Collect::default());
            let mut encoder = Encoder::new(codec, SIZE, sink.clone()).unwrap();
            encoder.set_bitrate(50_000);
            for step in 0..30 {
                assert!(encoder.encode(&noise(step), false), "{codec:?} {step}");
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(encoder);
            assert!(!sink.0.lock().unwrap().is_empty(), "{codec:?}");
        }
    }

    #[test]
    fn keyframes_are_recognized() {
        let mut delta = [0, 0, 0, 2, 0x41, 9, 0, 0, 0, 1, 0x65];
        assert!(lengths_to_start_codes(&mut delta, Codec::H264));
        assert_eq!(delta, [0, 0, 0, 1, 0x41, 9, 0, 0, 0, 1, 0x65]);
        let mut cut_short = [0, 0, 0, 200, 0x41, 9];
        assert!(!lengths_to_start_codes(&mut cut_short, Codec::H264));
        assert!(!lengths_to_start_codes(&mut [], Codec::Hevc));
    }
}
