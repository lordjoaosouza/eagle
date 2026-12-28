use super::SendCf;
use super::screen_capture::{begin, shareable_displays, system_message, whole_display};
use crate::i18n::Msg;
use crate::media::audio::{CHANNELS, JitterBuffer, SAMPLE_RATE};
use crate::platform::AudioCallback;
use crate::{log, msg, t};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_core_audio_types::{AudioBuffer, AudioBufferList};
use objc2_core_foundation::CFRetained;
use objc2_core_media::{CMBlockBuffer, CMSampleBuffer, CMTime};
use objc2_foundation::NSObject;
use objc2_screen_capture_kit::{
    SCDisplay, SCStream, SCStreamConfiguration, SCStreamOutput, SCStreamOutputType,
};
use std::any::Any;
use std::ptr::{NonNull, null_mut};
use std::sync::{Arc, Mutex};

const HOUR: i64 = 3600;

struct Listener {
    callback: AudioCallback,
    samples: Vec<f32>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "EagleAudio"]
    #[ivars = Mutex<Listener>]
    struct Output;

    unsafe impl NSObjectProtocol for Output {}

    unsafe impl SCStreamOutput for Output {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn output(&self, _stream: &SCStream, sample: &CMSampleBuffer, _: SCStreamOutputType) {
            let mut listener = self.ivars().lock().unwrap();
            let Listener { callback, samples } = &mut *listener;
            samples.clear();
            if interleave(sample, samples) {
                callback(samples);
            }
        }
    }
);

#[repr(C)]
struct StereoBufferList {
    list: AudioBufferList,
    _second: AudioBuffer,
}

fn interleave(sample: &CMSampleBuffer, out: &mut Vec<f32>) -> bool {
    unsafe {
        let mut buffers: StereoBufferList = std::mem::zeroed();
        let mut block: *mut CMBlockBuffer = null_mut();
        let error = sample.audio_buffer_list_with_retained_block_buffer(
            null_mut(),
            &mut buffers.list,
            size_of::<StereoBufferList>(),
            None,
            None,
            0,
            &mut block,
        );
        if error != 0 {
            return false;
        }
        let _owner = NonNull::new(block).map(|b| CFRetained::from_raw(b));
        let count = (buffers.list.mNumberBuffers as usize).min(CHANNELS);
        match std::slice::from_raw_parts(buffers.list.mBuffers.as_ptr(), count) {
            [left, right] => {
                for (l, r) in samples_of(left).iter().zip(samples_of(right)) {
                    out.extend_from_slice(&[*l, *r]);
                }
            }
            [stereo] if stereo.mNumberChannels as usize == CHANNELS => {
                out.extend_from_slice(samples_of(stereo));
            }
            [mono] => out.extend(samples_of(mono).iter().flat_map(|s| [*s; CHANNELS])),
            _ => return false,
        }
    }
    true
}

unsafe fn samples_of(buffer: &AudioBuffer) -> &[f32] {
    if buffer.mData.is_null() {
        return &[];
    }
    let count = buffer.mDataByteSize as usize / size_of::<f32>();
    unsafe { std::slice::from_raw_parts(buffer.mData as *const f32, count) }
}

struct Capture {
    stream: SendCf<Retained<SCStream>>,
    _output: SendCf<Retained<Output>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe { self.stream.0.stopCaptureWithCompletionHandler(None) }
    }
}

pub fn start_audio(callback: AudioCallback) -> Result<Box<dyn Any>, Msg> {
    let display = shareable_displays()?
        .firstObject()
        .ok_or_else(|| msg!("Nenhuma tela", "No display"))?;
    let output: Retained<Output> = {
        let samples = Vec::new();
        let this = Output::alloc().set_ivars(Mutex::new(Listener { callback, samples }));
        unsafe { msg_send![super(this), init] }
    };
    let stream = open_stream(&display, &output)?;
    begin(&stream)?;
    Ok(Box::new(Capture {
        stream: SendCf(stream),
        _output: SendCf(output),
    }))
}

fn open_stream(display: &SCDisplay, output: &Output) -> Result<Retained<SCStream>, Msg> {
    unsafe {
        let c = SCStreamConfiguration::new();
        c.setCapturesAudio(true);
        c.setChannelCount(CHANNELS as isize);
        c.setSampleRate(SAMPLE_RATE as isize);
        c.setExcludesCurrentProcessAudio(true);
        c.setMinimumFrameInterval(CMTime::new(HOUR, 1));
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &whole_display(display),
            &c,
            None,
        );
        let queue = DispatchQueue::new("eagle.audio", None);
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(output),
                SCStreamOutputType::Audio,
                Some(&queue),
            )
            .map_err(|e| system_message(&e))?;
        Ok(stream)
    }
}

pub struct Player {
    jitter: Arc<Mutex<JitterBuffer>>,
    _stream: cpal::Stream,
}

impl Player {
    pub fn new() -> Option<Player> {
        let jitter = Arc::new(Mutex::new(JitterBuffer::default()));
        let device = cpal::default_host().default_output_device()?;
        let config = cpal::StreamConfig {
            channels: CHANNELS as u16,
            sample_rate: SAMPLE_RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let source = jitter.clone();
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    source.lock().unwrap().pull(out);
                },
                |e| log::report(t!("áudio", "audio"), e),
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(Player {
            jitter,
            _stream: stream,
        })
    }

    pub fn push(&self, samples: &[f32]) {
        self.jitter.lock().unwrap().push(samples);
    }
}
