use super::handles::{Handle, Paths};
use super::procedures::Disk;
use super::volume_icon::{self, FLAGS_FILE, ICON_FILE};
use super::xdr::{Garbage, Reader, Writer};
use crate::computers::Target;
use crate::disk::remote::Remote;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

const ANSWERS_AT_ONCE: usize = 8;
const LARGEST_CALL: usize = 4 << 20;
const LAST_FRAGMENT: u32 = 1 << 31;
const LENGTH_BYTES: usize = 4;

const MOUNT_PROGRAM: u32 = 100_005;
const NFS_PROGRAM: u32 = 100_003;
const VERSION: u32 = 3;

const CALL: u32 = 0;
const REPLY: u32 = 1;
const NO_VERIFIER: [u32; 2] = [0, 0];
const SUCCESS: u32 = 0;
const PROGRAM_UNAVAILABLE: u32 = 1;
const PROGRAM_MISMATCH: u32 = 2;
const GARBAGE_ARGUMENTS: u32 = 4;

mod mount_procedure {
    pub const MOUNT: u32 = 1;
    pub const DUMP: u32 = 2;
    pub const EXPORT: u32 = 5;
}
const MOUNT_OK: u32 = 0;
const MOUNT_DENIED: u32 = 13;
const UNIX_CREDENTIALS: u32 = 1;

const NFS_NULL: u32 = 0;

pub struct Server {
    port: u16,
    offers: Mutex<HashMap<String, Arc<Disk>>>,
    disks: Mutex<HashMap<u64, Arc<Disk>>>,
}

impl Server {
    pub fn running() -> io::Result<&'static Arc<Server>> {
        static SERVER: OnceLock<Arc<Server>> = OnceLock::new();
        if let Some(s) = SERVER.get() {
            return Ok(s);
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let server = Arc::new(Server::new(listener.local_addr()?.port()));
        thread::Builder::new().name("nfs".into()).spawn({
            let server = server.clone();
            move || {
                for s in listener.incoming().flatten() {
                    let server = server.clone();
                    thread::spawn(move || server.talk(s));
                }
            }
        })?;
        Ok(SERVER.get_or_init(|| server))
    }

