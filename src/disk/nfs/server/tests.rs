use super::*;
use crate::proto::Os;
use crate::testing::{serve_disk, temp_dir};
use std::fs;
use std::path::{Path, PathBuf};

const LOOKUP: u32 = 3;
const READ: u32 = 6;
const WRITE: u32 = 7;
const CREATE: u32 = 8;
const MKDIR: u32 = 9;
const REMOVE: u32 = 12;
const RENAME: u32 = 14;
const READDIR: u32 = 16;

const OK: u32 = 0;
const NOT_FOUND: u32 = 2;
const ACCESS_DENIED: u32 = 13;
const EXISTS: u32 = 17;
const IS_A_FOLDER: u32 = 21;
const STALE: u32 = 70;

const RPC_HEADER: usize = 6 * 4;

struct Client {
    server: Server,
    root: Vec<u8>,
}

fn arguments(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::default();
    write(&mut w);
    w.into_bytes()
}

impl Client {
    fn new(shared: &Path) -> Self {
        let server = Server::new(0);
        let export = server
            .offer(&Target {
                name: "pc".into(),
                addr: serve_disk(shared),
                os: Os::Ubuntu,
            })
            .unwrap();
        let mut client = Client {
            server,
            root: vec![],
        };
        let mount = |c: &Client| {
            let args = arguments(|w| w.opaque(export.as_bytes()));
            c.call(MOUNT_PROGRAM, mount_procedure::MOUNT, &args)
        };
        let answer = mount(&client);
        let mut r = Reader(&answer[RPC_HEADER..]);
        assert_eq!(r.u32(), Ok(MOUNT_OK));
        client.root = r.opaque().unwrap().to_vec();
        let again = mount(&client);
        assert_eq!(Reader(&again[RPC_HEADER..]).u32(), Ok(MOUNT_DENIED));
        client
    }

    fn call(&self, program: u32, procedure: u32, args: &[u8]) -> Vec<u8> {
        let mut call = arguments(|w| {
            let no_credentials = [0; 4];
            w.u32s(&[9, CALL, 2, program, VERSION, procedure]);
            w.u32s(&no_credentials);
        });
        call.extend(args);
        self.server.answer(&call).unwrap()
    }

    fn nfs(&self, procedure: u32, args: impl FnOnce(&mut Writer)) -> (u32, Vec<u8>) {
        let answer = self.call(NFS_PROGRAM, procedure, &arguments(args));
        let mut r = Reader(&answer[RPC_HEADER..]);
        (r.u32().unwrap(), r.0.to_vec())
    }

    fn lookup(&self, folder: &[u8], name: &str) -> Result<Vec<u8>, u32> {
        let (status, answer) = self.nfs(LOOKUP, |w| {
            w.opaque(folder);
            w.opaque(name.as_bytes());
        });
        match status {
            OK => Ok(Reader(&answer).opaque().unwrap().to_vec()),
            code => Err(code),
        }
    }

    fn create(&self, name: &str) -> (u32, Vec<u8>) {
        self.nfs(CREATE, |w| {
            w.opaque(&self.root);
            w.opaque(name.as_bytes());
            w.u32s(&[1; 1]);
            w.u32s(&[0; 6]);
        })
    }

    fn write(&self, file: &[u8], at: u64, data: &[u8]) -> u32 {
        let (status, _) = self.nfs(WRITE, |w| {
            w.opaque(file);
            w.u64(at);
            w.u32s(&[data.len() as u32, 2]);
            w.opaque(data);
        });
        status
    }

    fn read(&self, file: &[u8]) -> Vec<u8> {
        let (status, answer) = self.nfs(READ, |w| {
            w.opaque(file);
            w.u64(0);
            w.u32(100);
        });
        assert_eq!(status, OK);
        let mut r = Reader(&answer);
        let (_attributes, _count, _end) = (r.u32(), r.u32(), r.u32());
        r.opaque().unwrap().to_vec()
    }

    fn rename(&self, from: &str, to: &str) -> u32 {
        let (status, _) = self.nfs(RENAME, |w| {
            for name in [from, to] {
                w.opaque(&self.root);
                w.opaque(name.as_bytes());
            }
        });
        status
    }

    fn in_folder(&self, procedure: u32, name: &str) -> u32 {
        let (status, _) = self.nfs(procedure, |w| {
            w.opaque(&self.root);
            w.opaque(name.as_bytes());
            w.u32s(&[0; 6]);
        });
        status
    }
}

