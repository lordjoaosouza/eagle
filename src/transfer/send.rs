use super::Progress;
use crate::msg;
use crate::proto::{self, Item};
use std::fs::{self, DirEntry, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

struct Entry {
    path: PathBuf,
    rel: String,
    size: Option<u64>,
}

pub fn send(w: &mut impl Write, paths: &[PathBuf], progress: &Progress) -> io::Result<()> {
    let mut entries = Vec::new();
    for path in paths {
        let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
            io::Error::from(msg!("Nome de arquivo inválido", "Invalid file name"))
        })?;
        collect(&path.canonicalize()?, name.to_string(), &mut entries)?;
    }
    let sizes = entries.iter().filter_map(|e| e.size);
    let (files, bytes) = (sizes.clone().count() as u64, sizes.sum());
    progress.total.store(bytes, Relaxed);
    proto::send(w, &Item::Total { files, bytes })?;
    for Entry { path, rel, size } in entries {
        let Some(size) = size else {
            proto::send(w, &Item::Dir(rel))?;
            continue;
        };
        let mut file = File::open(&path)?;
        proto::send(w, &Item::File { rel, size })?;
        progress.copy(&mut file, w, size, || {
            msg!(
                "{} mudou durante o envio",
                "{} changed while being sent",
                path.display()
            )
            .into()
        })?;
    }
    proto::send(w, &Item::End)?;
    w.flush()
}

fn collect(path: &Path, rel: String, entries: &mut Vec<Entry>) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() && !meta.is_dir() {
        return Ok(());
    }
    entries.push(Entry {
        path: path.into(),
        rel: rel.clone(),
        size: meta.is_file().then_some(meta.len()),
    });
    if meta.is_dir() {
        let mut children: Vec<_> = fs::read_dir(path)?.flatten().collect();
        children.sort_by_key(DirEntry::file_name);
        for child in children {
            if let Ok(name) = child.file_name().into_string() {
                collect(&child.path(), format!("{rel}/{name}"), entries)?;
            }
        }
    }
    Ok(())
}
