use super::SendCf;
use crate::media::annexb::nal_units;
use crate::media::picture::{Picture, Plane, Planes};
use crate::platform::NeedsKeyframe;
use crate::proto::Codec;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, kCFAllocatorNull};
use objc2_core_media::*;
use objc2_core_video::*;
use objc2_video_toolbox::*;
use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};

const LENGTH_PREFIX: i32 = 4;

pub fn viewer_codecs() -> Vec<Codec> {
    vec![Codec::Hevc, Codec::H264]
}

type Session = SendCf<CFRetained<VTDecompressionSession>>;
type Format = SendCf<CFRetained<CMFormatDescription>>;

pub struct Decoder {
    codec: Codec,
    parameter_sets: Vec<Vec<u8>>,
    open: Option<(Session, Format)>,
    output: Box<Option<Picture>>,
}

#[derive(PartialEq)]
enum Unit {
    ParameterSet,
    Delimiter,
    Slice,
}

fn unit_kind(codec: Codec, first_byte: u8) -> Unit {
    match (codec, first_byte & 0x1f, first_byte >> 1 & 0x3f) {
        (Codec::H264, 7 | 8, _) | (Codec::Hevc, _, 32..=34) => Unit::ParameterSet,
        (Codec::H264, 9, _) | (Codec::Hevc, _, 35) => Unit::Delimiter,
        _ => Unit::Slice,
    }
}

impl Decoder {
    pub fn new(codec: Codec) -> Option<Self> {
        Some(Decoder {
            codec,
            parameter_sets: vec![],
            open: None,
            output: Box::new(None),
        })
    }

    pub fn decode(&mut self, data: &[u8]) -> Result<Option<Picture>, NeedsKeyframe> {
        let mut parameter_sets = Vec::new();
        let mut sample = Vec::with_capacity(data.len() + 16);
        for unit in nal_units(data) {
            let Some(&first) = unit.first() else { continue };
            match unit_kind(self.codec, first) {
                Unit::ParameterSet => parameter_sets.push(unit.to_vec()),
                Unit::Delimiter => {}
                Unit::Slice => {
                    sample.extend_from_slice(&(unit.len() as u32).to_be_bytes());
                    sample.extend_from_slice(unit);
                }
            }
        }
        let is_new = parameter_sets != self.parameter_sets || self.open.is_none();
        if !parameter_sets.is_empty() && is_new {
            self.parameter_sets = parameter_sets;
            self.close();
            self.open = self.open();
        }
        if sample.is_empty() {
            return self.open.is_some().then_some(None).ok_or(NeedsKeyframe);
        }
        let picture = self.decode_sample(&mut sample);
        picture.map(Some).ok_or(NeedsKeyframe)
    }

    fn decode_sample(&mut self, sample: &mut [u8]) -> Option<Picture> {
        let (session, format) = self.open.as_ref()?;
        let error = unsafe {
            let sample = sample_buffer(sample, &format.0)?;
            *self.output = None;
            let flags = VTDecodeFrameFlags::empty();
            session
                .0
                .decode_frame(&sample, flags, null_mut(), null_mut())
        };
        if error != 0 {
            self.close();
            return None;
        }
        self.output.take()
    }

    fn open(&mut self) -> Option<(Session, Format)> {
        let format = format_description(self.codec, &self.parameter_sets)?;
        let pixel_format =
            CFNumber::new_i32(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange as i32);
        unsafe {
            let attributes =
                CFDictionary::from_slices(&[kCVPixelBufferPixelFormatTypeKey], &[&*pixel_format]);
            let output: *mut Option<Picture> = &mut *self.output;
            let callback = VTDecompressionOutputCallbackRecord {
                decompressionOutputCallback: Some(on_image),
                decompressionOutputRefCon: output.cast(),
            };
            let mut session: *mut VTDecompressionSession = null_mut();
            let error = VTDecompressionSession::create(
                None,
                &format,
                None,
                Some(attributes.as_opaque()),
                &callback,
                NonNull::from(&mut session),
            );
            let session = NonNull::new(session).filter(|_| error == 0)?;
            let session = CFRetained::from_raw(session);
            VTSessionSetProperty(
                &session,
                kVTDecompressionPropertyKey_RealTime,
                Some(CFBoolean::new(true).as_ref()),
            );
            Some((SendCf(session), SendCf(format)))
        }
    }

