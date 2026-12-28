use super::paths;
use super::scratch::Scratch;
use crate::client::connect;
use crate::proto::{DiskOp, DiskReply, Hello, Meta, recv, send};
use crate::transfer::BUFFER;
use std::collections::HashMap;
use std::io::{self, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LISTING_LASTS: Duration = Duration::from_millis(2500);
const SPACE_LASTS: Duration = Duration::from_secs(30);
const IDLE_CONNECTION_LASTS: Duration = Duration::from_secs(60);
const MOST_IDLE_CONNECTIONS: usize = 6;
const OPERATION_TIMEOUT: Duration = Duration::from_secs(60);

type Wire = BufReader<TcpStream>;

#[derive(Debug)]
pub enum Failure {
    Unreachable(io::Error),
    Refused(DiskReply),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Failure::Unreachable(e)
    }
}

fn accepted(r: DiskReply) -> Result<DiskReply, Failure> {
    match r {
        DiskReply::Done
        | DiskReply::Meta(_)
        | DiskReply::List(_)
        | DiskReply::Size(_)
        | DiskReply::Space { .. } => Ok(r),
        DiskReply::Missing
        | DiskReply::Exists
        | DiskReply::NotEmpty
        | DiskReply::Denied
        | DiskReply::Full
        | DiskReply::Failed(_) => Err(Failure::Refused(r)),
    }
}

fn unexpected() -> Failure {
    io::Error::from(io::ErrorKind::InvalidData).into()
}

#[derive(Clone, Copy)]
pub struct Space {
    pub free: u64,
    pub total: u64,
}

pub struct Remote {
    pub addr: SocketAddr,
    pub scratch: Scratch,
    idle: Mutex<Vec<(Wire, Instant)>>,
    listings: Mutex<HashMap<String, (Instant, Vec<Meta>)>>,
    space: Mutex<Option<(Instant, Space)>>,
}

impl Remote {
    pub fn new(addr: SocketAddr) -> Remote {
        Remote {
            addr,
            scratch: Default::default(),
            idle: Default::default(),
            listings: Default::default(),
            space: Default::default(),
        }
    }

    pub fn list(&self, path: &str) -> Result<Vec<Meta>, Failure> {
        if let Some((at, list)) = self.listings.lock().unwrap().get(path)
            && at.elapsed() < LISTING_LASTS
        {
            return Ok(list.clone());
        }
        let DiskReply::List(list) = self.ask(&DiskOp::List(path.into()))? else {
            return Err(unexpected());
        };
        let mut listings = self.listings.lock().unwrap();
        listings.retain(|_, (at, _)| at.elapsed() < LISTING_LASTS);
        listings.insert(path.into(), (Instant::now(), list.clone()));
        Ok(list)
    }

    pub fn stat(&self, path: &str) -> Result<Meta, Failure> {
        if let Some((folder, name)) = paths::split(path)
            && let Some((at, list)) = self.listings.lock().unwrap().get(folder)
            && at.elapsed() < LISTING_LASTS
        {
            let known = list.iter().find(|m| m.name == name).cloned();
            return known.ok_or(Failure::Refused(DiskReply::Missing));
        }
        match self.ask(&DiskOp::Stat(path.into()))? {
            DiskReply::Meta(m) => Ok(m),
            _ => Err(unexpected()),
        }
    }

    pub fn change(&self, op: &DiskOp) -> Result<(), Failure> {
        let result = self.ask(op).map(|_| ());
        self.forget_listings();
        result
    }

    pub fn space(&self) -> Option<Space> {
        if let Some((at, space)) = *self.space.lock().unwrap()
            && at.elapsed() < SPACE_LASTS
        {
            return Some(space);
        }
        let Ok(DiskReply::Space { free, total }) = self.ask(&DiskOp::Space) else {
            return None;
        };
        let space = Space { free, total };
        *self.space.lock().unwrap() = Some((Instant::now(), space));
        Some(space)
    }

