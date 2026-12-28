use crate::media::picture::{Picture, Plane, Planes};
use crate::platform::NeedsKeyframe;
use crate::proto::Codec;
use libloading::Library;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{NonNull, null, null_mut};
use std::sync::OnceLock;

const AVCODEC_AND_AVUTIL: [(u32, u32); 5] = [(62, 60), (61, 59), (60, 58), (59, 57), (58, 56)];
const CODEC_ID_H264: c_int = 27;
const CODEC_ID_HEVC: c_int = 173;
const PIXEL_FORMAT_YUV420P: c_int = 0;
const PIXEL_FORMAT_YUVJ420P: c_int = 12;
const READS_PAST_THE_END: usize = 64;
const LOW_DELAY: [(&CStr, &CStr); 3] = [
    (c"threads", c"4"),
    (c"thread_type", c"slice"),
    (c"flags", c"low_delay"),
];

type Opaque = *mut c_void;

struct Ffmpeg {
    find_decoder: unsafe extern "C" fn(c_int) -> Opaque,
    alloc_context: unsafe extern "C" fn(Opaque) -> Opaque,
    open: unsafe extern "C" fn(Opaque, Opaque, *mut Opaque) -> c_int,
    free_context: unsafe extern "C" fn(*mut Opaque),
    send_packet: unsafe extern "C" fn(Opaque, Opaque) -> c_int,
    receive_frame: unsafe extern "C" fn(Opaque, Opaque) -> c_int,
    alloc_packet: unsafe extern "C" fn() -> Opaque,
    free_packet: unsafe extern "C" fn(*mut Opaque),
    alloc_frame: unsafe extern "C" fn() -> Opaque,
    free_frame: unsafe extern "C" fn(*mut Opaque),
    set_option: unsafe extern "C" fn(Opaque, *const c_char, *const c_char, c_int) -> c_int,
    _avcodec: Library,
    _avutil: Library,
}

#[repr(C)]
struct AvFrame {
    data: [*const u8; 8],
    linesize: [c_int; 8],
    extended_data: *const c_void,
    width: c_int,
    height: c_int,
    samples: c_int,
    format: c_int,
}

#[repr(C)]
struct AvPacket {
    buf: Opaque,
    pts: i64,
    dts: i64,
    data: *const u8,
    size: c_int,
}

impl Ffmpeg {
    fn installed() -> Option<&'static Ffmpeg> {
        static FFMPEG: OnceLock<Option<Ffmpeg>> = OnceLock::new();
        FFMPEG.get_or_init(|| unsafe { Ffmpeg::load() }).as_ref()
    }

    unsafe fn load() -> Option<Ffmpeg> {
        let (avcodec, avutil) = AVCODEC_AND_AVUTIL.iter().find_map(|(codec, util)| unsafe {
            Some((
                Library::new(format!("libavcodec.so.{codec}")).ok()?,
                Library::new(format!("libavutil.so.{util}")).ok()?,
            ))
        })?;
        macro_rules! symbol {
            ($library:ident, $name:literal) => {
                *unsafe { $library.get($name) }.ok()?
            };
        }
        Some(Ffmpeg {
            find_decoder: symbol!(avcodec, b"avcodec_find_decoder"),
            alloc_context: symbol!(avcodec, b"avcodec_alloc_context3"),
            open: symbol!(avcodec, b"avcodec_open2"),
            free_context: symbol!(avcodec, b"avcodec_free_context"),
            send_packet: symbol!(avcodec, b"avcodec_send_packet"),
            receive_frame: symbol!(avcodec, b"avcodec_receive_frame"),
            alloc_packet: symbol!(avcodec, b"av_packet_alloc"),
            free_packet: symbol!(avcodec, b"av_packet_free"),
            alloc_frame: symbol!(avutil, b"av_frame_alloc"),
            free_frame: symbol!(avutil, b"av_frame_free"),
            set_option: symbol!(avutil, b"av_opt_set"),
            _avcodec: avcodec,
            _avutil: avutil,
        })
    }

    fn decoder(&self, codec: Codec) -> Option<NonNull<c_void>> {
        let id = match codec {
            Codec::H264 => CODEC_ID_H264,
            Codec::Hevc => CODEC_ID_HEVC,
        };
        NonNull::new(unsafe { (self.find_decoder)(id) })
    }
}

