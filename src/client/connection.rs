use super::clipboard::with_clipboard;
use super::outbox::Outbox;
use super::requests::{connect, read_reply, request};
use super::state::{End, Phase, State, explain};
use crate::media::audio;
use crate::platform::{self, Player};
use crate::proto::{
    ClipData, Hello, HostMsg, Quality, SessionReq, VideoFrame, ViewerMsg, Welcome, recv,
};
use crate::transfer::BUFFER;
use crate::{log, t};
use std::io::{self, BufReader};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SILENCE_BEFORE_GIVING_UP: Duration = Duration::from_secs(6);
const PING_EVERY: Duration = Duration::from_secs(1);
const FIRST_RETRY: Duration = Duration::from_millis(500);
const LONGEST_RETRY: Duration = Duration::from_secs(5);
const STABLE_SESSION: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Picture,
    Other,
}

#[derive(Clone)]
struct Preferences {
    display: Option<String>,
    quality: Quality,
    audio: bool,
}

pub struct Connection {
    pub addr: SocketAddr,
    pub state: Mutex<State>,
    preferences: Mutex<Preferences>,
    on_change: Box<dyn Fn(Change) + Send + Sync>,
    out: Mutex<Option<Sender<ViewerMsg>>>,
    sock: Mutex<Option<TcpStream>>,
    is_closed: AtomicBool,
    clock: Instant,
    round_trip_us: AtomicU64,
}

impl Connection {
    pub fn start(
        addr: SocketAddr,
        quality: Quality,
        audio: bool,
        on_change: Box<dyn Fn(Change) + Send + Sync>,
    ) -> Arc<Connection> {
        let c = Arc::new(Connection {
            addr,
            state: Default::default(),
            preferences: Mutex::new(Preferences {
                display: None,
                quality,
                audio,
            }),
            on_change,
            out: Mutex::new(None),
            sock: Mutex::new(None),
            is_closed: AtomicBool::new(false),
            clock: Instant::now(),
            round_trip_us: AtomicU64::new(0),
        });
        c.spawn();
        c
    }

    pub fn retry(self: &Arc<Self>) {
        self.set_phase(Phase::Connecting);
        self.spawn();
    }

    pub fn send(&self, msg: ViewerMsg) {
        self.remember_choice(&msg);
        if let Some(out) = &*self.out.lock().unwrap() {
            let _ = out.send(msg);
        }
    }

    pub fn close(&self) {
        self.is_closed.store(true, Relaxed);
        if let Some(s) = self.sock.lock().unwrap().take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }

    pub(super) fn round_trip(&self) -> Duration {
        Duration::from_micros(self.round_trip_us.load(Relaxed))
    }

