use crate::proto::{self, Dest, Hello, HostInfo, Reply, recv};
use crate::tailnet::dial;
use crate::transfer::{self, BUFFER, Progress};
use serde::de::DeserializeOwned;
use std::io::{self, BufReader, BufWriter};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const WRITE_TIMEOUT: Duration = Duration::from_secs(15);
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(30);

pub fn connect(addr: SocketAddr, hello: &Hello) -> io::Result<TcpStream> {
    let mut s = dial(addr, CONNECT_TIMEOUT)?;
    s.set_read_timeout(Some(CONNECT_TIMEOUT))?;
    s.set_write_timeout(Some(WRITE_TIMEOUT))?;
    proto::open(&mut s, hello)?;
    Ok(s)
}

pub fn request<T: DeserializeOwned>(addr: SocketAddr, hello: &Hello) -> io::Result<T> {
    read_reply(&mut connect(addr, hello)?)
}

pub fn read_reply<T: DeserializeOwned>(s: &mut TcpStream) -> io::Result<T> {
    recv::<Reply<T>>(s)?.into_result()
}

pub fn info(addr: SocketAddr, timeout: Duration) -> io::Result<(HostInfo, Duration)> {
    let asked = Instant::now();
    let mut s = dial(addr, timeout)?;
    let round_trip = asked.elapsed();
    s.set_read_timeout(Some(timeout))?;
    s.set_write_timeout(Some(timeout))?;
    proto::open(&mut s, &Hello::Info)?;
    Ok((read_reply(&mut s)?, round_trip))
}

pub fn download(
    addr: SocketAddr,
    paths: Vec<String>,
    to: &Path,
    progress: &Progress,
) -> io::Result<Vec<PathBuf>> {
    let s = connect(addr, &Hello::Download { paths })?;
    s.set_read_timeout(Some(TRANSFER_TIMEOUT))?;
    std::fs::create_dir_all(to)?;
    transfer::receive(&mut BufReader::with_capacity(BUFFER, s), to, progress)
}

pub fn upload(
    addr: SocketAddr,
    paths: &[PathBuf],
    dest: Dest,
    progress: &Progress,
) -> io::Result<Vec<String>> {
    let mut s = connect(addr, &Hello::Upload { dest })?;
    read_reply::<()>(&mut s)?;
    let sent = transfer::send(&mut BufWriter::with_capacity(BUFFER, &s), paths, progress);
    s.set_read_timeout(Some(TRANSFER_TIMEOUT))?;
    match sent {
        Ok(()) => read_reply(&mut s),
        Err(e) if other_side_closed(&e) => {
            Err(read_reply::<Vec<String>>(&mut s).err().unwrap_or(e))
        }
        Err(e) => Err(e),
    }
}

fn other_side_closed(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
    )
}
