use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Dest {
    Downloads,
    Clipboard,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Item {
    Total { files: u64, bytes: u64 },
    Dir(String),
    File { rel: String, size: u64 },
    End,
}