fn shared(name: &str) -> (PathBuf, Client) {
    let root = temp_dir(name);
    let client = Client::new(&root);
    (root, client)
}

#[test]
fn an_open_file_survives_renames() {
    let (root, c) = shared("nfs-rename");
    assert_eq!(c.create("new.txt").0, OK);
    assert_eq!(c.create("new.txt").0, EXISTS);
    let file = c.lookup(&c.root, "new.txt").unwrap();
    assert_eq!(c.write(&file, 0, b"hello"), OK);
    assert_eq!(c.rename("new.txt", "other.txt"), OK);
    assert_eq!(c.read(&file), b"hello");
    assert_eq!(fs::read(root.join("other.txt")).unwrap(), b"hello");
    assert_eq!(c.lookup(&c.root, "new.txt"), Err(NOT_FOUND));
    assert_eq!(c.rename("none", "x"), NOT_FOUND);
}

#[test]
fn folders_and_names() {
    let (root, c) = shared("nfs-names");
    assert_eq!(c.in_folder(MKDIR, "a\u{301}"), OK);
    assert!(root.join("á").is_dir());
    assert_eq!(c.in_folder(MKDIR, "á"), EXISTS);
    assert_eq!(c.in_folder(REMOVE, "á"), IS_A_FOLDER);
    for bad in ["", "a/b", "a\\b", "a\0"] {
        assert_eq!(c.lookup(&c.root, bad), Err(ACCESS_DENIED), "{bad:?}");
    }
    assert_eq!(c.lookup(&c.root, ".."), Ok(c.root.clone()));
    assert_eq!(c.lookup(&c.root, ".Spotlight-V100"), Err(NOT_FOUND));
}

#[test]
fn what_finder_writes_for_itself_stays_here() {
    let (root, c) = shared("nfs-scratch");
    assert_eq!(c.create("._a").0, OK);
    let file = c.lookup(&c.root, "._a").unwrap();
    assert_eq!(c.write(&file, 0, b"label"), OK);
    assert_eq!(c.read(&file), b"label");
    assert_ne!(c.write(&file, u64::MAX, b"x"), OK);
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}

#[test]
fn a_long_folder_comes_in_parts() {
    let (root, c) = shared("nfs-list");
    for n in 0..50 {
        fs::write(root.join(format!("file-{n:02}")), "").unwrap();
    }
    let (mut names, mut cookie, mut parts) = (vec![], 0, 0);
    loop {
        let (status, answer) = c.nfs(READDIR, |w| {
            w.opaque(&c.root);
            w.u64(cookie);
            w.u64(0);
            w.u32(1024);
        });
        assert_eq!(status, OK);
        parts += 1;
        let mut r = Reader(&answer);
        if r.u32() == Ok(1) {
            const ATTRIBUTE_WORDS: usize = 21;
            for _ in 0..ATTRIBUTE_WORDS {
                r.u32().unwrap();
            }
        }
        r.u64().unwrap();
        while r.u32() == Ok(1) {
            r.u64().unwrap();
            names.push(r.text().unwrap());
            cookie = r.u64().unwrap();
        }
        if r.u32() == Ok(1) {
            break;
        }
    }
    assert!(parts > 1);
    assert_eq!(names.len(), 52);
    assert_eq!(names[..3], [".", "..", "file-00"]);
}

#[test]
fn odd_calls() {
    let (_, c) = shared("nfs-odd");
    let unknown = Handle { disk: 1, file: 0 }.bytes();
    assert_eq!(c.lookup(&unknown, "a"), Err(STALE));
    let result = |answer: Vec<u8>| Reader(&answer[RPC_HEADER - 4..]).u32().unwrap();
    assert_eq!(result(c.call(NFS_PROGRAM, LOOKUP, &[])), GARBAGE_ARGUMENTS);
    assert_eq!(result(c.call(1, 0, &[])), PROGRAM_UNAVAILABLE);
    assert!(c.server.answer(&[0; 7]).is_none());
}

#[test]
fn calls_in_fragments() {
    let mut sent = Vec::new();
    sent.extend(3u32.to_be_bytes());
    sent.extend(b"abc");
    sent.extend((2 | LAST_FRAGMENT).to_be_bytes());
    sent.extend(b"de");
    assert_eq!(read_call(&mut &sent[..]).unwrap(), b"abcde");
    let too_long = (LARGEST_CALL as u32 + 1).to_be_bytes();
    assert!(read_call(&mut &too_long[..]).is_err());
}
