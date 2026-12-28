use super::handles::{Handle, Paths};
use super::xdr::{Garbage, Reader, Writer};
use crate::disk::paths::{is_never_there, is_scratch, join, split};
use crate::disk::remote::{Failure, Remote, Space};
use crate::proto::{DiskOp, DiskReply, Meta, Part};
use std::time::UNIX_EPOCH;

pub const LARGEST_PART: u32 = 512 << 10;
const BLOCK: u32 = 4096;
const FOLDER_ENTRY_OVERHEAD: usize = 160;
const BEST_FOLDER_READ: u32 = 64 << 10;
const LONGEST_NAME: u32 = 255;
const UNKNOWN_SPACE: Space = Space {
    free: 1 << 40,
    total: 1 << 41,
};
const FILE_COUNTS: [u64; 3] = [1 << 30, 1 << 29, 1 << 29];

const REGULAR_FILE: u32 = 1;
const FOLDER: u32 = 2;
const OWNER_MAY_RUN: u32 = 0o100;

const DATA_SYNC: u32 = 2;
const UNCHECKED: u32 = 0;
const HOMOGENEOUS_AND_CAN_SET_TIME: u32 = 0x18;

mod procedure {
    pub const GETATTR: u32 = 1;
    pub const SETATTR: u32 = 2;
    pub const LOOKUP: u32 = 3;
    pub const ACCESS: u32 = 4;
    pub const READLINK: u32 = 5;
    pub const READ: u32 = 6;
    pub const WRITE: u32 = 7;
    pub const CREATE: u32 = 8;
    pub const MKDIR: u32 = 9;
    pub const REMOVE: u32 = 12;
    pub const RMDIR: u32 = 13;
    pub const RENAME: u32 = 14;
    pub const LINK: u32 = 15;
    pub const READDIR: u32 = 16;
    pub const READDIRPLUS: u32 = 17;
    pub const FSSTAT: u32 = 18;
    pub const FSINFO: u32 = 19;
    pub const PATHCONF: u32 = 20;
    pub const COMMIT: u32 = 21;
}

mod status {
    pub const OK: u32 = 0;
    pub const NOT_FOUND: u32 = 2;
    pub const IO: u32 = 5;
    pub const ACCESS_DENIED: u32 = 13;
    pub const EXISTS: u32 = 17;
    pub const IS_A_FOLDER: u32 = 21;
    pub const NO_SPACE: u32 = 28;
    pub const NOT_EMPTY: u32 = 66;
    pub const STALE: u32 = 70;
    pub const NOT_SUPPORTED: u32 = 10_004;
}

#[derive(Debug)]
enum Stop {
    Garbage,
    Status(u32),
}

impl From<Garbage> for Stop {
    fn from(_: Garbage) -> Self {
        Stop::Garbage
    }
}

impl From<Failure> for Stop {
    fn from(f: Failure) -> Self {
        Stop::Status(match f {
            Failure::Refused(DiskReply::Missing) => status::NOT_FOUND,
            Failure::Refused(DiskReply::Exists) => status::EXISTS,
            Failure::Refused(DiskReply::NotEmpty) => status::NOT_EMPTY,
            Failure::Refused(DiskReply::Denied) => status::ACCESS_DENIED,
            Failure::Refused(DiskReply::Full) => status::NO_SPACE,
            Failure::Refused(_) | Failure::Unreachable(_) => status::IO,
        })
    }
}

const MISSING: Stop = Stop::Status(status::NOT_FOUND);

type Done = Result<(), Stop>;

#[derive(Default)]
struct NewAttributes {
    size: Option<u64>,
    modified: Option<i64>,
    exec: Option<bool>,
}

impl NewAttributes {
    fn read(r: &mut Reader) -> Result<Self, Garbage> {
        let mode = r.optional(Reader::u32)?;
        for _user_then_group in 0..2 {
            r.optional(Reader::u32)?;
        }
        let size = r.optional(Reader::u64)?;
        let _accessed = read_new_time(r)?;
        let modified = read_new_time(r)?;
        Ok(NewAttributes {
            size,
            modified,
            exec: mode.map(|m| m & OWNER_MAY_RUN != 0),
        })
    }

    fn is_empty(&self) -> bool {
        self.size.is_none() && self.modified.is_none() && self.exec.is_none()
    }
}

