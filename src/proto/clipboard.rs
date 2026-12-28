use serde::{Deserialize, Serialize};

pub const CLIP_INLINE: usize = 128 << 10;
pub const CLIP_MAX: usize = 32 << 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipData {
    pub text: Option<String>,
    pub html: Option<String>,
    #[serde(with = "serde_bytes")]
    pub png: Option<Vec<u8>>,
    pub files: Vec<String>,
}

impl ClipData {
    pub fn size(&self) -> usize {
        self.text.as_ref().map_or(0, String::len)
            + self.html.as_ref().map_or(0, String::len)
            + self.png.as_ref().map_or(0, Vec::len)
            + self.files.iter().map(String::len).sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    #[cfg(target_os = "linux")]
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        (&self.text, &self.png, &self.files).hash(&mut h);
        h.finish()
    }
}
