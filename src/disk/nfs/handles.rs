use std::collections::HashMap;
use std::sync::Mutex;

const HANDLE_BYTES: usize = 16;

pub struct Handle {
    pub disk: u64,
    pub file: u64,
}

impl Handle {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let (disk, file) = bytes.split_first_chunk::<8>()?;
        Some(Handle {
            disk: u64::from_be_bytes(*disk),
            file: u64::from_be_bytes(file.try_into().ok()?),
        })
    }

    pub fn bytes(&self) -> [u8; HANDLE_BYTES] {
        let both = u128::from(self.disk) << 64 | u128::from(self.file);
        both.to_be_bytes()
    }
}

pub struct Paths(Mutex<Known>);

struct Known {
    by_id: Vec<String>,
    ids: HashMap<String, u64>,
}

impl Default for Paths {
    fn default() -> Self {
        Paths(Mutex::new(Known {
            by_id: vec!["/".into()],
            ids: [("/".to_string(), 0)].into(),
        }))
    }
}

impl Paths {
    pub fn id(&self, path: &str) -> u64 {
        let mut known = self.0.lock().unwrap();
        if let Some(id) = known.ids.get(path) {
            return *id;
        }
        let id = known.by_id.len() as u64;
        known.by_id.push(path.into());
        known.ids.insert(path.into(), id);
        id
    }

    pub fn path(&self, id: u64) -> Option<String> {
        let known = self.0.lock().unwrap();
        known.by_id.get(usize::try_from(id).ok()?).cloned()
    }

    pub fn renamed(&self, from: &str, to: &str) {
        let mut known = self.0.lock().unwrap();
        let Known { by_id, ids } = &mut *known;
        let below = format!("{from}/");
        for (id, path) in by_id.iter_mut().enumerate() {
            let new = if path == from {
                to.to_string()
            } else if let Some(rest) = path.strip_prefix(&below) {
                format!("{to}/{rest}")
            } else {
                continue;
            };
            ids.remove(path.as_str());
            ids.insert(new.clone(), id as u64);
            *path = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_follow_renames() {
        let paths = Paths::default();
        let (file, other) = (paths.id("/a/b.txt"), paths.id("/ab"));
        paths.renamed("/a", "/new");
        assert_eq!(paths.path(file).as_deref(), Some("/new/b.txt"));
        assert_eq!(paths.id("/new/b.txt"), file);
        assert_eq!(paths.id("/ab"), other);
        assert_ne!(paths.id("/a/b.txt"), file);
    }

    #[test]
    fn only_whole_handles() {
        let h = Handle::parse(&Handle { disk: 7, file: 3 }.bytes()).unwrap();
        assert_eq!((h.disk, h.file), (7, 3));
        assert!(Handle::parse(&[0; 15]).is_none() && Handle::parse(&[0; 17]).is_none());
        assert_eq!(Paths::default().path(u64::MAX), None);
    }
}