    pub fn read(&self, path: &str, from: u64, len: u64) -> Result<Reading<'_>, Failure> {
        let (wire, reply) = self.start(&DiskOp::Read {
            path: path.into(),
            from,
            len,
        })?;
        match reply {
            DiskReply::Size(size) if size <= len => Ok(Reading {
                remote: self,
                wire,
                size,
            }),
            _ => Err(unexpected()),
        }
    }

    fn ask(&self, op: &DiskOp) -> Result<DiskReply, Failure> {
        let (wire, reply) = self.start(op)?;
        self.keep(wire);
        Ok(reply)
    }

    fn start(&self, op: &DiskOp) -> Result<(Wire, DiskReply), Failure> {
        while let Some(mut wire) = self.take_idle() {
            if let Ok(reply) = exchange(&mut wire, op) {
                return self.checked(wire, reply);
            }
        }
        let mut wire = self.connect()?;
        let reply = exchange(&mut wire, op)?;
        self.checked(wire, reply)
    }

    fn checked(&self, wire: Wire, reply: DiskReply) -> Result<(Wire, DiskReply), Failure> {
        match accepted(reply) {
            Ok(reply) => Ok((wire, reply)),
            Err(refused) => {
                self.keep(wire);
                Err(refused)
            }
        }
    }

    fn connect(&self) -> io::Result<Wire> {
        let s = connect(self.addr, &Hello::Disk)?;
        s.set_read_timeout(Some(OPERATION_TIMEOUT))?;
        s.set_write_timeout(Some(OPERATION_TIMEOUT))?;
        Ok(BufReader::with_capacity(BUFFER, s))
    }

    fn take_idle(&self) -> Option<Wire> {
        let mut idle = self.idle.lock().unwrap();
        idle.retain(|(_, since)| since.elapsed() < IDLE_CONNECTION_LASTS);
        idle.pop().map(|(wire, _)| wire)
    }

    fn keep(&self, wire: Wire) {
        let mut idle = self.idle.lock().unwrap();
        if idle.len() < MOST_IDLE_CONNECTIONS {
            idle.push((wire, Instant::now()));
        }
    }

    fn forget_listings(&self) {
        self.listings.lock().unwrap().clear();
    }
}

fn exchange(wire: &mut Wire, op: &DiskOp) -> io::Result<DiskReply> {
    send(wire.get_mut(), op)?;
    recv(wire)
}

pub struct Reading<'a> {
    remote: &'a Remote,
    wire: Wire,
    size: u64,
}

impl Reading<'_> {
    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn copy_to(mut self, w: &mut impl Write) -> io::Result<()> {
        if io::copy(&mut self.wire.by_ref().take(self.size), w)? != self.size {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.remote.keep(self.wire);
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod writing {
    use super::*;
    use crate::proto::Part;

    pub struct Writing<'a> {
        remote: &'a Remote,
        wire: Wire,
    }

    impl Remote {
        pub fn write(&self, path: &str) -> Result<Writing<'_>, Failure> {
            let (wire, _) = self.start(&DiskOp::Write(path.into()))?;
            Ok(Writing { remote: self, wire })
        }
    }

    impl Writing<'_> {
        pub fn push(&mut self, bytes: &[u8]) -> Result<(), Failure> {
            Ok(send(self.wire.get_mut(), &Part(bytes.to_vec()))?)
        }

        pub fn finish(mut self) -> Result<(), Failure> {
            send(self.wire.get_mut(), &Part(vec![]))?;
            let reply = recv(&mut self.wire)?;
            self.remote.forget_listings();
            self.remote.checked(self.wire, reply).map(|(wire, _)| {
                self.remote.keep(wire);
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{serve_disk, temp_dir};
    use std::fs;

    #[test]
    fn a_folder_of_another_computer() {
        let root = temp_dir("remote");
        fs::write(root.join("a.txt"), "hello").unwrap();
        let remote = Remote::new(serve_disk(&root));
        assert!(remote.stat("/").unwrap().dir);
        let names: Vec<String> = remote
            .list("/")
            .unwrap()
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(names, ["a.txt"]);
        assert_eq!(remote.stat("/a.txt").unwrap().size, 5);
        let missing = remote.stat("/b.txt");
        assert!(matches!(missing, Err(Failure::Refused(DiskReply::Missing))));

        let mut middle = Vec::new();
        let reading = remote.read("/a.txt", 1, 3).unwrap();
        reading.copy_to(&mut middle).unwrap();
        assert_eq!(middle, b"ell");

        remote.change(&DiskOp::MakeDir("/new".into())).unwrap();
        assert!(remote.stat("/new").unwrap().dir, "listings are read again");
        let again = remote.change(&DiskOp::MakeDir("/new".into()));
        assert!(matches!(again, Err(Failure::Refused(DiskReply::Exists))));
        assert!(remote.space().unwrap().total > 0);
        assert_eq!(
            remote.idle.lock().unwrap().len(),
            1,
            "one connection is enough"
        );
    }

    #[test]
    fn a_connection_that_ended_is_replaced() {
        let remote = Remote::new(serve_disk(&temp_dir("replaced")));
        remote.stat("/").unwrap();
        let idle = remote.idle.lock().unwrap();
        let _ = idle[0].0.get_ref().shutdown(std::net::Shutdown::Both);
        drop(idle);
        remote.stat("/").unwrap();
    }
}
