use objc2_core_foundation::CFString;

const ASSERTION_ON: u32 = 255;
const LOCAL_USER_ACTIVITY: u32 = 0;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        kind: &CFString,
        level: u32,
        name: &CFString,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
    fn IOPMAssertionDeclareUserActivity(name: &CFString, kind: u32, id: *mut u32) -> i32;
}

pub struct Awake(u32);

pub fn keep_awake(why: &str) -> Option<Awake> {
    let name = CFString::from_str(why);
    let kind = CFString::from_static_str("PreventUserIdleDisplaySleep");
    let (mut id, mut activity) = (0, 0);
    let result = unsafe {
        IOPMAssertionDeclareUserActivity(&name, LOCAL_USER_ACTIVITY, &mut activity);
        IOPMAssertionCreateWithName(&kind, ASSERTION_ON, &name, &mut id)
    };
    (result == 0).then_some(Awake(id))
}

impl Drop for Awake {
    fn drop(&mut self) {
        unsafe { IOPMAssertionRelease(self.0) };
    }
}
