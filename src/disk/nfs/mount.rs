use super::procedures::LARGEST_PART;
use super::xdr::Writer;
use std::ffi::{CStr, CString};
use std::io;
use std::path::Path;
use std::ptr::null_mut;

const ARGS_VERSION: u32 = 88;
const ATTRIBUTE_WORDS: u32 = 2;
const HEADER_BYTES: usize = 7 * 4;

mod attribute {
    pub const FLAGS: u32 = 0;
    pub const NFS_VERSION: u32 = 1;
    pub const READ_SIZE: u32 = 3;
    pub const WRITE_SIZE: u32 = 4;
    pub const READAHEAD: u32 = 6;
    pub const FILE_CACHE_MIN: u32 = 7;
    pub const FILE_CACHE_MAX: u32 = 8;
    pub const FOLDER_CACHE_MIN: u32 = 9;
    pub const FOLDER_CACHE_MAX: u32 = 10;
    pub const LOCK_MODE: u32 = 11;
    pub const SOCKET_TYPE: u32 = 14;
    pub const NFS_PORT: u32 = 15;
    pub const MOUNT_PORT: u32 = 16;
    pub const REQUEST_TIMEOUT: u32 = 17;
    pub const RETRIES: u32 = 18;
    pub const DEAD_TIMEOUT: u32 = 19;
    pub const LOCATIONS: u32 = 21;
    pub const MOUNT_FLAGS: u32 = 22;
    pub const MOUNTED_FROM: u32 = 23;
}

const SOFT: u32 = 1;
const INTERRUPTIBLE: u32 = 1 << 1;
const LOCKS_STAY_LOCAL: u32 = 2;
const READAHEAD_PARTS: u32 = 4;
const CACHE_SECONDS: u32 = 3;
const TIMEOUT_SECONDS: u32 = 8;
const RETRY_COUNT: u32 = 2;
const DEAD_SECONDS: u32 = 20;

pub fn mounted_below(folder: &Path) -> Vec<String> {
    let mut list: *mut libc::statfs = null_mut();
    let count = unsafe { libc::getmntinfo(&mut list, libc::MNT_NOWAIT) };
    if list.is_null() || count <= 0 {
        return vec![];
    }
    let text = |c: &[libc::c_char]| {
        let c = unsafe { CStr::from_ptr(c.as_ptr()) };
        c.to_string_lossy().into_owned()
    };
    unsafe { std::slice::from_raw_parts(list, count as usize) }
        .iter()
        .filter(|m| text(&m.f_fstypename) == "nfs")
        .map(|m| text(&m.f_mntonname))
        .filter(|at| Path::new(at).starts_with(folder))
        .collect()
}

pub fn attach(name: &str, export: &str, port: u16, at: &str) -> io::Result<()> {
    let at = CString::new(at)?;
    let flags = libc::MNT_NOSUID | libc::MNT_NODEV;
    let mut args = arguments(name, export, port, flags as u32);
    let result = unsafe {
        libc::mount(
            c"nfs".as_ptr(),
            at.as_ptr(),
            flags,
            args.as_mut_ptr().cast(),
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn unmount(at: &str) {
    if let Ok(at) = CString::new(at) {
        unsafe { libc::unmount(at.as_ptr(), libc::MNT_FORCE) };
    }
}

#[derive(Default)]
struct Attributes {
    present: u32,
    values: Writer,
}

impl Attributes {
    fn add(&mut self, attribute: u32, values: &[u32]) -> &mut Writer {
        debug_assert!(
            self.present >> attribute == 0,
            "the system reads them in ascending order"
        );
        self.present |= 1 << attribute;
        self.values.u32s(values);
        &mut self.values
    }
}

fn arguments(name: &str, export: &str, port: u16, mount_flags: u32) -> Vec<u8> {
    let mut a = Attributes::default();
    let flags = SOFT | INTERRUPTIBLE;
    let (mask_words, value_words) = (1, 1);
    a.add(attribute::FLAGS, &[mask_words, flags, value_words, flags]);
    a.add(attribute::NFS_VERSION, &[3]);
    a.add(attribute::READ_SIZE, &[LARGEST_PART]);
    a.add(attribute::WRITE_SIZE, &[LARGEST_PART]);
    a.add(attribute::READAHEAD, &[READAHEAD_PARTS]);
    for limit in [
        attribute::FILE_CACHE_MIN,
        attribute::FILE_CACHE_MAX,
        attribute::FOLDER_CACHE_MIN,
        attribute::FOLDER_CACHE_MAX,
    ] {
        a.add(limit, &[CACHE_SECONDS, 0]);
    }
    a.add(attribute::LOCK_MODE, &[LOCKS_STAY_LOCAL]);
    a.add(attribute::SOCKET_TYPE, &[]).opaque(b"tcp4");
    a.add(attribute::NFS_PORT, &[port.into()]);
    a.add(attribute::MOUNT_PORT, &[port.into()]);
    a.add(attribute::REQUEST_TIMEOUT, &[TIMEOUT_SECONDS, 0]);
    a.add(attribute::RETRIES, &[RETRY_COUNT]);
    a.add(attribute::DEAD_TIMEOUT, &[DEAD_SECONDS, 0]);
    write_location(a.add(attribute::LOCATIONS, &[]), name, export);
    a.add(attribute::MOUNT_FLAGS, &[mount_flags]);
    a.add(attribute::MOUNTED_FROM, &[])
        .opaque(format!("{name}:/{name}").as_bytes());

    let size = a.values.len();
    let mut all = Writer::default();
    all.u32s(&[
        ARGS_VERSION,
        (HEADER_BYTES + size) as u32,
        0,
        ATTRIBUTE_WORDS,
        a.present,
        0,
        size as u32,
    ]);
    all.append(a.values);
    all.into_bytes()
}

fn write_location(w: &mut Writer, server_name: &str, export: &str) {
    let (locations, servers, addresses, no_info) = (1, 1, 1, 0);
    w.u32s(&[locations, servers]);
    w.opaque(server_name.as_bytes());
    w.u32(addresses);
    w.opaque(b"127.0.0.1");
    w.u32(no_info);
    let path: Vec<&str> = export.split('/').filter(|p| !p.is_empty()).collect();
    w.u32(path.len() as u32);
    path.iter().for_each(|p| w.opaque(p.as_bytes()));
    w.u32(no_info);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_keep_their_bytes() {
        let flags = (libc::MNT_NOSUID | libc::MNT_NODEV) as u32;
        let args = arguments("macbook é", "/eagle-1/macbook é", 40123, flags);
        let hex: String = args.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "00000058000000f8000000000000000200efcfdb00000000000000dc0000000100000003000000010000000300000003000800000008000000000004000000030000000000000003000000000000000300000000000000030000000000000002000000047463703400009cbb00009cbb000000080000000000000002000000140000000000000001000000010000000a6d6163626f6f6b20c3a9000000000001000000093132372e302e302e310000000000000000000002000000076561676c652d31000000000a6d6163626f6f6b20c3a900000000000000000018000000166d6163626f6f6b20c3a93a2f6d6163626f6f6b20c3a90000"
        );
    }
}
