use crate::i18n::Msg;
use crate::msg;
use wgpu::PresentMode::{Fifo, Immediate, Mailbox};
use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};
use wgpu::{Adapter, CurrentSurfaceTexture, Device, SurfaceConfiguration, SurfaceTexture};

const FRAMES_IN_ADVANCE: u32 = if cfg!(target_os = "macos") { 2 } else { 1 };

pub enum Unavailable {
    TryAgain,
    NotNow,
}

pub struct Surface {
    surface: wgpu::Surface<'static>,
    config: SurfaceConfiguration,
}

impl Surface {
    pub fn new(
        surface: wgpu::Surface<'static>,
        adapter: &Adapter,
        device: &Device,
        (width, height): (u32, u32),
    ) -> Result<Self, Msg> {
        let mut config = surface
            .get_default_config(adapter, width.max(1), height.max(1))
            .ok_or_else(|| {
                msg!(
                    "janela sem suporte a vídeo",
                    "this window cannot show video"
                )
            })?;
        let can = surface.get_capabilities(adapter);
        if let Some(format) = can
            .formats
            .iter()
            .find(|f| matches!(f, Bgra8Unorm | Rgba8Unorm))
        {
            config.format = *format;
        }
        config.present_mode = [Mailbox, Immediate]
            .into_iter()
            .find(|m| can.present_modes.contains(m))
            .unwrap_or(Fifo);
        config.desired_maximum_frame_latency = FRAMES_IN_ADVANCE;
        surface.configure(device, &config);
        Ok(Surface { surface, config })
    }

    #[cfg(target_os = "macos")]
    pub fn let_through(mut self, adapter: &Adapter, device: &Device) -> Self {
        use wgpu::CompositeAlphaMode::{PostMultiplied, PreMultiplied};

        let modes = self.surface.get_capabilities(adapter).alpha_modes;
        let translucent = [PreMultiplied, PostMultiplied]
            .into_iter()
            .find(|m| modes.contains(m));
        if let Some(mode) = translucent {
            self.config.alpha_mode = mode;
            self.surface.configure(device, &self.config);
        }
        self
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        (self.config.width, self.config.height) = (width, height);
        self.surface.configure(device, &self.config);
    }

    pub fn next_frame(&self, device: &Device) -> Result<SurfaceTexture, Unavailable> {
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) => return Ok(frame),
            CurrentSurfaceTexture::Suboptimal(frame) => drop(frame),
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {}
            _ => return Err(Unavailable::NotNow),
        }
        self.surface.configure(device, &self.config);
        Err(Unavailable::TryAgain)
    }
}
