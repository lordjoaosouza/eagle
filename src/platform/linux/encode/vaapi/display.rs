use super::layout::{
    CODED_BADLY, CodedSegment, ConfigAttribute, Id, Image, ImageFormat, NO_ID, NOT_SUPPORTED,
    PROGRESSIVE, Plain, SurfaceAttribute, buffer, surface_attribute,
};
use super::library::{Failure, Libva, RawDisplay, check};
use std::ffi::{c_int, c_uint, c_void};
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;

const RENDER_NODES: &str = "/dev/dri";
const MOST_SURFACE_ATTRIBUTES: usize = 64;
const USUAL_ALIGNMENT: (u32, u32) = (16, 16);

pub struct Display {
    libva: &'static Libva,
    raw: RawDisplay,
    _node: File,
}

unsafe impl Send for Display {}
unsafe impl Sync for Display {}

#[derive(Clone, Copy)]
enum Kind {
    Config,
    Context,
    Surface,
    Buffer,
    Image,
}

pub struct Handle {
    pub id: Id,
    kind: Kind,
    display: Arc<Display>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        let Display { libva, raw, .. } = *self.display;
        unsafe {
            match self.kind {
                Kind::Config => (libva.destroy_config)(raw, self.id),
                Kind::Context => (libva.destroy_context)(raw, self.id),
                Kind::Surface => (libva.destroy_surfaces)(raw, &mut self.id, 1),
                Kind::Buffer => (libva.destroy_buffer)(raw, self.id),
                Kind::Image => (libva.destroy_image)(raw, self.id),
            }
        };
    }
}

pub struct MappedImage {
    pub handle: Handle,
    layout: Image,
}

pub fn render_nodes() -> Vec<PathBuf> {
    let is_render_node = |path: &PathBuf| {
        let name = path.file_name().and_then(|n| n.to_str());
        name.is_some_and(|n| n.starts_with("renderD"))
    };
    let entries = fs::read_dir(RENDER_NODES).into_iter().flatten().flatten();
    let mut nodes: Vec<PathBuf> = entries.map(|e| e.path()).filter(is_render_node).collect();
    nodes.sort();
    nodes
}

impl Display {
    pub fn open(node: &Path) -> Result<Arc<Self>, Failure> {
        let libva = Libva::installed().ok_or(Failure::NotOffered("libva"))?;
        let node = File::options()
            .read(true)
            .write(true)
            .open(node)
            .map_err(|_| Failure::NotOffered("access to the graphics card"))?;
        let raw = unsafe { (libva.get_display)(node.as_raw_fd()) };
        if raw.is_null() {
            return Err(Failure::NotOffered("display"));
        }
        let display = Display {
            libva,
            raw,
            _node: node,
        };
        let (mut major, mut minor) = (0, 0);
        unsafe {
            (libva.set_info_logger)(raw, None, null_mut());
            (libva.set_error_logger)(raw, None, null_mut());
            let started = (libva.initialize)(raw, &mut major, &mut minor);
            check("vaInitialize", started)?;
        }
        Ok(Arc::new(display))
    }

    fn own(self: &Arc<Self>, id: Id, kind: Kind) -> Handle {
        Handle {
            id,
            kind,
            display: self.clone(),
        }
    }

    pub fn attribute(&self, profile: i32, entrypoint: u32, kind: u32) -> Option<u32> {
        let mut asked = ConfigAttribute {
            kind,
            value: NOT_SUPPORTED,
        };
        let status =
            unsafe { (self.libva.config_attributes)(self.raw, profile, entrypoint, &mut asked, 1) };
        (status == 0 && asked.value != NOT_SUPPORTED).then_some(asked.value)
    }

    pub fn config(
        self: &Arc<Self>,
        profile: i32,
        entrypoint: u32,
        attributes: &[ConfigAttribute],
    ) -> Result<Handle, Failure> {
        let mut id = NO_ID;
        let status = unsafe {
            (self.libva.create_config)(
                self.raw,
                profile,
                entrypoint,
                attributes.as_ptr(),
                attributes.len() as c_int,
                &mut id,
            )
        };
        check("vaCreateConfig", status)?;
        Ok(self.own(id, Kind::Config))
    }

