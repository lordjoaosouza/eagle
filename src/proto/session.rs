use super::{ClipData, Dest, Os};
use crate::i18n::Msg;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "([u8; 6], [u8; 4])", into = "([u8; 6], [u8; 4])")]
pub struct NetworkCard {
    pub mac: [u8; 6],
    pub broadcast: [u8; 4],
}

impl From<([u8; 6], [u8; 4])> for NetworkCard {
    fn from((mac, broadcast): ([u8; 6], [u8; 4])) -> Self {
        NetworkCard { mac, broadcast }
    }
}

impl From<NetworkCard> for ([u8; 6], [u8; 4]) {
    fn from(card: NetworkCard) -> Self {
        (card.mac, card.broadcast)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct HostInfo {
    pub name: String,
    pub os: Os,
    pub version: String,
    pub displays: u8,
    pub viewers: Vec<String>,
    pub wake: Vec<NetworkCard>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Codec {
    H264,
    Hevc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Quality {
    #[default]
    Auto,
    Max,
    Saver,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Display {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub primary: bool,
    pub virt: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionReq {
    pub codecs: Vec<Codec>,
    pub display: Option<String>,
    pub quality: Quality,
    pub audio: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Hello {
    Info,
    Session(SessionReq),
    ClipPush { session: u64, clip: ClipData },
    ClipPull { session: u64 },
    Disk,
    Download { paths: Vec<String> },
    Upload { dest: Dest },
    Computers,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Computer {
    pub id: String,
    pub name: String,
    pub os: Os,
    pub address: String,
    pub online: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Reply<T> {
    Ok(T),
    Err(Msg),
}

impl<T> Reply<T> {
    pub fn into_result(self) -> std::io::Result<T> {
        match self {
            Reply::Ok(v) => Ok(v),
            Reply::Err(e) => Err(e.into()),
        }
    }
}

impl<T, E: Into<Msg>> From<Result<T, E>> for Reply<T> {
    fn from(r: Result<T, E>) -> Self {
        match r {
            Ok(v) => Reply::Ok(v),
            Err(e) => Reply::Err(e.into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Welcome {
    pub session: u64,
    pub info: HostInfo,
    pub displays: Vec<Display>,
    pub can_control: bool,
    pub can_virtual: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CursorShape {
    pub w: u16,
    pub h: u16,
    pub hot_x: u16,
    pub hot_y: u16,
    pub scale: f32,
    #[serde(with = "serde_bytes")]
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoFrame {
    pub seq: u32,
    pub codec: Codec,
    pub key: bool,
    pub w: u16,
    pub h: u16,
    #[serde(with = "serde_bytes")]
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum HostMsg {
    Video(VideoFrame),
    Audio(#[serde(with = "serde_bytes")] Vec<u8>),
    Cursor(CursorShape),
    CursorHidden,
    Displays { list: Vec<Display>, current: String },
    Clip(ClipData),
    ClipReady,
    Notice(Msg),
    Pong(u64),
    Bye(Msg),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ViewerMsg {
    Ack(u32),
    Move { x: u16, y: u16 },
    Button { button: u8, down: bool },
    Scroll { dx: f32, dy: f32 },
    Key { code: u16, down: bool },
    Zoom(f32),
    ReleaseAll,
    SetDisplay(String),
    SetQuality(Quality),
    SetAudio(bool),
    Keyframe,
    Clip(ClipData),
    PasteFiles(Vec<String>),
    AddVirtual { w: u32, h: u32, scale: f32 },
    RemoveVirtual,
    Ping(u64),
}