    fn new(port: u16) -> Self {
        Server {
            port,
            offers: Default::default(),
            disks: Default::default(),
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn serves(&self, computer: &Target) -> bool {
        let disks = self.disks.lock().unwrap();
        disks
            .values()
            .any(|d| d.name == computer.name && d.remote.addr == computer.addr)
    }

    pub fn offer(&self, computer: &Target) -> io::Result<String> {
        let name = &computer.name;
        let disk = Disk {
            name: name.clone(),
            remote: Remote::new(computer.addr),
            key: random()?,
            paths: Paths::default(),
        };
        if let Some(logo) = volume_icon::logo(computer.os) {
            disk.remote.scratch.put(ICON_FILE, logo);
            let flags = volume_icon::has_custom_icon();
            disk.remote.scratch.put(FLAGS_FILE, flags);
        }
        let export = format!("/eagle-{:016x}{:016x}/{name}", random()?, random()?);
        self.disks.lock().unwrap().retain(|_, d| d.name != *name);
        let mut offers = self.offers.lock().unwrap();
        offers.insert(export.clone(), Arc::new(disk));
        Ok(export)
    }

    fn talk(self: &Arc<Self>, mut s: TcpStream) -> io::Result<()> {
        s.set_nodelay(true)?;
        let out = Arc::new(Mutex::new(s.try_clone()?));
        let (calls, waiting) = channel();
        let waiting = Arc::new(Mutex::new(waiting));
        for _ in 0..ANSWERS_AT_ONCE {
            let (server, waiting, out) = (self.clone(), waiting.clone(), out.clone());
            thread::spawn(move || server.answer_calls(&waiting, &out));
        }
        while calls.send(read_call(&mut s)?).is_ok() {}
        Ok(())
    }

    fn answer_calls(&self, waiting: &Mutex<Receiver<Vec<u8>>>, out: &Mutex<TcpStream>) {
        loop {
            let Ok(call) = waiting.lock().unwrap().recv() else {
                return;
            };
            if let Some(answer) = self.answer(&call)
                && write_answer(&mut out.lock().unwrap(), &answer).is_err()
            {
                return;
            }
        }
    }

    fn answer(&self, call: &[u8]) -> Option<Vec<u8>> {
        let mut args = Reader(call);
        let call = Call::read(&mut args).ok()?;
        let mut w = Writer::default();
        w.u32s(&[call.id, REPLY, 0]);
        w.u32s(&NO_VERIFIER);
        let header = w.len();
        let answered = match (call.program, call.version) {
            (MOUNT_PROGRAM, VERSION) => self.mount(call.procedure, &mut args, &mut w),
            (NFS_PROGRAM, VERSION) => self.nfs(call.procedure, &mut args, &mut w),
            (MOUNT_PROGRAM | NFS_PROGRAM, _) => {
                w.u32s(&[PROGRAM_MISMATCH, VERSION, VERSION]);
                Ok(())
            }
            _ => {
                w.u32(PROGRAM_UNAVAILABLE);
                Ok(())
            }
        };
        if answered.is_err() {
            w.truncate(header);
            w.u32(GARBAGE_ARGUMENTS);
        }
        Some(w.into_bytes())
    }

    fn mount(&self, procedure: u32, args: &mut Reader, w: &mut Writer) -> Result<(), Garbage> {
        w.u32(SUCCESS);
        match procedure {
            mount_procedure::MOUNT => {
                let export = args.text()?;
                let Some(disk) = self.offers.lock().unwrap().remove(&export) else {
                    w.u32(MOUNT_DENIED);
                    return Ok(());
                };
                w.u32(MOUNT_OK);
                w.opaque(&disk.handle("/"));
                let ways_to_identify = 1;
                w.u32s(&[ways_to_identify, UNIX_CREDENTIALS]);
                self.disks.lock().unwrap().insert(disk.key, disk);
            }
            mount_procedure::DUMP | mount_procedure::EXPORT => w.bool(false),
            _ => {}
        }
        Ok(())
    }

    fn nfs(&self, procedure: u32, args: &mut Reader, w: &mut Writer) -> Result<(), Garbage> {
        w.u32(SUCCESS);
        if procedure == NFS_NULL {
            return Ok(());
        }
        let handle = Handle::parse(args.opaque()?);
        let file = handle.and_then(|h| {
            let disk = self.disks.lock().unwrap().get(&h.disk).cloned()?;
            let path = disk.paths.path(h.file)?;
            Some((disk, path))
        });
        match file {
            Some((disk, path)) => disk.answer(procedure, &path, args, w),
            None => {
                Disk::answer_stale(procedure, w);
                Ok(())
            }
        }
    }
}

struct Call {
    id: u32,
    program: u32,
    version: u32,
    procedure: u32,
}

impl Call {
    fn read(r: &mut Reader) -> Result<Self, Garbage> {
        let id = r.u32()?;
        if r.u32()? != CALL {
            return Err(Garbage);
        }
        let _rpc_version = r.u32()?;
        let call = Call {
            id,
            program: r.u32()?,
            version: r.u32()?,
            procedure: r.u32()?,
        };
        for _credentials_then_verifier in 0..2 {
            r.u32()?;
            r.opaque()?;
        }
        Ok(call)
    }
}

fn read_call(s: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut call = Vec::new();
    loop {
        let mut header = [0u8; LENGTH_BYTES];
        s.read_exact(&mut header)?;
        let header = u32::from_be_bytes(header);
        let start = call.len();
        let end = start + (header & !LAST_FRAGMENT) as usize;
        if end > LARGEST_CALL {
            return Err(io::ErrorKind::InvalidData.into());
        }
        call.resize(end, 0);
        s.read_exact(&mut call[start..])?;
        if header & LAST_FRAGMENT != 0 {
            return Ok(call);
        }
    }
}

fn write_answer(s: &mut TcpStream, answer: &[u8]) -> io::Result<()> {
    let mut framed = Vec::with_capacity(LENGTH_BYTES + answer.len());
    framed.extend((answer.len() as u32 | LAST_FRAGMENT).to_be_bytes());
    framed.extend(answer);
    s.write_all(&framed)
}

fn random() -> io::Result<u64> {
    let mut bytes = [0u8; 8];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(u64::from_ne_bytes(bytes))
}

#[cfg(test)]
mod tests;
