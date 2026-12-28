use crate::logos;
use crate::proto::Os;
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

const ONLY_THIS_COMPUTER: u32 = u32::MAX;
const DISCARD_PORT: u16 = 9;
const LOOK_EVERY: Duration = Duration::from_secs(3);

unsafe extern "C" {
    fn DNSServiceRegister(
        service: *mut *mut c_void,
        flags: u32,
        interface: u32,
        name: *const c_char,
        kind: *const c_char,
        domain: *const c_char,
        host: *const c_char,
        port: u16,
        txt_len: u16,
        txt: *const u8,
        callback: *const c_void,
        context: *mut c_void,
    ) -> i32;
    fn DNSServiceRefDeallocate(service: *mut c_void);
}

struct Service(*mut c_void);

unsafe impl Send for Service {}

impl Drop for Service {
    fn drop(&mut self) {
        unsafe { DNSServiceRefDeallocate(self.0) };
    }
}

static ANNOUNCED: Mutex<BTreeMap<String, Vec<Service>>> = Mutex::new(BTreeMap::new());

pub fn introduce(name: &str, os: Os, at: &str, is_mounted: fn(&str) -> bool) {
    let Ok(title) = CString::new(name) else {
        return;
    };
    let mut announced = ANNOUNCED.lock().unwrap();
    if announced.contains_key(at) {
        return;
    }
    let model = format!("model=Eagle-{}", logos::host_name(os));
    let services = [
        register(&title, c"_device-info._tcp", &model),
        register(&title, c"_smb._tcp", ""),
    ];
    announced.insert(at.into(), services.into_iter().flatten().collect());
    let at = at.to_string();
    thread::spawn(move || {
        while ANNOUNCED.lock().unwrap().contains_key(&at) {
            thread::sleep(LOOK_EVERY);
            if !is_mounted(&at) {
                withdraw(&at);
            }
        }
    });
}

pub fn withdraw(at: &str) {
    ANNOUNCED.lock().unwrap().remove(at);
}

fn register(title: &CStr, kind: &CStr, txt: &str) -> Option<Service> {
    let txt = [&[txt.len() as u8], txt.as_bytes()].concat();
    let mut service = null_mut();
    unsafe {
        DNSServiceRegister(
            &mut service,
            0,
            ONLY_THIS_COMPUTER,
            title.as_ptr(),
            kind.as_ptr(),
            null(),
            null(),
            DISCARD_PORT.to_be(),
            txt.len() as u16,
            txt.as_ptr(),
            null(),
            null_mut(),
        );
    }
    (!service.is_null()).then_some(Service(service))
}
