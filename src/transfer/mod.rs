mod folders;
mod receive;
mod send;

pub use folders::{destination, downloads, forget_old_copies, is_staged};
pub use receive::{receive, safe_relative};
pub use send::send;

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

pub const BUFFER: usize = 256 << 10;

#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub files: AtomicU64,
    pub cancel: AtomicBool,
}

impl Progress {
    fn copy(
        &self,
        from: &mut impl Read,
        to: &mut impl Write,
        size: u64,
        ended_early: impl FnOnce() -> io::Error,
    ) -> io::Result<()> {
        let mut buf = vec![0u8; size.min(BUFFER as u64) as usize];
        let mut left = size;
        while left > 0 {
            if self.cancel.load(Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let want = left.min(BUFFER as u64) as usize;
            let n = from.read(&mut buf[..want])?;
            if n == 0 {
                return Err(ended_early());
            }
            to.write_all(&buf[..n])?;
            left -= n as u64;
            self.done.fetch_add(n as u64, Relaxed);
        }
        self.files.fetch_add(1, Relaxed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;
    use std::fs;

    #[test]
    fn a_tree_travels_whole_and_never_overwrites() {
        let (a, b) = (temp_dir("tree-from"), temp_dir("tree-to"));
        fs::create_dir_all(a.join("folder/sub/empty")).unwrap();
        fs::write(a.join("folder/sub/x.bin"), vec![7u8; 600_000]).unwrap();
        fs::write(a.join("ação.txt"), "oi").unwrap();
        std::os::unix::fs::symlink("/etc", a.join("folder/link")).unwrap();

        let mut wire = Vec::new();
        let progress = Progress::default();
        send(
            &mut wire,
            &[a.join("folder"), a.join("ação.txt")],
            &progress,
        )
        .unwrap();
        assert_eq!(progress.done.load(Relaxed), 600_002);

        for suffix in ["", " (2)", " (3)"] {
            let got = receive(&mut &wire[..], &b, &Progress::default()).unwrap();
            assert_eq!(got.len(), 2);
            assert_eq!(got[0], b.join(format!("folder{suffix}")));
            assert_eq!(fs::read(got[0].join("sub/x.bin")).unwrap().len(), 600_000);
            assert!(got[0].join("sub/empty").is_dir());
            assert!(!got[0].join("link").exists());
            let text = fs::read_to_string(b.join(format!("ação{suffix}.txt")));
            assert_eq!(text.unwrap(), "oi");
        }
    }

    #[test]
    fn canceling_stops_the_transfer() {
        let a = temp_dir("cancel");
        fs::write(a.join("x"), "x").unwrap();
        let progress = Progress::default();
        progress.cancel.store(true, Relaxed);
        let sent = send(&mut Vec::new(), &[a.join("x")], &progress);
        assert_eq!(sent.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}