fn read_new_time(r: &mut Reader) -> Result<Option<i64>, Garbage> {
    const KEEP: u32 = 0;
    const NOW: u32 = 1;
    match r.u32()? {
        KEEP => Ok(None),
        NOW => Ok(Some(UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64))),
        _ => {
            let seconds = r.u32()?;
            let _nanoseconds = r.u32()?;
            Ok(Some(seconds.into()))
        }
    }
}

pub struct Disk {
    pub name: String,
    pub remote: Remote,
    pub key: u64,
    pub paths: Paths,
}

impl Disk {
    pub fn handle(&self, path: &str) -> [u8; 16] {
        let (disk, file) = (self.key, self.paths.id(path));
        Handle { disk, file }.bytes()
    }

    pub fn answer_stale(procedure: u32, w: &mut Writer) {
        write_failure(procedure, status::STALE, w);
    }

    pub fn answer(
        &self,
        procedure: u32,
        path: &str,
        args: &mut Reader,
        w: &mut Writer,
    ) -> Result<(), Garbage> {
        let start = w.len();
        w.u32(status::OK);
        match self.run(procedure, path, args, w) {
            Ok(()) => Ok(()),
            Err(Stop::Garbage) => Err(Garbage),
            Err(Stop::Status(code)) => {
                w.truncate(start);
                write_failure(procedure, code, w);
                Ok(())
            }
        }
    }

    fn run(&self, procedure: u32, path: &str, args: &mut Reader, w: &mut Writer) -> Done {
        match procedure {
            procedure::GETATTR => {
                self.write_attributes(w, path, &self.meta(path)?);
                Ok(())
            }
            procedure::SETATTR => self.set_attributes(path, args, w),
            procedure::LOOKUP => self.lookup(path, args, w),
            procedure::ACCESS => self.access(path, args, w),
            procedure::READ => self.read(path, args, w),
            procedure::WRITE => self.write(path, args, w),
            procedure::CREATE => self.create(path, args, w),
            procedure::MKDIR => self.make_folder(path, args, w),
            procedure::REMOVE | procedure::RMDIR => self.remove(procedure, path, args, w),
            procedure::RENAME => self.rename(path, args, w),
            procedure::READDIR | procedure::READDIRPLUS => self.list(procedure, path, args, w),
            procedure::FSSTAT => self.space(path, w),
            procedure::FSINFO => self.limits(path, w),
            procedure::PATHCONF => self.name_rules(path, w),
            procedure::COMMIT => {
                self.write_change(w, path);
                w.u64(self.key);
                Ok(())
            }
            _ => Err(Stop::Status(status::NOT_SUPPORTED)),
        }
    }

    fn meta(&self, path: &str) -> Result<Meta, Stop> {
        if is_scratch(path) {
            return self.remote.scratch.meta(path).ok_or(MISSING);
        }
        if is_never_there(path) {
            return Err(MISSING);
        }
        Ok(self.remote.stat(path)?)
    }

    fn child(&self, folder: &str, name: &str) -> Result<String, Stop> {
        match name {
            "." => Ok(folder.into()),
            ".." => Ok(split(folder).map_or("/", |(above, _)| above).into()),
            _ if name.is_empty() || name.contains(['/', '\0', '\\']) => {
                Err(Stop::Status(status::ACCESS_DENIED))
            }
            _ => Ok(join(folder, name)),
        }
    }

    fn set_attributes(&self, path: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let new = NewAttributes::read(args)?;
        if is_scratch(path) {
            if let Some(size) = new.size {
                self.remote.scratch.resize(path, size);
            }
        } else if !new.is_empty() && path != "/" {
            self.remote.change(&DiskOp::Set {
                path: path.into(),
                size: new.size,
                modified: new.modified,
                exec: new.exec,
            })?;
        }
        self.write_change(w, path);
        Ok(())
    }

    fn lookup(&self, folder: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let path = self.child(folder, &args.text()?)?;
        let meta = self.meta(&path)?;
        w.opaque(&self.handle(&path));
        self.write_optional_attributes(w, &path, Some(&meta));
        self.write_optional_attributes(w, folder, None);
        Ok(())
    }

    fn access(&self, path: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let wanted = args.u32()?;
        self.write_optional_attributes(w, path, Some(&self.meta(path)?));
        w.u32(wanted);
        Ok(())
    }