    pub fn alignment(&self, config: &Handle) -> (u32, u32) {
        let mut list = [SurfaceAttribute::integer(0, 0); MOST_SURFACE_ATTRIBUTES];
        let mut count = list.len() as c_uint;
        let status = unsafe {
            (self.libva.surface_attributes)(self.raw, config.id, list.as_mut_ptr(), &mut count)
        };
        let known = if status == 0 { count as usize } else { 0 };
        let found = list[..known]
            .iter()
            .find(|a| a.kind == surface_attribute::ALIGNMENT);
        found.map_or(USUAL_ALIGNMENT, |attribute| {
            let powers = unsafe { attribute.value.integer }.cast_unsigned();
            (1 << (powers & 0xf), 1 << (powers >> 4 & 0xf))
        })
    }

    pub fn context(
        self: &Arc<Self>,
        config: &Handle,
        (width, height): (u32, u32),
        surfaces: &[Id],
    ) -> Result<Handle, Failure> {
        let mut id = NO_ID;
        let status = unsafe {
            (self.libva.create_context)(
                self.raw,
                config.id,
                width as c_int,
                height as c_int,
                PROGRESSIVE,
                surfaces.as_ptr(),
                surfaces.len() as c_int,
                &mut id,
            )
        };
        check("vaCreateContext", status)?;
        Ok(self.own(id, Kind::Context))
    }

    pub fn surface(
        self: &Arc<Self>,
        format: u32,
        (width, height): (u32, u32),
        attributes: &mut [SurfaceAttribute],
    ) -> Result<Handle, Failure> {
        let mut id = NO_ID;
        let status = unsafe {
            (self.libva.create_surfaces)(
                self.raw,
                format,
                width,
                height,
                &mut id,
                1,
                attributes.as_mut_ptr(),
                attributes.len() as c_uint,
            )
        };
        check("vaCreateSurfaces", status)?;
        Ok(self.own(id, Kind::Surface))
    }

    pub fn wait(&self, surface: &Handle) -> Result<(), Failure> {
        let status = unsafe { (self.libva.sync_surface)(self.raw, surface.id) };
        check("vaSyncSurface", status)
    }

    fn create_buffer(
        self: &Arc<Self>,
        context: &Handle,
        kind: u32,
        size: usize,
        content: *const c_void,
    ) -> Result<Handle, Failure> {
        let mut id = NO_ID;
        let status = unsafe {
            (self.libva.create_buffer)(
                self.raw,
                context.id,
                kind,
                size as c_uint,
                1,
                content,
                &mut id,
            )
        };
        check("vaCreateBuffer", status)?;
        Ok(self.own(id, Kind::Buffer))
    }

    pub fn buffer<T: Plain>(
        self: &Arc<Self>,
        context: &Handle,
        kind: u32,
        content: &T,
    ) -> Result<Handle, Failure> {
        self.create_buffer(context, kind, size_of::<T>(), (&raw const *content).cast())
    }

    pub fn bytes(
        self: &Arc<Self>,
        context: &Handle,
        kind: u32,
        content: &[u8],
    ) -> Result<Handle, Failure> {
        self.create_buffer(context, kind, content.len(), content.as_ptr().cast())
    }

    pub fn coded_buffer(
        self: &Arc<Self>,
        context: &Handle,
        size: usize,
    ) -> Result<Handle, Failure> {
        self.create_buffer(context, buffer::CODED, size, null())
    }

    pub fn run(
        &self,
        context: &Handle,
        target: &Handle,
        buffers: &[Handle],
    ) -> Result<(), Failure> {
        let ids: Vec<Id> = buffers.iter().map(|b| b.id).collect();
        let Libva {
            begin_picture,
            render_picture,
            end_picture,
            ..
        } = self.libva;
        unsafe {
            check(
                "vaBeginPicture",
                begin_picture(self.raw, context.id, target.id),
            )?;
            let sent = render_picture(self.raw, context.id, ids.as_ptr(), ids.len() as c_int);
            let ended = end_picture(self.raw, context.id);
            check("vaRenderPicture", sent)?;
            check("vaEndPicture", ended)
        }
    }