    pub(super) fn change(&self, what: Change, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap());
        (self.on_change)(what);
    }

    fn set_phase(&self, phase: Phase) {
        self.change(Change::Other, |s| s.phase = phase);
    }

    fn remember_choice(&self, msg: &ViewerMsg) {
        let mut preferences = self.preferences.lock().unwrap();
        match msg {
            ViewerMsg::SetDisplay(d) => preferences.display = Some(d.clone()),
            ViewerMsg::SetQuality(q) => preferences.quality = *q,
            ViewerMsg::SetAudio(on) => preferences.audio = *on,
            _ => {}
        }
    }

    fn spawn(self: &Arc<Self>) {
        let c = self.clone();
        let started = thread::Builder::new()
            .name("session".into())
            .spawn(move || c.keep_connected());
        if let Err(e) = started {
            self.set_phase(Phase::Ended(End::Refused, e.to_string()));
        }
    }

    fn keep_connected(self: &Arc<Self>) {
        let mut delay = FIRST_RETRY;
        while !self.is_closed.load(Relaxed) {
            let began = Instant::now();
            let outcome = self.run_session();
            *self.out.lock().unwrap() = None;
            let error = match outcome {
                Ok(goodbye) => return self.set_phase(Phase::Ended(End::ByThem, goodbye)),
                Err(_) if self.is_closed.load(Relaxed) => return,
                Err(e) => e,
            };
            let never_connected = self.state.lock().unwrap().welcome.is_none();
            if never_connected {
                let end = End::of_first_attempt(&error);
                return self.set_phase(Phase::Ended(end, explain(&error)));
            }
            self.set_phase(Phase::Lost(explain(&error)));
            if began.elapsed() > STABLE_SESSION {
                delay = FIRST_RETRY;
            }
            thread::sleep(delay);
            delay = (delay * 2).min(LONGEST_RETRY);
        }
    }

    fn run_session(self: &Arc<Self>) -> io::Result<String> {
        let Preferences {
            display,
            quality,
            audio,
        } = self.preferences.lock().unwrap().clone();
        let mut sock = connect(
            self.addr,
            &Hello::Session(SessionReq {
                codecs: platform::viewer_codecs(),
                display,
                quality,
                audio,
            }),
        )?;
        let welcome: Welcome = read_reply(&mut sock)?;
        sock.set_read_timeout(Some(SILENCE_BEFORE_GIVING_UP))?;
        *self.sock.lock().unwrap() = Some(sock.try_clone()?);
        if self.is_closed.load(Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }

        let session = welcome.session;
        let (out, waiting) = channel();
        *self.out.lock().unwrap() = Some(out.clone());
        self.change(Change::Other, |s| {
            s.phase = Phase::Connected;
            s.welcome = Some(welcome);
            s.notice.clear();
        });
        self.start_writer(sock.try_clone()?, Outbox::new(waiting), session)?;
        self.start_pinging(out);
        let frames = self.start_decoder()?;
        self.receive(sock, session, &frames)
    }

    fn start_writer(&self, sock: TcpStream, outbox: Outbox, session: u64) -> io::Result<()> {
        let addr = self.addr;
        thread::Builder::new()
            .name("session writer".into())
            .spawn(move || outbox.deliver(sock, addr, session))?;
        Ok(())
    }

    fn start_pinging(&self, out: Sender<ViewerMsg>) {
        let clock = self.clock;
        thread::spawn(move || {
            while out.send(ViewerMsg::Ping(microseconds(clock))).is_ok() {
                thread::sleep(PING_EVERY);
            }
        });
    }

    fn start_decoder(self: &Arc<Self>) -> io::Result<Sender<VideoFrame>> {
        let (frames, waiting) = channel();
        let c = self.clone();
        thread::Builder::new()
            .name("decoder".into())
            .spawn(move || c.decode_frames(waiting))?;
        Ok(frames)
    }

    fn receive(
        self: &Arc<Self>,
        sock: TcpStream,
        session: u64,
        frames: &Sender<VideoFrame>,
    ) -> io::Result<String> {
        let mut sound = Sound::NotStarted;
        let mut r = BufReader::with_capacity(BUFFER, sock);
        loop {
            match recv::<HostMsg>(&mut r)? {
                HostMsg::Video(frame) => {
                    let _ = frames.send(frame);
                }
                HostMsg::Audio(packet) => {
                    self.state.lock().unwrap().stats.audio_packets += 1;
                    sound.play(&packet);
                }
                HostMsg::Cursor(c) => self.change(Change::Other, |s| s.set_cursor(Some(c))),
                HostMsg::CursorHidden => self.change(Change::Other, |s| s.set_cursor(None)),
                HostMsg::Displays { list, current } => {
                    self.preferences.lock().unwrap().display = Some(current.clone());
                    self.change(Change::Other, |s| {
                        s.displays = list;
                        s.current = current;
                    });
                }
                HostMsg::Clip(c) => self.accept_clip(c),
                HostMsg::ClipReady => {
                    let c = self.clone();
                    thread::spawn(move || {
                        if let Ok(clip) = request(c.addr, &Hello::ClipPull { session }) {
                            c.accept_clip(clip);
                        }
                    });
                }
                HostMsg::Notice(text) => {
                    self.change(Change::Other, |s| s.notice = text.to_string());
                }
                HostMsg::Pong(sent) => {
                    let round_trip = microseconds(self.clock).saturating_sub(sent);
                    self.round_trip_us.store(round_trip, Relaxed);
                }
                HostMsg::Bye(why) => return Ok(why.to_string()),
            }
        }
    }

    fn accept_clip(&self, c: ClipData) {
        if !c.files.is_empty() {
            return self.change(Change::Other, |s| s.remote_files = c.files);
        }
        if let Some(Err(e)) = with_clipboard(|board| board.set(&c)) {
            log::report(t!("área de transferência", "clipboard"), e);
        }
    }
}

fn microseconds(since: Instant) -> u64 {
    since.elapsed().as_micros() as u64
}

enum Sound {
    NotStarted,
    Playing(audio::Decoder, Player),
    Unavailable,
}

impl Sound {
    fn play(&mut self, packet: &[u8]) {
        if let Sound::NotStarted = self {
            *self = match audio::Decoder::new().zip(Player::new()) {
                Some((decoder, player)) => Sound::Playing(decoder, player),
                None => Sound::Unavailable,
            };
        }
        if let Sound::Playing(decoder, player) = self {
            player.push(&decoder.decode(packet));
        }
    }
}
