use super::quality::Limits;
use std::collections::VecDeque;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

const ASSUMED_ROUND_TRIP: f64 = 0.03;
const FRAMES_IN_FLIGHT: RangeInclusive<usize> = 3..=20;
const FRAMES_BEYOND_ROUND_TRIP: usize = 2;

const RELEARN_MINIMUM_AFTER: Duration = Duration::from_secs(20);
const SMOOTHING: f64 = 0.2;
const MEASURE_WINDOW: f64 = 1.0;
const SHORTEST_MEASURE: f64 = 0.05;

const DECREASE_AT_MOST_EVERY: Duration = Duration::from_millis(250);
const INCREASE_AT_MOST_EVERY: Duration = Duration::from_millis(600);
const CONGESTED_QUEUE: f64 = 0.045;
const CONGESTED_SHARE_OF_DELAY: f64 = 0.25;
const EMPTY_QUEUE: f64 = 0.018;
const EMPTY_SHARE_OF_DELAY: f64 = 0.1;
const DECREASE: f64 = 0.75;
const LARGEST_DECREASE: f64 = 0.4;
const SHARE_OF_MEASURED: f64 = 0.95;
const INCREASE: f64 = 1.12;
const IGNORED_CHANGE_DIVISOR: u32 = 50;

struct InFlight {
    seq: u32,
    sent_at: Instant,
    bytes: usize,
}

pub struct RateController {
    in_flight: VecDeque<InFlight>,
    limits: Limits,
    bitrate: u32,
    lowest_delay: Option<f64>,
    smooth_delay: Option<f64>,
    last_change: Instant,
    minimum_learned_at: Instant,
    window_bytes: usize,
    window_start: Instant,
}

impl RateController {
    pub fn new(limits: Limits, now: Instant) -> Self {
        RateController {
            in_flight: VecDeque::new(),
            limits,
            bitrate: limits.start,
            lowest_delay: None,
            smooth_delay: None,
            last_change: now,
            minimum_learned_at: now,
            window_bytes: 0,
            window_start: now,
        }
    }

    pub fn bitrate(&self) -> u32 {
        self.bitrate
    }

    pub fn sent(&mut self, seq: u32, bytes: usize, now: Instant) {
        self.in_flight.push_back(InFlight {
            seq,
            sent_at: now,
            bytes,
        });
    }

    pub fn has_room(&self) -> bool {
        let interval = 1.0 / f64::from(self.limits.fps);
        let round_trip = self.lowest_delay.unwrap_or(ASSUMED_ROUND_TRIP);
        let frames = (round_trip / interval).ceil() as usize + FRAMES_BEYOND_ROUND_TRIP;
        self.in_flight.len() < frames.clamp(*FRAMES_IN_FLIGHT.start(), *FRAMES_IN_FLIGHT.end())
    }

    pub fn acknowledged(&mut self, seq: u32, now: Instant) {
        let Some(delay) = self.take_acknowledged(seq, now) else {
            return;
        };
        let (lowest, smooth) = self.learn_delay(delay, now);
        let measured = self.measured_bitrate(now);
        let queue = smooth - lowest;
        let since_change = now - self.last_change;
        let bitrate = f64::from(self.bitrate);

        let congested = queue > CONGESTED_QUEUE + lowest * CONGESTED_SHARE_OF_DELAY;
        let empty = queue < EMPTY_QUEUE + lowest * EMPTY_SHARE_OF_DELAY;
        let next = if congested && since_change > DECREASE_AT_MOST_EVERY {
            (bitrate * DECREASE)
                .min(measured.max(f64::from(self.limits.floor)) * SHARE_OF_MEASURED)
                .max(bitrate * LARGEST_DECREASE)
        } else if empty && since_change > INCREASE_AT_MOST_EVERY {
            bitrate * INCREASE
        } else {
            return;
        };
        self.last_change = now;
        let next = (next as u32).clamp(self.limits.floor, self.limits.ceiling);
        if next.abs_diff(self.bitrate) >= self.bitrate / IGNORED_CHANGE_DIVISOR {
            self.bitrate = next;
        }
    }

