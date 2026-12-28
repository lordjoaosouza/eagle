use super::{BUFFER, Progress};
use crate::msg;
use crate::proto::{self, Item};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

const LONGEST_PATH: usize = 4096;
const DEEPEST_PATH: usize = 64;
const PARTIAL_SUFFIX: &str = ".partial";

pub fn receive(r: &mut impl Read, dir: &Path, progress: &Progress) -> io::Result<Vec<PathBuf>> {
    let mut roots = Roots::new(dir);
    loop {
        match proto::recv(r)? {
            Item::Total { bytes, .. } => progress.total.store(bytes, Relaxed),
            Item::Dir(rel) => fs::create_dir_all(roots.place(&rel)?)?,
            Item::File { rel, size } => {
                let target = roots.place(&rel)?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                receive_file(r, &target, size, progress)?;
            }
            Item::End => return Ok(roots.created()),
        }
    }
}

struct Root {
    sent_name: OsString,
    path: PathBuf,
}

struct Roots<'a> {
    dir: &'a Path,
    roots: Vec<Root>,
}

impl<'a> Roots<'a> {
    fn new(dir: &'a Path) -> Self {
        Roots { dir, roots: vec![] }
    }

    fn place(&mut self, rel: &str) -> io::Result<PathBuf> {
        let rel = safe_relative(rel)?;
        let mut parts = rel.components();
        let first = parts.next().ok_or_else(invalid_path)?.as_os_str();
        let rest = parts.as_path();
        if rest.as_os_str().is_empty() {
            return Ok(self.add(first));
        }
        let root = self.roots.iter().rfind(|r| r.sent_name == first);
        let root = match root {
            Some(r) => r.path.clone(),
            None => self.add(first),
        };
        Ok(root.join(rest))
    }

    fn add(&mut self, name: &OsStr) -> PathBuf {
        let path = free_name(self.dir, name);
        self.roots.push(Root {
            sent_name: name.into(),
            path: path.clone(),
        });
        path
    }

    fn created(self) -> Vec<PathBuf> {
        self.roots.into_iter().map(|r| r.path).collect()
    }
}

fn receive_file(
    r: &mut impl Read,
    target: &Path,
    size: u64,
    progress: &Progress,
) -> io::Result<()> {
    let mut partial = target.as_os_str().to_owned();
    partial.push(PARTIAL_SUFFIX);
    let partial = PathBuf::from(partial);
    let mut file = BufWriter::with_capacity(BUFFER, File::create_new(&partial)?);
    let written = progress
        .copy(r, &mut file, size, || io::ErrorKind::UnexpectedEof.into())
        .and_then(|()| file.flush())
        .and_then(|()| fs::rename(&partial, target));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written
}

fn invalid_path() -> io::Error {
    msg!(
        "O outro computador enviou um caminho inválido",
        "The other computer sent an invalid path"
    )
    .into()
}

pub fn safe_relative(rel: &str) -> io::Result<PathBuf> {
    if rel.is_empty() || rel.len() > LONGEST_PATH || rel.contains(['\0', '\\']) {
        return Err(invalid_path());
    }
    let path = PathBuf::from(rel);
    let only_names = path.components().all(|c| matches!(c, Component::Normal(_)));
    if only_names && path.components().count() <= DEEPEST_PATH {
        Ok(path)
    } else {
        Err(invalid_path())
    }
}

fn free_name(dir: &Path, name: &OsStr) -> PathBuf {
    let is_free = |p: &PathBuf| fs::symlink_metadata(p).is_err();
    let name_path = Path::new(name);
    let stem = name_path.file_stem().unwrap_or(name).to_string_lossy();
    let extension = name_path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    std::iter::once(dir.join(name))
        .chain((2u64..).map(|i| dir.join(format!("{stem} ({i}){extension}"))))
        .find(is_free)
        .unwrap_or_else(|| dir.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    fn wire(rel: &str, size: u64, content: &[u8]) -> Vec<u8> {
        let mut wire = Vec::new();
        let rel = rel.to_string();
        proto::send(&mut wire, &Item::File { rel, size }).unwrap();
        wire.extend_from_slice(content);
        wire
    }

    #[test]
    fn refuses_escaping_paths() {
        for bad in ["../x", "/etc/passwd", "a/../../x", "", "a\\b", "./x/../y"] {
            assert!(safe_relative(bad).is_err(), "{bad}");
        }
        assert!(safe_relative(&"a/".repeat(DEEPEST_PATH + 1)).is_err());
        let dir = temp_dir("escape");
        let stream = wire("../outside.txt", 1, &[1]);
        assert!(receive(&mut &stream[..], &dir, &Progress::default()).is_err());
        assert!(!dir.parent().unwrap().join("outside.txt").exists());
    }

    #[test]
    fn an_interrupted_transfer_leaves_nothing() {
        let dir = temp_dir("interrupted");
        let stream = wire("half.bin", 1000, &[1; 500]);
        assert!(receive(&mut &stream[..], &dir, &Progress::default()).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    }
}