    fn mapped<T>(
        &self,
        buffer: Id,
        action: impl FnOnce(*mut c_void) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut start = null_mut();
        let status = unsafe { (self.libva.map_buffer)(self.raw, buffer, &mut start) };
        check("vaMapBuffer", status)?;
        let result = if start.is_null() {
            Err(Failure::BadOutput)
        } else {
            action(start)
        };
        let status = unsafe { (self.libva.unmap_buffer)(self.raw, buffer) };
        check("vaUnmapBuffer", status)?;
        result
    }

    pub fn coded_bytes(&self, coded: &Handle) -> Result<Vec<u8>, Failure> {
        self.mapped(coded.id, |start| {
            let mut bytes = vec![];
            let mut next = start.cast_const().cast::<CodedSegment>();
            while let Some(segment) = unsafe { next.as_ref() } {
                if segment.status & CODED_BADLY != 0 || segment.data.is_null() {
                    return Err(Failure::BadOutput);
                }
                let content =
                    unsafe { std::slice::from_raw_parts(segment.data, segment.size as usize) };
                bytes.extend_from_slice(content);
                next = segment.next;
            }
            if bytes.is_empty() {
                return Err(Failure::BadOutput);
            }
            Ok(bytes)
        })
    }

    pub fn image(
        self: &Arc<Self>,
        fourcc: u32,
        (width, height): (u32, u32),
    ) -> Result<MappedImage, Failure> {
        let most = unsafe { (self.libva.most_image_formats)(self.raw) };
        let mut formats = vec![ImageFormat::blank(); usize::try_from(most).unwrap_or(0)];
        let mut count = 0;
        let status =
            unsafe { (self.libva.image_formats)(self.raw, formats.as_mut_ptr(), &mut count) };
        check("vaQueryImageFormats", status)?;
        let format = formats
            .iter_mut()
            .take(usize::try_from(count).unwrap_or(0))
            .find(|f| f.fourcc == fourcc)
            .ok_or(Failure::NotOffered("way to send pictures to the card"))?;
        let mut layout = Image::blank();
        let status = unsafe {
            (self.libva.create_image)(
                self.raw,
                format,
                width as c_int,
                height as c_int,
                &mut layout,
            )
        };
        check("vaCreateImage", status)?;
        Ok(MappedImage {
            handle: self.own(layout.id, Kind::Image),
            layout,
        })
    }

    pub fn send_rows<'a>(
        &self,
        image: &MappedImage,
        rows: impl Iterator<Item = &'a [u8]>,
        surface: &Handle,
    ) -> Result<(), Failure> {
        let Image {
            buffer,
            width,
            height,
            size,
            strides: [stride, ..],
            offsets: [offset, ..],
            ..
        } = image.layout;
        self.mapped(buffer, |start| {
            let start = start.cast::<u8>();
            let all = unsafe { std::slice::from_raw_parts_mut(start, size as usize) };
            let targets = all[offset as usize..].chunks_mut(stride as usize);
            for (target, row) in targets.zip(rows) {
                target[..row.len()].copy_from_slice(row);
            }
            Ok(())
        })?;
        let (width, height) = (c_uint::from(width), c_uint::from(height));
        let status = unsafe {
            (self.libva.put_image)(
                self.raw,
                surface.id,
                image.handle.id,
                0,
                0,
                width,
                height,
                0,
                0,
                width,
                height,
            )
        };
        check("vaPutImage", status)
    }

    #[cfg(test)]
    pub fn export(
        &self,
        surface: &Handle,
        flags: u32,
        layout: &mut super::layout::DrmSurface,
    ) -> Result<(), Failure> {
        let memory = surface_attribute::DRM_PRIME.cast_unsigned();
        let status = unsafe {
            (self.libva.export_surface)(
                self.raw,
                surface.id,
                memory,
                flags,
                (&raw mut *layout).cast(),
            )
        };
        check("vaExportSurfaceHandle", status)
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        unsafe { (self.libva.terminate)(self.raw) };
    }
}
