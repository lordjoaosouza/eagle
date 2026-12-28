use crate::host::serve_disk as serve;
use crate::proto;
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::thread;

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eagle-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn serve_disk(root: &Path) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let root = root.to_path_buf();
    thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            let root = root.clone();
            thread::spawn(move || {
                proto::accept(&mut s).unwrap();
                let _ = serve(s, &root, || true);
            });
        }
    });
    addr
}
