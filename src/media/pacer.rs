use std::time::{Duration, Instant};

const INTERVALS_TO_SHARPEN: u32 = 48;
const INTERVALS_BETWEEN_REPEATS: u32 = 2;
const EARLY_SHARE_OF_INTERVAL: u32 = 10;

#[derive(Debug, PartialEq)]
pub enum Action {
    Encode { key: bool },
    Wait(Duration),
    Idle,
}

pub struct Pacer {
    interval: Duration,
    next_due: Instant,
    sharp_at: Instant,
    pending: bool,
    key_wanted: bool,
    has_frame: bool,
}

impl Pacer {
    pub fn new(fps: u32, now: Instant) -> Self {
        Pacer {
            interval: Duration::from_secs(1) / fps.max(1),
            next_due: now,
            sharp_at: now,
            pending: false,
            key_wanted: true,
            has_frame: false,
        }
    }

    pub fn frame(&mut self) {
        self.pending = true;
        self.has_frame = true;
    }

    pub fn want_key(&mut self) {
        self.key_wanted = true;
    }

    #[cfg(target_os = "linux")]
    pub fn reset(&mut self) {
        self.pending = false;
        self.has_frame = false;
        self.key_wanted = true;
    }

    pub fn poll(&mut self, now: Instant, room: bool) -> Action {
        let has_news = self.pending || self.key_wanted;
        if !self.has_frame || !(has_news || now < self.sharp_at) {
            return Action::Idle;
        }
        let due = if has_news {
            self.next_due
        } else {
            self.next_due + self.interval * (INTERVALS_BETWEEN_REPEATS - 1)
        };
        if now + self.interval / EARLY_SHARE_OF_INTERVAL < due {
            return Action::Wait(due - now);
        }
        if !room {
            return Action::Wait(self.interval);
        }
        if has_news {
            self.sharp_at = now + self.interval * INTERVALS_TO_SHARPEN;
        }
        self.next_due = due.max(now - self.interval / 2) + self.interval;
        self.pending = false;
        Action::Encode {
            key: std::mem::take(&mut self.key_wanted),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FPS: u32 = 60;

    fn run(pacer: &mut Pacer, from: Instant, until: Instant) -> Vec<Instant> {
        let (mut now, mut sent) = (from, vec![]);
        while now < until {
            match pacer.poll(now, true) {
                Action::Wait(time) => now += time,
                Action::Encode { .. } => sent.push(now),
                Action::Idle => break,
            }
        }
        sent
    }

    #[test]
    fn waits_for_a_frame_and_for_room() {
        let start = Instant::now();
        let mut pacer = Pacer::new(FPS, start);
        assert_eq!(pacer.poll(start, true), Action::Idle);
        pacer.frame();
        assert_eq!(pacer.poll(start, false), Action::Wait(pacer.interval));
        assert_eq!(pacer.poll(start, true), Action::Encode { key: true });
    }

    #[test]
    fn keeps_the_pace_when_frames_come_twice_as_fast() {
        let start = Instant::now();
        let mut pacer = Pacer::new(FPS, start);
        let step = pacer.interval / 2;
        let sent = (0..2 * FPS)
            .filter(|n| {
                pacer.frame();
                matches!(pacer.poll(start + step * *n, true), Action::Encode { .. })
            })
            .count();
        assert_eq!(sent, FPS as usize);
    }

    #[test]
    fn a_late_frame_does_not_bring_two_together() {
        let start = Instant::now();
        let mut pacer = Pacer::new(FPS, start);
        pacer.frame();
        pacer.poll(start, true);
        let late = start + pacer.interval * 5;
        pacer.frame();
        assert_eq!(pacer.poll(late, true), Action::Encode { key: false });
        pacer.frame();
        let Action::Wait(time) = pacer.poll(late, true) else {
            panic!("the next one has to wait");
        };
        assert!(time >= pacer.interval / 2);
    }

    #[test]
    fn a_still_picture_sharpens_and_rests() {
        let start = Instant::now();
        let mut pacer = Pacer::new(FPS, start);
        let sharp = start + pacer.interval * INTERVALS_TO_SHARPEN;
        pacer.frame();
        let sent = run(&mut pacer, start, sharp + Duration::from_secs(1));
        assert_eq!(
            sent.len() as u32,
            INTERVALS_TO_SHARPEN / INTERVALS_BETWEEN_REPEATS
        );
        assert!(*sent.last().unwrap() < sharp);

        let later = sharp + Duration::from_secs(1);
        assert_eq!(pacer.poll(later, true), Action::Idle);
        pacer.want_key();
        assert_eq!(
            pacer.poll(later, true),
            Action::Encode { key: true },
            "a late key frame shows the last picture again"
        );
    }
}
