use super::layout::{ConfigAttribute, Id, Image, ImageFormat, SurfaceAttribute};
use libloading::Library;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::fmt;
use std::sync::OnceLock;

pub type RawDisplay = *mut c_void;
pub type Status = c_int;
type Logger = Option<unsafe extern "C" fn(*mut c_void, *const c_char)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    Call { name: &'static str, status: Status },
    NotOffered(&'static str),
    BadOutput,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Failure::Call { name, status } => write!(f, "VA-API: {name}: {status:#x}"),
            Failure::NotOffered(what) => write!(f, "VA-API: no {what}"),
            Failure::BadOutput => write!(f, "VA-API: unusable output"),
        }
    }
}

pub fn check(name: &'static str, status: Status) -> Result<(), Failure> {
    if status == 0 {
        Ok(())
    } else {
        Err(Failure::Call { name, status })
    }
}

macro_rules! libva {
    ($($(#[$when:meta])? $field:ident = $name:literal ($($argument:ty),*) -> $result:ty;)*) => {
        pub struct Libva {
            $($(#[$when])? pub $field: unsafe extern "C" fn($($argument),*) -> $result,)*
            pub get_display: unsafe extern "C" fn(c_int) -> RawDisplay,
            _libraries: [Library; 2],
        }

        impl Libva {
            unsafe fn load() -> Option<Libva> {
                let base = unsafe { Library::new("libva.so.2") }.ok()?;
                let drm = unsafe { Library::new("libva-drm.so.2") }.ok()?;
                Some(Libva {
                    $($(#[$when])? $field: *unsafe { base.get($name.as_bytes()) }.ok()?,)*
                    get_display: *unsafe { drm.get(b"vaGetDisplayDRM") }.ok()?,
                    _libraries: [base, drm],
                })
            }
        }
    };
}

libva! {
    set_error_logger = "vaSetErrorCallback"(RawDisplay, Logger, *mut c_void) -> Logger;
    set_info_logger = "vaSetInfoCallback"(RawDisplay, Logger, *mut c_void) -> Logger;
    initialize = "vaInitialize"(RawDisplay, *mut c_int, *mut c_int) -> Status;
    terminate = "vaTerminate"(RawDisplay) -> Status;
    config_attributes = "vaGetConfigAttributes"(RawDisplay, i32, u32, *mut ConfigAttribute, c_int) -> Status;
    surface_attributes = "vaQuerySurfaceAttributes"(RawDisplay, Id, *mut SurfaceAttribute, *mut c_uint) -> Status;
    create_config = "vaCreateConfig"(RawDisplay, i32, u32, *const ConfigAttribute, c_int, *mut Id) -> Status;
    destroy_config = "vaDestroyConfig"(RawDisplay, Id) -> Status;
    create_context = "vaCreateContext"(RawDisplay, Id, c_int, c_int, c_int, *const Id, c_int, *mut Id) -> Status;
    destroy_context = "vaDestroyContext"(RawDisplay, Id) -> Status;
    create_surfaces = "vaCreateSurfaces"(RawDisplay, c_uint, c_uint, c_uint, *mut Id, c_uint, *mut SurfaceAttribute, c_uint) -> Status;
    destroy_surfaces = "vaDestroySurfaces"(RawDisplay, *mut Id, c_int) -> Status;
    sync_surface = "vaSyncSurface"(RawDisplay, Id) -> Status;
    create_buffer = "vaCreateBuffer"(RawDisplay, Id, u32, c_uint, c_uint, *const c_void, *mut Id) -> Status;
    destroy_buffer = "vaDestroyBuffer"(RawDisplay, Id) -> Status;
    map_buffer = "vaMapBuffer"(RawDisplay, Id, *mut *mut c_void) -> Status;
    unmap_buffer = "vaUnmapBuffer"(RawDisplay, Id) -> Status;
    most_image_formats = "vaMaxNumImageFormats"(RawDisplay) -> c_int;
    image_formats = "vaQueryImageFormats"(RawDisplay, *mut ImageFormat, *mut c_int) -> Status;
    create_image = "vaCreateImage"(RawDisplay, *mut ImageFormat, c_int, c_int, *mut Image) -> Status;
    destroy_image = "vaDestroyImage"(RawDisplay, Id) -> Status;
    put_image = "vaPutImage"(RawDisplay, Id, Id, c_int, c_int, c_uint, c_uint, c_int, c_int, c_uint, c_uint) -> Status;
    #[cfg(test)]
    export_surface = "vaExportSurfaceHandle"(RawDisplay, Id, u32, u32, *mut c_void) -> Status;
    begin_picture = "vaBeginPicture"(RawDisplay, Id, Id) -> Status;
    render_picture = "vaRenderPicture"(RawDisplay, Id, *const Id, c_int) -> Status;
    end_picture = "vaEndPicture"(RawDisplay, Id) -> Status;
}

impl Libva {
    pub fn installed() -> Option<&'static Libva> {
        static LIBVA: OnceLock<Option<Libva>> = OnceLock::new();
        LIBVA.get_or_init(|| unsafe { Libva::load() }).as_ref()
    }
}
