use crate::media::picture::Picture;
use crate::proto::{Codec, CursorShape, Display, Welcome};
use crate::t;
use std::io;

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Connecting,
    Connected,
    Lost(String),
    Ended(End, String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    ByThem,
    Offline,
    Refused,
}

impl End {
    pub fn of_first_attempt(e: &io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::TimedOut
            | io::ErrorKind::WouldBlock
            | io::ErrorKind::HostUnreachable
            | io::ErrorKind::NetworkUnreachable
            | io::ErrorKind::NetworkDown => End::Offline,
            _ => End::Refused,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub fps: u32,
    pub mbps: f32,
    pub rtt_ms: u32,
    pub decode_ms: f32,
    pub w: u32,
    pub h: u32,
    pub codec: Option<Codec>,
    pub audio_packets: u32,
}

pub struct State {
    pub phase: Phase,
    pub welcome: Option<Welcome>,
    pub displays: Vec<Display>,
    pub current: String,
    pub notice: String,
    pub cursor: Option<CursorShape>,
    pub cursor_version: u64,
    pub picture: Option<Picture>,
    pub stats: Stats,
    pub remote_files: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            phase: Phase::Connecting,
            welcome: None,
            displays: vec![],
            current: String::new(),
            notice: String::new(),
            cursor: None,
            cursor_version: 0,
            picture: None,
            stats: Stats::default(),
            remote_files: vec![],
        }
    }
}

impl State {
    pub fn set_cursor(&mut self, shape: Option<CursorShape>) {
        self.cursor = shape;
        self.cursor_version += 1;
    }
}

pub fn explain(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::ConnectionRefused => t!(
            "O Eagle não está aberto nesse computador",
            "Eagle is not open on that computer"
        )
        .into(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
            t!("O computador não respondeu", "The computer did not answer").into()
        }
        io::ErrorKind::UnexpectedEof
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::BrokenPipe => t!(
            "A conexão foi fechada. Confira nesse computador se o acesso está liberado.",
            "The connection was closed. Check on that computer whether access is allowed."
        )
        .into(),
        _ => e.to_string(),
    }
}
