use crate::i18n::Msg;
use crate::proto::{DiskOp, DiskReply, Meta, Part, recv, send};
use crate::transfer::{BUFFER, safe_relative};
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, UNIX_EPOCH};

const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
const OWNER_MAY_RUN: u32 = 0o100;
const ANYONE_MAY_RUN: u32 = 0o111;
const ANYONE_MAY_READ: u32 = 0o444;

pub fn serve(sock: TcpStream, root: &Path, mut is_allowed: impl FnMut() -> bool) -> io::Result<()> {
    sock.set_read_timeout(Some(IDLE_TIMEOUT))?;
    let mut r = BufReader::with_capacity(BUFFER, sock.try_clone()?);
    let mut w = BufWriter::with_capacity(BUFFER, sock);
    while let Ok(op) = recv(&mut r) {
        if !is_allowed() {
            break;
        }
        match op {
            DiskOp::Read { path, from, len } => read_file(&mut w, root, &path, from, len)?,
            DiskOp::Write(path) => write_file(&mut r, &mut w, root, &path)?,
            op => send(&mut w, &run(root, &op).unwrap_or_else(failure))?,
        }
        w.flush()?;
    }
    Ok(())
}

fn resolve(root: &Path, path: &str) -> io::Result<PathBuf> {
    match path.trim_matches('/') {
        "" => Ok(root.into()),
        relative => Ok(root.join(safe_relative(relative)?)),
    }
}

fn resolve_below(root: &Path, path: &str) -> io::Result<PathBuf> {
    let p = resolve(root, path)?;
    if p == root {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(p)
}

fn failure(e: io::Error) -> DiskReply {
    match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => DiskReply::Missing,
        io::ErrorKind::AlreadyExists => DiskReply::Exists,
        io::ErrorKind::DirectoryNotEmpty => DiskReply::NotEmpty,
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => DiskReply::Denied,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => DiskReply::Full,
        _ => DiskReply::Failed(Msg::from(e)),
    }
}

fn run(root: &Path, op: &DiskOp) -> io::Result<DiskReply> {
    let below = |path: &str| resolve_below(root, path);
    match op {
        DiskOp::Stat(path) => Ok(DiskReply::Meta(meta(&resolve(root, path)?)?)),
        DiskOp::List(path) => list(&resolve(root, path)?),
        DiskOp::MakeDir(path) => done(fs::create_dir(below(path)?)),
        DiskOp::Move { from, to } => {
            let (from, to) = (below(from)?, below(to)?);
            done(move_across_disks(&from, &to))
        }
        DiskOp::Copy { from, to } => {
            let (from, to) = (below(from)?, below(to)?);
            if to.starts_with(&from) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            done(copy_tree(&from, &to))
        }
        DiskOp::Remove(path) => done(remove_tree(&below(path)?)),
        DiskOp::RemoveOne(path) => done(remove_one(&below(path)?)),
        DiskOp::Create { path, new } => {
            let p = below(path)?;
            OpenOptions::new()
                .write(true)
                .create(true)
                .create_new(*new)
                .truncate(true)
                .open(&p)?;
            Ok(DiskReply::Meta(meta(&p)?))
        }
        DiskOp::Put { path, at, data } => {
            let p = below(path)?;
            let file = OpenOptions::new().write(true).open(&p)?;
            file.write_all_at(&data.0, *at)?;
            Ok(DiskReply::Meta(meta(&p)?))
        }
        DiskOp::Set {
            path,
            size,
            modified,
            exec,
        } => {
            let p = below(path)?;
            set_attributes(&p, *size, *modified, *exec)?;
            Ok(DiskReply::Meta(meta(&p)?))
        }
        DiskOp::Space => space(root),
        DiskOp::Read { .. } | DiskOp::Write(_) => Ok(DiskReply::Denied),
    }
}

fn done(r: io::Result<()>) -> io::Result<DiskReply> {
    r.map(|()| DiskReply::Done)
}