    fn close(&mut self) {
        if let Some((session, _)) = self.open.take() {
            unsafe { session.0.invalidate() }
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        self.close();
    }
}

fn format_description(
    codec: Codec,
    parameter_sets: &[Vec<u8>],
) -> Option<CFRetained<CMFormatDescription>> {
    let mut pointers: Vec<NonNull<u8>> = parameter_sets
        .iter()
        .map(|set| NonNull::from(set.as_slice()).cast())
        .collect();
    let mut sizes: Vec<usize> = parameter_sets.iter().map(Vec::len).collect();
    let count = pointers.len();
    let pointers = NonNull::new(pointers.as_mut_ptr())?;
    let sizes = NonNull::new(sizes.as_mut_ptr())?;
    let mut format: *const CMFormatDescription = null();
    let out = NonNull::from(&mut format);
    unsafe {
        let error = match codec {
            Codec::H264 => CMVideoFormatDescriptionCreateFromH264ParameterSets(
                None,
                count,
                pointers,
                sizes,
                LENGTH_PREFIX,
                out,
            ),
            Codec::Hevc => CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                None,
                count,
                pointers,
                sizes,
                LENGTH_PREFIX,
                None,
                out,
            ),
        };
        let format = NonNull::new(format.cast_mut()).filter(|_| error == 0)?;
        Some(CFRetained::from_raw(format))
    }
}

unsafe fn sample_buffer(
    sample: &mut [u8],
    format: &CMFormatDescription,
) -> Option<CFRetained<CMSampleBuffer>> {
    let size = sample.len();
    unsafe {
        let mut block: *mut CMBlockBuffer = null_mut();
        let error = CMBlockBuffer::create_with_memory_block(
            None,
            sample.as_mut_ptr().cast(),
            size,
            kCFAllocatorNull,
            null(),
            0,
            size,
            0,
            NonNull::from(&mut block),
        );
        let block = CFRetained::from_raw(NonNull::new(block).filter(|_| error == 0)?);
        let mut buffer: *mut CMSampleBuffer = null_mut();
        let error = CMSampleBuffer::create_ready(
            None,
            Some(&block),
            Some(format),
            1,
            0,
            null(),
            1,
            &size,
            NonNull::from(&mut buffer),
        );
        let buffer = NonNull::new(buffer).filter(|_| error == 0)?;
        Some(CFRetained::from_raw(buffer))
    }
}

unsafe extern "C-unwind" fn on_image(
    output: *mut c_void,
    _: *mut c_void,
    status: i32,
    _: VTDecodeInfoFlags,
    image: *mut CVImageBuffer,
    _: CMTime,
    _: CMTime,
) {
    let output = unsafe { &mut *output.cast::<Option<Picture>>() };
    *output = unsafe { image.as_ref() }
        .filter(|_| status == 0)
        .and_then(copy_nv12);
}

fn copy_nv12(image: &CVImageBuffer) -> Option<Picture> {
    unsafe {
        if CVPixelBufferLockBaseAddress(image, CVPixelBufferLockFlags::ReadOnly) != 0 {
            return None;
        }
        let planes = copy_plane(image, 0).zip(copy_plane(image, 1));
        CVPixelBufferUnlockBaseAddress(image, CVPixelBufferLockFlags::ReadOnly);
        let (y, uv) = planes?;
        Some(Picture {
            w: CVPixelBufferGetWidth(image) as u32,
            h: CVPixelBufferGetHeight(image) as u32,
            planes: Planes::Nv12 { y, uv },
        })
    }
}

unsafe fn copy_plane(image: &CVImageBuffer, index: usize) -> Option<Plane> {
    let stride = CVPixelBufferGetBytesPerRowOfPlane(image, index);
    let rows = CVPixelBufferGetHeightOfPlane(image, index);
    let start = CVPixelBufferGetBaseAddressOfPlane(image, index) as *const u8;
    if start.is_null() {
        return None;
    }
    Some(Plane {
        data: unsafe { std::slice::from_raw_parts(start, stride * rows) }.to_vec(),
        stride: stride as u32,
    })
}
