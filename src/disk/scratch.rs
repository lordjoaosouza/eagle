use super::paths;
use crate::proto::Meta;
use std::collections::HashMap;
use std::sync::Mutex;

pub const LARGEST_FILE: usize = 8 << 20;
const MOST_FILES: usize = 4000;
const MODIFIED: i64 = 1;

#[derive(Default)]
pub struct Scratch(Mutex<HashMap<String, Vec<u8>>>);

impl Scratch {
    #[cfg(any(target_os = "linux", test))]
    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(path).cloned()
    }

    pub fn meta(&self, path: &str) -> Option<Meta> {
        let files = self.0.lock().unwrap();
        Some(Meta {
            name: paths::name(path).into(),
            dir: false,
            size: files.get(path)?.len() as u64,
            modified: MODIFIED,
            exec: false,
        })
    }

    pub fn put(&self, path: &str, bytes: Vec<u8>) {
        let mut files = self.0.lock().unwrap();
        if files.len() > MOST_FILES {
            files.clear();
        }
        files.insert(path.into(), bytes);
    }

    pub fn remove(&self, path: &str) -> bool {
        self.0.lock().unwrap().remove(path).is_some()
    }

    pub fn rename(&self, from: &str, to: &str) -> bool {
        let mut files = self.0.lock().unwrap();
        let Some(bytes) = files.remove(from) else {
            return false;
        };
        files.insert(to.into(), bytes);
        true
    }
}

#[cfg(target_os = "macos")]
impl Scratch {
    pub fn read(&self, path: &str, from: u64, len: usize) -> Option<Vec<u8>> {
        let files = self.0.lock().unwrap();
        let bytes = files.get(path)?;
        let from = usize::try_from(from).map_or(bytes.len(), |f| f.min(bytes.len()));
        let rest = &bytes[from..];
        Some(rest[..len.min(rest.len())].to_vec())
    }

    pub fn resize(&self, path: &str, size: u64) {
        if let Some(bytes) = self.0.lock().unwrap().get_mut(path) {
            bytes.resize(size.min(LARGEST_FILE as u64) as usize, 0);
        }
    }

    pub fn write_at(&self, path: &str, at: u64, data: &[u8]) -> bool {
        let start = usize::try_from(at).ok();
        let range = start.and_then(|s| Some(s..s.checked_add(data.len())?));
        let Some(range) = range.filter(|r| r.end <= LARGEST_FILE) else {
            return false;
        };
        let mut files = self.0.lock().unwrap();
        let bytes = files.entry(path.into()).or_default();
        bytes.resize(bytes.len().max(range.end), 0);
        bytes[range].copy_from_slice(data);
        true
    }

    pub fn forget_companions(&self, path: &str) {
        let beside = paths::split(path).map(|(dir, name)| paths::join(dir, &format!("._{name}")));
        let below = format!("{path}/");
        let mut files = self.0.lock().unwrap();
        files.retain(|p, _| Some(p) != beside.as_ref() && !p.starts_with(&below));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn writes_anywhere_within_the_limit() {
        let s = Scratch::default();
        assert!(s.write_at("/._a", 2, b"xy"));
        assert_eq!(s.get("/._a").unwrap(), [0, 0, b'x', b'y']);
        assert!(!s.write_at("/._a", LARGEST_FILE as u64, b"x"));
        assert!(!s.write_at("/._a", u64::MAX, b"x"), "must not overflow");
        assert_eq!(s.read("/._a", 3, 10).unwrap(), b"y");
        assert_eq!(s.read("/._a", u64::MAX, 10).unwrap(), b"");
    }

    #[test]
    fn a_removed_folder_takes_its_companions() {
        let s = Scratch::default();
        for path in ["/a/._b", "/a/b/._c", "/a/._bc"] {
            s.put(path, vec![]);
        }
        s.forget_companions("/a/b");
        assert!(s.get("/a/._b").is_none() && s.get("/a/b/._c").is_none());
        assert!(s.get("/a/._bc").is_some());
    }
}
