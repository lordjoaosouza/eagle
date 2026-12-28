pub struct Plane {
    pub data: Vec<u8>,
    pub stride: u32,
}

pub enum Planes {
    #[cfg(target_os = "macos")]
    Nv12 { y: Plane, uv: Plane },
    #[cfg(target_os = "linux")]
    I420 { y: Plane, u: Plane, v: Plane },
}

impl Planes {
    pub fn chroma_is_split(&self) -> bool {
        cfg!(target_os = "linux")
    }

    pub fn iter(&self) -> impl Iterator<Item = &Plane> {
        match self {
            #[cfg(target_os = "macos")]
            Planes::Nv12 { y, uv } => [y, uv].into_iter(),
            #[cfg(target_os = "linux")]
            Planes::I420 { y, u, v } => [y, u, v].into_iter(),
        }
    }
}

pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub planes: Planes,
}