pub fn can_decode(codec: Codec) -> bool {
    Ffmpeg::installed().is_some_and(|f| f.decoder(codec).is_some())
}

pub struct Decoder {
    ffmpeg: &'static Ffmpeg,
    context: Opaque,
    packet: Opaque,
    frame: Opaque,
    padded: Vec<u8>,
}

unsafe impl Send for Decoder {}

impl Decoder {
    pub fn new(codec: Codec) -> Option<Self> {
        let ffmpeg = Ffmpeg::installed()?;
        let codec = ffmpeg.decoder(codec)?.as_ptr();
        let decoder = unsafe {
            Decoder {
                ffmpeg,
                context: (ffmpeg.alloc_context)(codec),
                packet: (ffmpeg.alloc_packet)(),
                frame: (ffmpeg.alloc_frame)(),
                padded: vec![],
            }
        };
        let Decoder {
            context,
            packet,
            frame,
            ..
        } = decoder;
        if context.is_null() || packet.is_null() || frame.is_null() {
            return None;
        }
        for (name, value) in LOW_DELAY {
            unsafe { (ffmpeg.set_option)(context, name.as_ptr(), value.as_ptr(), 0) };
        }
        let result = unsafe { (ffmpeg.open)(context, codec, null_mut()) };
        (result == 0).then_some(decoder)
    }

    pub fn decode(&mut self, data: &[u8]) -> Result<Option<Picture>, NeedsKeyframe> {
        self.padded.clear();
        self.padded.extend_from_slice(data);
        self.padded.resize(data.len() + READS_PAST_THE_END, 0);
        unsafe {
            let packet = &mut *self.packet.cast::<AvPacket>();
            (packet.data, packet.size) = (self.padded.as_ptr(), data.len() as c_int);
            let sent = (self.ffmpeg.send_packet)(self.context, self.packet);
            (packet.data, packet.size) = (null(), 0);
            if sent < 0 {
                return Err(NeedsKeyframe);
            }
            if (self.ffmpeg.receive_frame)(self.context, self.frame) < 0 {
                return Ok(None);
            }
            copy(&*self.frame.cast::<AvFrame>())
                .map(Some)
                .ok_or(NeedsKeyframe)
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe {
            (self.ffmpeg.free_packet)(&mut self.packet);
            (self.ffmpeg.free_frame)(&mut self.frame);
            (self.ffmpeg.free_context)(&mut self.context);
        }
    }
}

unsafe fn copy(frame: &AvFrame) -> Option<Picture> {
    if !matches!(frame.format, PIXEL_FORMAT_YUV420P | PIXEL_FORMAT_YUVJ420P) {
        return None;
    }
    let (width, height) = (
        u32::try_from(frame.width).ok()?,
        u32::try_from(frame.height).ok()?,
    );
    let plane = |n: usize, columns: u32, rows: u32| {
        let stride = u32::try_from(frame.linesize[n]).ok()?;
        if stride < columns || columns == 0 || rows == 0 || frame.data[n].is_null() {
            return None;
        }
        let length = stride as usize * rows as usize;
        let data = unsafe { std::slice::from_raw_parts(frame.data[n], length) }.to_vec();
        Some(Plane { data, stride })
    };
    let (half_width, half_height) = (width.div_ceil(2), height.div_ceil(2));
    Some(Picture {
        w: width,
        h: height,
        planes: Planes::I420 {
            y: plane(0, width, height)?,
            u: plane(1, half_width, half_height)?,
            v: plane(2, half_width, half_height)?,
        },
    })
}
