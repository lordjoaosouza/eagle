use super::display::{Display, Handle, MappedImage};
use super::layout::{
    BGRX, BT709, ColorProperties, DRM_XRGB8888, DrmLayer, DrmObject, DrmSurface, FULL_RANGE, Plain,
    Processing, REDUCED_RANGE, RGB32, Rectangle, SurfaceAttribute, buffer, entrypoint, profile,
    surface_attribute,
};
use super::library::Failure;
use crate::platform::imp::encode::{Frame, Source};
use std::collections::VecDeque;
use std::sync::Arc;

const PIXEL_BYTES: usize = 4;
const MOST_IMPORTED: usize = 8;
const OPAQUE_BLACK: u32 = 0xff00_0000;

pub struct Converter {
    display: Arc<Display>,
    context: Handle,
    _config: Handle,
    visible: (u32, u32),
    imported: VecDeque<(u64, Handle)>,
    copied: Option<(MappedImage, Handle)>,
}

fn rectangle((width, height): (u32, u32)) -> Rectangle {
    Rectangle {
        x: 0,
        y: 0,
        width: width as u16,
        height: height as u16,
    }
}

impl Converter {
    pub fn new(
        display: &Arc<Display>,
        visible: (u32, u32),
        coded: (u32, u32),
    ) -> Result<Self, Failure> {
        let config = display.config(profile::NONE, entrypoint::VIDEO_PROCESSING, &[])?;
        Ok(Converter {
            display: display.clone(),
            context: display.context(&config, coded, &[])?,
            _config: config,
            visible,
            imported: VecDeque::new(),
            copied: None,
        })
    }

    pub fn convert(&mut self, frame: &Frame, target: &Handle) -> Result<(), Failure> {
        let source = match frame.source {
            Source::DmaBuf {
                fd,
                number,
                modifier,
            } => self.import(frame, (fd, modifier), number)?,
            Source::Memory(bgrx) => self.copy(frame, bgrx)?,
        };
        let region = rectangle(self.visible);
        let request = Processing {
            source,
            source_region: &region,
            source_standard: BT709,
            target_region: &region,
            background: OPAQUE_BLACK,
            target_standard: BT709,
            source_colors: ColorProperties {
                range: FULL_RANGE,
                ..ColorProperties::blank()
            },
            target_colors: ColorProperties {
                range: REDUCED_RANGE,
                ..ColorProperties::blank()
            },
            ..Processing::blank()
        };
        let request = self
            .display
            .buffer(&self.context, buffer::PROCESSING, &request)?;
        self.display.run(&self.context, target, &[request])
    }

    fn import(
        &mut self,
        frame: &Frame,
        (fd, modifier): (i32, u64),
        number: u64,
    ) -> Result<u32, Failure> {
        if let Some((_, surface)) = self.imported.iter().find(|(known, _)| *known == number) {
            return Ok(surface.id);
        }
        let (width, height) = frame.size;
        let mut layout = DrmSurface {
            fourcc: BGRX,
            width,
            height,
            object_count: 1,
            layer_count: 1,
            ..DrmSurface::blank()
        };
        layout.objects[0] = DrmObject {
            fd,
            size: frame.stride * height,
            modifier,
        };
        layout.layers[0] = DrmLayer {
            format: DRM_XRGB8888,
            planes: 1,
            strides: [frame.stride, 0, 0, 0],
            ..DrmLayer::blank()
        };
        let mut attributes = [
            SurfaceAttribute::integer(surface_attribute::MEMORY_TYPE, surface_attribute::DRM_PRIME),
            SurfaceAttribute::pointer(surface_attribute::EXTERNAL_BUFFER, &mut layout),
        ];
        let surface = self.display.surface(RGB32, frame.size, &mut attributes)?;
        let id = surface.id;
        self.imported.truncate(MOST_IMPORTED - 1);
        self.imported.push_front((number, surface));
        Ok(id)
    }

    fn copy(&mut self, frame: &Frame, bgrx: &[u8]) -> Result<u32, Failure> {
        let (image, surface) = match &mut self.copied {
            Some(copied) => copied,
            none => {
                let format =
                    SurfaceAttribute::integer(surface_attribute::PIXEL_FORMAT, BGRX as i32);
                let image = self.display.image(BGRX, frame.size)?;
                let surface = self.display.surface(RGB32, frame.size, &mut [format])?;
                none.insert((image, surface))
            }
        };
        let width = frame.size.0 as usize * PIXEL_BYTES;
        let rows = bgrx.chunks(frame.stride as usize).map(|row| &row[..width]);
        self.display.send_rows(image, rows, surface)?;
        Ok(surface.id)
    }
}
