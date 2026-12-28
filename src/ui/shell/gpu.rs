use crate::i18n::Msg;
use crate::msg;
use wgpu::{Adapter, Device, DeviceDescriptor, Instance, Limits, Queue, RequestAdapterOptions};

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub picture_format: wgpu::TextureFormat,
}

pub fn instance() -> Instance {
    Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL | wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

pub fn choose(
    instance: &Instance,
    surface: &wgpu::Surface,
) -> Result<(Adapter, Device, Queue), Msg> {
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        compatible_surface: Some(surface),
        ..Default::default()
    }))
    .map_err(|e| {
        msg!(
            "Nenhuma placa de vídeo compatível: {e}",
            "No compatible graphics card: {e}"
        )
    })?;
    let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_limits: Limits {
            max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
            ..Default::default()
        },
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }))
    .map_err(Msg::untranslated)?;
    Ok((adapter, device, queue))
}