fn meta(p: &Path) -> io::Result<Meta> {
    let m = fs::metadata(p)?;
    let modified = m.modified().ok();
    let since_epoch = modified.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    Ok(Meta {
        name: name.to_string(),
        dir: m.is_dir(),
        size: if m.is_dir() { 0 } else { m.len() },
        modified: since_epoch.map_or(0, |d| d.as_secs() as i64),
        exec: m.permissions().mode() & OWNER_MAY_RUN != 0,
    })
}

fn list(p: &Path) -> io::Result<DiskReply> {
    let mut entries: Vec<Meta> = fs::read_dir(p)?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some())
        .filter_map(|e| meta(&e.path()).ok())
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(DiskReply::List(entries))
}

fn move_across_disks(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_tree(from, to)?;
            remove_tree(from)
        }
        r => r,
    }
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(from)?;
    if m.is_symlink() {
        return symlink(fs::read_link(from)?, to);
    }
    if !m.is_dir() {
        return fs::copy(from, to).map(|_| ());
    }
    fs::create_dir(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        copy_tree(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

fn remove_tree(p: &Path) -> io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

fn remove_one(p: &Path) -> io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() {
        fs::remove_dir(p)
    } else {
        fs::remove_file(p)
    }
}

fn set_attributes(
    p: &Path,
    size: Option<u64>,
    modified: Option<i64>,
    exec: Option<bool>,
) -> io::Result<()> {
    let old = fs::metadata(p)?;
    if let Some(exec) = exec.filter(|_| !old.is_dir()) {
        let mode = old.permissions().mode();
        let mode = if exec {
            mode | (mode & ANYONE_MAY_READ) >> 2
        } else {
            mode & !ANYONE_MAY_RUN
        };
        fs::set_permissions(p, Permissions::from_mode(mode))?;
    }
    if let Some(size) = size {
        OpenOptions::new().write(true).open(p)?.set_len(size)?;
    }
    if let Some(seconds) = modified.and_then(|t| u64::try_from(t).ok()) {
        let time = UNIX_EPOCH.checked_add(Duration::from_secs(seconds));
        File::open(p)?.set_modified(time.ok_or(io::ErrorKind::InvalidInput)?)?;
    }
    Ok(())
}

fn space(p: &Path) -> io::Result<DiskReply> {
    let path = std::ffi::CString::new(p.as_os_str().as_bytes())?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let unit = s.f_frsize as u64;
    Ok(DiskReply::Space {
        free: s.f_bavail as u64 * unit,
        total: s.f_blocks as u64 * unit,
    })
}

fn read_file(w: &mut impl Write, root: &Path, path: &str, from: u64, len: u64) -> io::Result<()> {
    let opened = resolve(root, path).and_then(|p| {
        let mut file = File::open(p)?;
        let size = file.metadata()?.len();
        file.seek(SeekFrom::Start(from))?;
        Ok((file, size.saturating_sub(from).min(len)))
    });
    let (file, len) = match opened {
        Ok(o) => o,
        Err(e) => return send(w, &failure(e)),
    };
    send(w, &DiskReply::Size(len))?;
    if io::copy(&mut file.take(len), w)? != len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

struct Partial {
    path: PathBuf,
    file: File,
}

impl Partial {
    fn beside(target: &Path) -> io::Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let mut path = target.to_path_buf().into_os_string();
        path.push(format!(
            ".{}-{}.eagle",
            std::process::id(),
            COUNT.fetch_add(1, Relaxed)
        ));
        let path = PathBuf::from(path);
        let file = File::create_new(&path)?;
        if let Ok(old) = fs::metadata(target) {
            let _ = fs::set_permissions(&path, old.permissions());
        }
        Ok(Partial { path, file })
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn write_file(r: &mut impl Read, w: &mut impl Write, root: &Path, path: &str) -> io::Result<()> {
    let opened = resolve_below(root, path).and_then(|target| {
        if target.is_dir() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok((Partial::beside(&target)?, target))
    });
    let (mut partial, target) = match opened {
        Ok(o) => o,
        Err(e) => return send(w, &failure(e)),
    };
    send(w, &DiskReply::Done)?;
    w.flush()?;
    let mut written = Ok(());
    loop {
        let Part(bytes) = recv(r)?;
        if bytes.is_empty() {
            break;
        }
        if written.is_ok() {
            written = partial.file.write_all(&bytes);
        }
    }
    let saved = written.and_then(|()| fs::rename(&partial.path, &target));
    send(w, &done(saved).unwrap_or_else(failure))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;
    use std::net::TcpListener;

    #[test]
    fn stops_when_access_is_removed() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut here = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let there = listener.accept().unwrap().0;
        let mut answers = [true, false].into_iter();
        let serving = std::thread::spawn(move || {
            serve(there, &temp_dir("access"), || answers.next().unwrap())
        });
        send(&mut here, &DiskOp::Stat("/".into())).unwrap();
        let reply = recv::<DiskReply>(&mut here);
        assert!(matches!(reply, Ok(DiskReply::Meta(_))));
        send(&mut here, &DiskOp::Stat("/".into())).unwrap();
        assert!(recv::<DiskReply>(&mut here).is_err());
        serving.join().unwrap().unwrap();
    }

    #[test]
    fn stays_inside_the_shared_folder() {
        let root = Path::new("/home/me");
        assert_eq!(resolve(root, "/").unwrap(), root);
        assert_eq!(resolve(root, "/a/b").unwrap(), root.join("a/b"));
        for bad in ["/../etc", "/a/../../b", "/a\\b"] {
            assert!(resolve(root, bad).is_err(), "{bad}");
        }
        assert!(resolve_below(root, "/").is_err() && resolve_below(root, "").is_err());
        let copy_into_itself = DiskOp::Copy {
            from: "/a".into(),
            to: "/a/b".into(),
        };
        for op in [DiskOp::Remove("/".into()), copy_into_itself] {
            assert!(matches!(
                run(root, &op).map_err(failure),
                Err(DiskReply::Denied)
            ));
        }
    }

    #[test]
    fn two_writers_of_one_file_do_not_mix() {
        let target = temp_dir("two-writers").join("a.txt");
        fs::write(&target, "old").unwrap();
        fs::set_permissions(&target, Permissions::from_mode(0o640)).unwrap();
        let mut first = Partial::beside(&target).unwrap();
        let second = Partial::beside(&target).unwrap();
        assert_ne!(first.path, second.path);
        first.file.write_all(b"new").unwrap();
        fs::rename(&first.path, &target).unwrap();
        let abandoned = second.path.clone();
        drop((first, second));
        assert!(!abandoned.exists());
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(meta(&target).unwrap().size, 3);
        let mode = fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    #[test]
    fn copies_links_as_links_and_removes_only_the_link() {
        let dir = temp_dir("links");
        fs::create_dir(dir.join("from")).unwrap();
        fs::write(dir.join("kept"), "x").unwrap();
        symlink(dir.join("kept"), dir.join("from/link")).unwrap();
        copy_tree(&dir.join("from"), &dir.join("to")).unwrap();
        assert!(dir.join("to/link").is_symlink());
        remove_tree(&dir.join("to/link")).unwrap();
        remove_tree(&dir.join("from")).unwrap();
        assert!(dir.join("kept").exists());
    }

    #[test]
    fn attributes() {
        let file = temp_dir("attributes").join("a.sh");
        fs::write(&file, "12345").unwrap();
        fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
        set_attributes(&file, Some(2), Some(1_000_000), Some(true)).unwrap();
        let m = meta(&file).unwrap();
        assert_eq!((m.size, m.modified, m.exec), (2, 1_000_000, true));
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        let _must_not_panic = set_attributes(&file, None, Some(i64::MAX), None);
    }
}
