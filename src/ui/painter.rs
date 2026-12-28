use crate::media::picture::{Picture, Plane};
use wgpu::TextureFormat::{R8Unorm, Rg8Unorm};

const UNIFORM_BYTES: u64 = 32;
const ALMOST_NATIVE_SCALE: f32 = 0.02;

#[derive(Clone, Copy, PartialEq)]
struct Layout {
    w: u32,
    h: u32,
    chroma_is_split: bool,
}

impl Layout {
    fn of(p: &Picture) -> Self {
        Layout {
            w: p.w,
            h: p.h,
            chroma_is_split: p.planes.chroma_is_split(),
        }
    }

    fn plane_sizes(self) -> [(u32, u32); 3] {
        let chroma = (self.w.div_ceil(2), self.h.div_ceil(2));
        [(self.w, self.h), chroma, chroma]
    }
}

struct Frame {
    layout: Layout,
    textures: [wgpu::Texture; 3],
    bind_group: wgpu::BindGroup,
}

pub struct Painter {
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    frame: Option<Frame>,
    srgb: bool,
}

impl Painter {
    pub fn new(dev: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bind_layout = bind_layout(dev);
        Painter {
            pipeline: pipeline(dev, &bind_layout, format),
            bind_layout,
            sampler: dev.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform: dev.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: UNIFORM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            frame: None,
            srgb: format.is_srgb(),
        }
    }

    pub fn upload(&mut self, dev: &wgpu::Device, queue: &wgpu::Queue, picture: &Picture) {
        let layout = Layout::of(picture);
        let frame = match self.frame.take() {
            Some(f) if f.layout == layout => f,
            _ => self.allocate(dev, layout),
        };
        for ((texture, plane), size) in frame
            .textures
            .iter()
            .zip(picture.planes.iter())
            .zip(layout.plane_sizes())
        {
            write_plane(queue, texture, plane, size);
        }
        self.frame = Some(frame);
    }

    fn allocate(&self, dev: &wgpu::Device, layout: Layout) -> Frame {
        let [luma, chroma, _] = layout.plane_sizes();
        let textures = if layout.chroma_is_split {
            [
                texture(dev, luma, R8Unorm),
                texture(dev, chroma, R8Unorm),
                texture(dev, chroma, R8Unorm),
            ]
        } else {
            [
                texture(dev, luma, R8Unorm),
                texture(dev, chroma, Rg8Unorm),
                texture(dev, (1, 1), R8Unorm),
            ]
        };
        let views = textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let bind_group = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bind_layout,
            entries: &[
                entry(0, self.uniform.as_entire_binding()),
                entry(1, wgpu::BindingResource::TextureView(&views[0])),
                entry(2, wgpu::BindingResource::TextureView(&views[1])),
                entry(3, wgpu::BindingResource::TextureView(&views[2])),
                entry(4, wgpu::BindingResource::Sampler(&self.sampler)),
            ],
        });
        Frame {
            layout,
            textures,
            bind_group,
        }
    }

    pub fn place(&self, queue: &wgpu::Queue, rect: [f32; 4], (surface_w, surface_h): (f32, f32)) {
        let Some(f) = &self.frame else { return };
        let uniform = [
            rect[0] / surface_w * 2.0 - 1.0,
            1.0 - rect[1] / surface_h * 2.0,
            rect[2] / surface_w * 2.0 - 1.0,
            1.0 - rect[3] / surface_h * 2.0,
            f.layout.w as f32,
            f.layout.h as f32,
            f32::from(f.layout.chroma_is_split),
            f32::from(self.srgb),
        ];
        let bytes: Vec<u8> = uniform.iter().flat_map(|v| v.to_ne_bytes()).collect();
        queue.write_buffer(&self.uniform, 0, &bytes);
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'static>) {
        if let Some(f) = &self.frame {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &f.bind_group, &[]);
            pass.draw(0..4, 0..1);
        }
    }
}

fn bind_layout(dev: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let fragment = wgpu::ShaderStages::FRAGMENT;
    dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, uniform),
            entry(1, fragment, texture),
            entry(2, fragment, texture),
            entry(3, fragment, texture),
            entry(4, fragment, sampler),
        ],
    })
}

fn pipeline(
    dev: &wgpu::Device,
    bind_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = dev.create_shader_module(wgpu::include_wgsl!("painter.wgsl"));
    let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(bind_layout)],
        immediate_size: 0,
    });
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn texture(dev: &wgpu::Device, size: (u32, u32), format: wgpu::TextureFormat) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write_plane(queue: &wgpu::Queue, texture: &wgpu::Texture, plane: &Plane, size: (u32, u32)) {
    if plane.data.len() < plane.stride as usize * size.1 as usize {
        return;
    }
    queue.write_texture(
        texture.as_image_copy(),
        &plane.data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(plane.stride),
            rows_per_image: Some(size.1),
        },
        extent(size),
    );
}

pub fn fit((w, h): (f32, f32), (area_w, area_h): (f32, f32)) -> [f32; 4] {
    if w <= 0.0 || h <= 0.0 {
        return [0.0, 0.0, area_w, area_h];
    }
    let mut scale = (area_w / w).min(area_h / h);
    if (scale - 1.0).abs() < ALMOST_NATIVE_SCALE && w <= area_w && h <= area_h {
        scale = 1.0;
    }
    let (fit_w, fit_h) = ((w * scale).round(), (h * scale).round());
    let x = ((area_w - fit_w) / 2.0).floor();
    let y = ((area_h - fit_h) / 2.0).floor();
    [x, y, x + fit_w, y + fit_h]
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn letterbox() {
        let full_hd = (1920.0, 1080.0);
        assert_eq!(fit(full_hd, (1920.0, 1200.0)), [0.0, 60.0, 1920.0, 1140.0]);
        assert_eq!(fit(full_hd, (960.0, 540.0)), [0.0, 0.0, 960.0, 540.0]);
        assert_eq!(fit((1080.0, 1920.0), full_hd), [656.0, 0.0, 1264.0, 1080.0]);
        assert_eq!(
            fit((1000.0, 1000.0), (1010.0, 1010.0)),
            [5.0, 5.0, 1005.0, 1005.0],
            "exact pixels look better than filling the last few"
        );
    }
}