    fn take_acknowledged(&mut self, seq: u32, now: Instant) -> Option<f64> {
        let mut delay = None;
        while let Some(frame) = self
            .in_flight
            .pop_front_if(|f| seq.wrapping_sub(f.seq) as i32 >= 0)
        {
            self.window_bytes += frame.bytes;
            delay = Some((now - frame.sent_at).as_secs_f64());
        }
        delay
    }

    fn learn_delay(&mut self, delay: f64, now: Instant) -> (f64, f64) {
        if now - self.minimum_learned_at > RELEARN_MINIMUM_AFTER {
            self.minimum_learned_at = now;
            self.lowest_delay = Some(self.smooth_delay.map_or(delay, |s| s.max(delay)));
        }
        let lowest = self.lowest_delay.map_or(delay, |l| l.min(delay));
        let smooth = self
            .smooth_delay
            .map_or(delay, |s| s * (1.0 - SMOOTHING) + delay * SMOOTHING);
        self.lowest_delay = Some(lowest);
        self.smooth_delay = Some(smooth);
        (lowest, smooth)
    }

    fn measured_bitrate(&mut self, now: Instant) -> f64 {
        let seconds = (now - self.window_start).as_secs_f64();
        let measured = self.window_bytes as f64 * 8.0 / seconds.max(SHORTEST_MEASURE);
        if seconds > MEASURE_WINDOW {
            self.window_start = now;
            self.window_bytes = 0;
        }
        measured
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::Quality;

    const FPS: f64 = 60.0;

    fn simulate(capacity: f64, round_trip: f64, seconds: u32) -> (u32, f64) {
        let t0 = Instant::now();
        let at = |s| t0 + Duration::from_secs_f64(s);
        let seconds = f64::from(seconds);
        let mut rate = RateController::new(Quality::Auto.into(), t0);
        let (mut link_free_at, mut now, mut seq) = (0.0f64, 0.0f64, 0u32);
        let mut acks: VecDeque<(f64, u32)> = VecDeque::new();
        let mut longest_queue = 0.0f64;
        while now < seconds {
            while let Some((t, s)) = acks.pop_front_if(|a| a.0 <= now) {
                rate.acknowledged(s, at(t));
            }
            if rate.has_room() {
                let bytes = f64::from(rate.bitrate()) / 8.0 / FPS;
                link_free_at = link_free_at.max(now) + bytes * 8.0 / capacity;
                if now > seconds * 0.5 {
                    longest_queue = longest_queue.max(link_free_at - now);
                }
                rate.sent(seq, bytes as usize, at(now));
                acks.push_back((link_free_at + round_trip, seq));
                seq += 1;
            }
            now += 1.0 / FPS;
        }
        (rate.bitrate(), longest_queue)
    }

    #[test]
    fn finds_link_capacity() {
        let limits = Limits::from(Quality::Auto);
        let (bitrate, _) = simulate(200e6, 0.005, 20);
        assert_eq!(bitrate, limits.ceiling, "fast link reaches the ceiling");
        let (bitrate, queue) = simulate(6e6, 0.04, 40);
        assert!(
            (2_500_000..7_500_000).contains(&bitrate),
            "slow link: {bitrate}"
        );
        assert!(queue < 0.35, "delay stays bounded: {queue}");
        let (bitrate, _) = simulate(60e6, 0.22, 60);
        assert!(
            bitrate > limits.start,
            "long distance alone is not congestion: {bitrate}"
        );
    }

    #[test]
    fn stalls_stop_encoding() {
        let t = Instant::now();
        let mut rate = RateController::new(Quality::Auto.into(), t);
        let mut sent = 0;
        while rate.has_room() {
            rate.sent(sent, 1000, t);
            sent += 1;
        }
        assert!(sent <= 5);
        rate.acknowledged(sent - 1, t + Duration::from_millis(10));
        assert!(rate.has_room());
    }
}