    fn read(&self, path: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let from = args.u64()?;
        let len = args.u32()?.min(LARGEST_PART);
        let data = if is_scratch(path) {
            let scratch = &self.remote.scratch;
            scratch.read(path, from, len as usize).ok_or(MISSING)?
        } else {
            let reading = self.remote.read(path, from, len.into())?;
            let mut data = Vec::with_capacity(reading.size() as usize);
            reading.copy_to(&mut data).map_err(Failure::from)?;
            data
        };
        self.write_optional_attributes(w, path, None);
        w.u32(data.len() as u32);
        w.bool(data.len() < len as usize);
        w.opaque(&data);
        Ok(())
    }

    fn write(&self, path: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let at = args.u64()?;
        let _count = args.u32()?;
        let _stability = args.u32()?;
        let data = args.opaque()?;
        if is_scratch(path) {
            if !self.remote.scratch.write_at(path, at, data) {
                return Err(Stop::Status(status::NO_SPACE));
            }
        } else {
            self.remote.change(&DiskOp::Put {
                path: path.into(),
                at,
                data: Part(data.to_vec()),
            })?;
        }
        self.write_change(w, path);
        w.u32(data.len() as u32);
        w.u32(DATA_SYNC);
        w.u64(self.key);
        Ok(())
    }

    fn create(&self, folder: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let path = self.child(folder, &args.text()?)?;
        let only_if_new = args.u32()? != UNCHECKED;
        if is_scratch(&path) {
            self.remote.scratch.put(&path, vec![]);
        } else {
            self.remote.change(&DiskOp::Create {
                path: path.clone(),
                new: only_if_new,
            })?;
        }
        self.write_created(w, folder, &path);
        Ok(())
    }

    fn make_folder(&self, folder: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let path = self.child(folder, &args.text()?)?;
        self.remote.change(&DiskOp::MakeDir(path.clone()))?;
        self.write_created(w, folder, &path);
        Ok(())
    }

    fn remove(&self, procedure: u32, folder: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let path = self.child(folder, &args.text()?)?;
        if is_scratch(&path) {
            if !self.remote.scratch.remove(&path) {
                return Err(MISSING);
            }
        } else {
            if procedure == procedure::REMOVE && self.meta(&path).is_ok_and(|m| m.dir) {
                return Err(Stop::Status(status::IS_A_FOLDER));
            }
            self.remote.change(&DiskOp::RemoveOne(path.clone()))?;
            self.remote.scratch.forget_companions(&path);
        }
        self.write_change(w, folder);
        Ok(())
    }

    fn rename(&self, from_folder: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let from = self.child(from_folder, &args.text()?)?;
        let handle = Handle::parse(args.opaque()?).ok_or(Garbage)?;
        let to_folder = self.paths.path(handle.file).ok_or(Garbage)?;
        let to = self.child(&to_folder, &args.text()?)?;
        if is_scratch(&from) || is_scratch(&to) {
            if !self.remote.scratch.rename(&from, &to) {
                return Err(MISSING);
            }
        } else if from != to {
            self.remote.change(&DiskOp::Move {
                from: from.clone(),
                to: to.clone(),
            })?;
        }
        self.paths.renamed(&from, &to);
        self.write_change(w, from_folder);
        self.write_change(w, &to_folder);
        Ok(())
    }

    fn list(&self, procedure: u32, folder: &str, args: &mut Reader, w: &mut Writer) -> Done {
        let first = args.u64()?;
        let _verifier = args.u64()?;
        let with_attributes = procedure == procedure::READDIRPLUS;
        if with_attributes {
            let _size_of_names = args.u32()?;
        }
        let limit = args.u32()?.min(LARGEST_PART) as usize;

        let entries = self.remote.list(folder)?;
        self.write_optional_attributes(w, folder, self.meta(folder).ok().as_ref());
        w.u64(self.key);
        let itself_and_above = [(".", None), ("..", None)];
        let entries = itself_and_above
            .into_iter()
            .chain(entries.iter().map(|m| (m.name.as_str(), Some(m))));
        let start = w.len();
        let mut is_complete = true;
        for (position, (name, meta)) in (1..).zip(entries).skip(first as usize) {
            if w.len() - start + name.len() + FOLDER_ENTRY_OVERHEAD > limit {
                is_complete = false;
                break;
            }
            let path = self.child(folder, name).unwrap_or_default();
            w.bool(true);
            w.u64(self.file_number(&path));
            w.opaque(name.as_bytes());
            w.u64(position);
            if with_attributes {
                self.write_optional_attributes(w, &path, meta);
                w.bool(true);
                w.opaque(&self.handle(&path));
            }
        }
        w.bool(false);
        w.bool(is_complete);
        Ok(())
    }

