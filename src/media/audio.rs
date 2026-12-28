use std::collections::VecDeque;
use unsafe_libopus::{
    OPUS_APPLICATION_RESTRICTED_LOWDELAY, OPUS_SET_BITRATE_REQUEST, OpusDecoder, OpusEncoder,
    opus_decode_float, opus_decoder_create, opus_decoder_destroy, opus_encode_float,
    opus_encoder_create, opus_encoder_ctl, opus_encoder_destroy,
};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;
const SAMPLES_PER_MS: usize = SAMPLE_RATE as usize / 1000 * CHANNELS;

const PACKET_FRAMES: usize = SAMPLE_RATE as usize / 100;
const PACKET_SAMPLES: usize = PACKET_FRAMES * CHANNELS;
const LARGEST_PACKET: usize = 1276;
const LONGEST_PACKET_FRAMES: usize = SAMPLE_RATE as usize * 120 / 1000;
const BITRATE: i32 = 160_000;
const SILENCE: f32 = 1e-5;
const SILENT_PACKETS_BEFORE_PAUSE: u32 = 30;

pub struct Encoder<F: FnMut(Vec<u8>)> {
    opus: *mut OpusEncoder,
    pending: Vec<f32>,
    silent_packets: u32,
    output: F,
}

unsafe impl<F: FnMut(Vec<u8>) + Send> Send for Encoder<F> {}

impl<F: FnMut(Vec<u8>)> Encoder<F> {
    pub fn new(output: F) -> Option<Self> {
        let mut error = 0;
        let opus = unsafe {
            opus_encoder_create(
                SAMPLE_RATE as i32,
                CHANNELS as i32,
                OPUS_APPLICATION_RESTRICTED_LOWDELAY,
                &mut error,
            )
        };
        if opus.is_null() || error != 0 {
            return None;
        }
        unsafe { opus_encoder_ctl!(opus, OPUS_SET_BITRATE_REQUEST, BITRATE) };
        Some(Encoder {
            opus,
            pending: Vec::with_capacity(PACKET_SAMPLES * 2),
            silent_packets: 0,
            output,
        })
    }

    pub fn push(&mut self, samples: &[f32]) {
        self.pending.extend_from_slice(samples);
        while self.pending.len() >= PACKET_SAMPLES {
            let quiet = self.pending[..PACKET_SAMPLES]
                .iter()
                .all(|s| s.abs() < SILENCE);
            self.silent_packets = if quiet { self.silent_packets + 1 } else { 0 };
            if self.silent_packets < SILENT_PACKETS_BEFORE_PAUSE
                && let Some(packet) = self.encode_first()
            {
                (self.output)(packet);
            }
            self.pending.drain(..PACKET_SAMPLES);
        }
    }

    fn encode_first(&mut self) -> Option<Vec<u8>> {
        let mut packet = vec![0u8; LARGEST_PACKET];
        let written = unsafe {
            opus_encode_float(
                self.opus,
                self.pending.as_ptr(),
                PACKET_FRAMES as i32,
                packet.as_mut_ptr(),
                packet.len() as i32,
            )
        };
        packet.truncate(usize::try_from(written).ok().filter(|n| *n > 0)?);
        Some(packet)
    }
}

impl<F: FnMut(Vec<u8>)> Drop for Encoder<F> {
    fn drop(&mut self) {
        unsafe { opus_encoder_destroy(self.opus) }
    }
}

pub struct Decoder(*mut OpusDecoder);

unsafe impl Send for Decoder {}

impl Decoder {
    pub fn new() -> Option<Self> {
        let mut error = 0;
        let opus = unsafe { opus_decoder_create(SAMPLE_RATE as i32, CHANNELS as i32, &mut error) };
        (!opus.is_null() && error == 0).then_some(Decoder(opus))
    }

    pub fn decode(&mut self, packet: &[u8]) -> Vec<f32> {
        let mut samples = vec![0f32; LONGEST_PACKET_FRAMES * CHANNELS];
        let frames = unsafe {
            opus_decode_float(
                &mut *self.0,
                packet.as_ptr(),
                packet.len() as i32,
                samples.as_mut_ptr(),
                LONGEST_PACKET_FRAMES as i32,
                0,
            )
        };
        samples.truncate(frames.max(0) as usize * CHANNELS);
        samples
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { opus_decoder_destroy(self.0) }
    }
}

#[derive(Default)]
pub struct JitterBuffer {
    samples: VecDeque<f32>,
    primed: bool,
}

impl JitterBuffer {
    const TARGET: usize = SAMPLES_PER_MS * 40;
    const LIMIT: usize = SAMPLES_PER_MS * 160;

    pub fn push(&mut self, samples: &[f32]) {
        self.samples.extend(samples);
        if self.samples.len() > Self::LIMIT {
            let excess = self.samples.len() - Self::TARGET;
            self.samples.drain(..excess - excess % CHANNELS);
        }
    }

    pub fn pull(&mut self, out: &mut [f32]) {
        self.primed |= self.samples.len() >= Self::TARGET;
        if self.primed && self.samples.len() >= out.len() {
            let next = self.samples.drain(..out.len());
            for (o, s) in out.iter_mut().zip(next) {
                *o = s;
            }
        } else {
            self.primed = false;
            out.fill(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn opus_roundtrip_and_silence() {
        let packets = Arc::new(Mutex::new(Vec::new()));
        let sent = packets.clone();
        let mut encoder = Encoder::new(move |b| sent.lock().unwrap().push(b)).unwrap();
        let tone: Vec<f32> = (0..SAMPLE_RATE)
            .flat_map(|i| [(i as f32 * 0.0576).sin() * 0.5; CHANNELS])
            .collect();
        encoder.push(&tone);
        assert_eq!(packets.lock().unwrap().len(), 100);

        let mut decoder = Decoder::new().unwrap();
        let samples: Vec<f32> = packets
            .lock()
            .unwrap()
            .iter()
            .flat_map(|b| decoder.decode(b))
            .collect();
        assert_eq!(samples.len(), tone.len());
        let settled = &samples[9600..];
        let loudness = (settled.iter().map(|s| s * s).sum::<f32>() / settled.len() as f32).sqrt();
        assert!((0.25..0.45).contains(&loudness), "{loudness}");

        encoder.push(&vec![0.0; tone.len() * 2]);
        assert!(packets.lock().unwrap().len() < 140);
    }

    #[test]
    fn a_broken_packet_is_only_silence() {
        assert!(Decoder::new().unwrap().decode(&[0xff; 3]).len() <= LONGEST_PACKET_FRAMES * 2);
    }

    #[test]
    fn jitter_bounds_latency() {
        let mut jitter = JitterBuffer::default();
        for _ in 0..100 {
            jitter.push(&[0.1; PACKET_SAMPLES]);
        }
        assert!(jitter.samples.len() <= JitterBuffer::LIMIT);
        let mut out = [1.0; PACKET_SAMPLES];
        jitter.pull(&mut out);
        assert_eq!(out[0], 0.1);
    }

    #[test]
    fn jitter_waits_before_starting_again() {
        let mut jitter = JitterBuffer::default();
        let mut out = [1.0; PACKET_SAMPLES];
        jitter.push(&[0.1; PACKET_SAMPLES]);
        jitter.pull(&mut out);
        assert_eq!(out, [0.0; PACKET_SAMPLES], "not enough to start");
        jitter.push(&[0.1; JitterBuffer::TARGET]);
        jitter.pull(&mut out);
        assert_eq!(out, [0.1; PACKET_SAMPLES]);
    }
}
