use crate::i18n::Msg;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DiskOp {
    Stat(String),
    List(String),
    Read {
        path: String,
        from: u64,
        len: u64,
    },
    Write(String),
    MakeDir(String),
    Move {
        from: String,
        to: String,
    },
    Copy {
        from: String,
        to: String,
    },
    Remove(String),
    RemoveOne(String),
    Create {
        path: String,
        new: bool,
    },
    Put {
        path: String,
        at: u64,
        data: Part,
    },
    Set {
        path: String,
        size: Option<u64>,
        modified: Option<i64>,
        exec: Option<bool>,
    },
    Space,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    pub modified: i64,
    pub exec: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DiskReply {
    Done,
    Meta(Meta),
    List(Vec<Meta>),
    Size(u64),
    Space { free: u64, total: u64 },
    Missing,
    Exists,
    NotEmpty,
    Denied,
    Full,
    Failed(Msg),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part(#[serde(with = "serde_bytes")] pub Vec<u8>);