    fn space(&self, path: &str, w: &mut Writer) -> Done {
        self.write_optional_attributes(w, path, Some(&self.meta(path)?));
        let Space { free, total } = self.remote.space().unwrap_or(UNKNOWN_SPACE);
        for v in [total, free, free].into_iter().chain(FILE_COUNTS) {
            w.u64(v);
        }
        let seconds_without_changes = 0;
        w.u32(seconds_without_changes);
        Ok(())
    }

    fn limits(&self, path: &str, w: &mut Writer) -> Done {
        self.write_optional_attributes(w, path, Some(&self.meta(path)?));
        let (most, best, multiple) = (LARGEST_PART, LARGEST_PART, BLOCK);
        w.u32s(&[most, best, multiple]);
        w.u32s(&[most, best, multiple]);
        w.u32(BEST_FOLDER_READ);
        w.u64(i64::MAX as u64);
        let time_precision = [1, 0];
        w.u32s(&time_precision);
        w.u32(HOMOGENEOUS_AND_CAN_SET_TIME);
        Ok(())
    }

    fn name_rules(&self, path: &str, w: &mut Writer) -> Done {
        self.write_optional_attributes(w, path, Some(&self.meta(path)?));
        let most_links = 1;
        w.u32s(&[most_links, LONGEST_NAME]);
        let refuses_long_names = true;
        let only_the_owner_gives_away = true;
        let ignores_case = false;
        let keeps_case = true;
        for rule in [
            refuses_long_names,
            only_the_owner_gives_away,
            ignores_case,
            keeps_case,
        ] {
            w.bool(rule);
        }
        Ok(())
    }

    fn file_number(&self, path: &str) -> u64 {
        self.paths.id(path) + 1
    }

    fn write_attributes(&self, w: &mut Writer, path: &str, m: &Meta) {
        let (kind, links) = if m.dir {
            (FOLDER, 2)
        } else {
            (REGULAR_FILE, 1)
        };
        let mode = if m.dir || m.exec { 0o755 } else { 0o644 };
        let (user, group) = unsafe { (libc::getuid(), libc::getgid()) };
        w.u32s(&[kind, mode, links, user, group]);
        let size = if m.dir { BLOCK.into() } else { m.size };
        w.u64(size);
        w.u64(size.next_multiple_of(BLOCK.into()));
        let device = 0;
        w.u64(device);
        w.u64(self.key);
        w.u64(self.file_number(path));
        let modified = m.modified.clamp(0, u32::MAX.into()) as u32;
        for _accessed_modified_changed in 0..3 {
            w.u32s(&[modified, 0]);
        }
    }

    fn write_optional_attributes(&self, w: &mut Writer, path: &str, m: Option<&Meta>) {
        w.bool(m.is_some());
        if let Some(m) = m {
            self.write_attributes(w, path, m);
        }
    }

    fn write_change(&self, w: &mut Writer, path: &str) {
        let knows_what_was_before = false;
        w.bool(knows_what_was_before);
        self.write_optional_attributes(w, path, self.meta(path).ok().as_ref());
    }

    fn write_created(&self, w: &mut Writer, folder: &str, path: &str) {
        w.bool(true);
        w.opaque(&self.handle(path));
        self.write_optional_attributes(w, path, self.meta(path).ok().as_ref());
        self.write_change(w, folder);
    }
}

fn write_failure(procedure: u32, code: u32, w: &mut Writer) {
    w.u32(code);
    let absent_attributes = match procedure {
        procedure::GETATTR => 0,
        procedure::LOOKUP
        | procedure::ACCESS
        | procedure::READLINK
        | procedure::READ
        | procedure::READDIR
        | procedure::READDIRPLUS
        | procedure::FSSTAT
        | procedure::FSINFO
        | procedure::PATHCONF => 1,
        procedure::LINK => 3,
        procedure::RENAME => 4,
        _ => 2,
    };
    for _ in 0..absent_attributes {
        w.bool(false);
    }
}
