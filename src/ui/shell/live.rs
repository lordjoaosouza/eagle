use super::gpu::{self, Gpu};
use super::surface::{Surface, Unavailable};
use super::{Options, View, Wake, Waker};
use crate::i18n::Msg;
#[cfg(target_os = "linux")]
use crate::ui::fit::{self, Fit};
#[cfg(target_os = "macos")]
use crate::ui::glass::{self, Layers};
use crate::ui::{icons, theme};
use egui::{Color32, Theme};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wgpu::{CommandEncoder, LoadOp, RenderPass, StoreOp, SurfaceTexture};
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Icon, Window, WindowAttributes};

const RETRY_A_LOST_SURFACE: Duration = Duration::from_millis(8);
const RETRY_A_HIDDEN_SURFACE: Duration = Duration::from_millis(100);
#[cfg(target_os = "linux")]
const BARS_OF_THE_DESKTOP: f64 = 96.0;

pub struct Live {
    window: Arc<Window>,
    interface: Surface,
    #[cfg(target_os = "macos")]
    picture: Surface,
    #[cfg(target_os = "macos")]
    layers: Layers,
    gpu: Gpu,
    renderer: egui_wgpu::Renderer,
    egui: egui_winit::State,
    #[cfg(target_os = "linux")]
    fit: Fit,
}

impl Live {
    pub fn open(
        event_loop: &ActiveEventLoop,
        options: &Options,
        waker: &Waker,
    ) -> Result<Self, Msg> {
        let window = event_loop
            .create_window(attributes(options))
            .map_err(Msg::untranslated)?;
        let window = Arc::new(window);
        let instance = gpu::instance();
        let size = window.inner_size().into();

        #[cfg(target_os = "macos")]
        let layers = Layers::new(&window)
            .ok_or_else(|| crate::msg!("janela sem AppKit", "a window without AppKit"))?;
        #[cfg(target_os = "macos")]
        let (above, below) = {
            let on = |layer| {
                let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer);
                unsafe { instance.create_surface_unsafe(target) }.map_err(Msg::untranslated)
            };
            (on(layers.interface())?, on(layers.picture())?)
        };
        #[cfg(target_os = "linux")]
        let above = instance
            .create_surface(window.clone())
            .map_err(Msg::untranslated)?;

        let (adapter, device, queue) = gpu::choose(&instance, &above)?;
        let interface = Surface::new(above, &adapter, &device, size)?;
        #[cfg(target_os = "macos")]
        let interface = interface.let_through(&adapter, &device);
        #[cfg(target_os = "macos")]
        let picture = Surface::new(below, &adapter, &device, size)?;
        #[cfg(target_os = "macos")]
        let picture_format = picture.format();
        #[cfg(target_os = "linux")]
        let picture_format = interface.format();

        let renderer = egui_wgpu::Renderer::new(&device, interface.format(), Default::default());
        let egui = start_egui(&window, &device, waker);
        Ok(Live {
            window,
            interface,
            #[cfg(target_os = "macos")]
            picture,
            #[cfg(target_os = "macos")]
            layers,
            gpu: Gpu {
                device,
                queue,
                picture_format,
            },
            renderer,
            egui,
            #[cfg(target_os = "linux")]
            fit: Fit::default(),
        })
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn show(&self) {
        self.window.set_visible(true);
        self.window.focus_window();
        self.window.request_redraw();
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub fn refresh_theme(&self) {
        theme::refresh(self.egui.egui_ctx());
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        #[cfg(target_os = "macos")]
        {
            self.layers.resize(&self.window);
            self.picture.resize(&self.gpu.device, width, height);
        }
        self.interface.resize(&self.gpu.device, width, height);
    }

    pub fn pass_event(&mut self, view: &mut impl View, event: &WindowEvent) {
        let ctx = self.egui.egui_ctx().clone();
        if view.handle_event(event, &self.window, &ctx)
            || self.egui.on_window_event(&self.window, event).repaint
        {
            self.window.request_redraw();
        }
    }

    pub fn draw(&mut self, view: &mut impl View, event_loop: &ActiveEventLoop) -> Option<Instant> {
        let ctx = self.egui.egui_ctx().clone();
        let input = self.egui.take_egui_input(&self.window);
        let out = ctx.run_ui(input, |ui| view.ui(ui, &self.window));
        #[cfg(target_os = "linux")]
        if let Some(height) = view.content_height() {
            self.fit(height.into());
        }
        let mut platform = out.platform_output;
        if view.owns_cursor() {
            platform.cursor_icon = egui::CursorIcon::Default;
        }
        self.egui.handle_platform_output(&self.window, platform);
        view.update_cursor(event_loop, &self.window);
        #[cfg(target_os = "macos")]
        self.layers.show_panes(&glass::take_asked(&ctx));

        let delays = out.viewport_output.values().map(|v| v.repaint_delay);
        let repaint_at = Instant::now().checked_add(delays.min().unwrap_or(Duration::MAX));
        self.update_textures(&out.textures_delta);
        let frame = match self.interface.next_frame(&self.gpu.device) {
            Ok(frame) => frame,
            Err(unavailable) => {
                self.free_textures(out.textures_delta);
                let soon = Instant::now()
                    + match unavailable {
                        Unavailable::TryAgain => RETRY_A_LOST_SURFACE,
                        Unavailable::NotNow => RETRY_A_HIDDEN_SURFACE,
                    };
                return Some(repaint_at.map_or(soon, |t| t.min(soon)));
            }
        };
        let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
        let dark = ctx.theme() == Theme::Dark;
        self.paint(view, &frame, &shapes, out.pixels_per_point, dark);
        self.window.pre_present_notify();
        self.gpu.queue.present(frame);
        self.free_textures(out.textures_delta);
        repaint_at
    }

    #[cfg(target_os = "linux")]
    fn fit(&mut self, content: f64) {
        let now: LogicalSize<f64> = self
            .window
            .inner_size()
            .to_logical(self.window.scale_factor());
        let needed = content.ceil().min(tallest(&self.window));
        let Some(height) = self.fit.new_height(now.height, needed) else {
            return;
        };
        let smallest = LogicalSize::new(fit::WIDTH, needed);
        self.window.set_min_inner_size(Some(smallest));
        let size = LogicalSize::new(now.width.max(fit::WIDTH), height);
        if let Some(size) = self.window.request_inner_size(size) {
            self.resize(size.width, size.height);
        }
        self.window.request_redraw();
    }

    fn update_textures(&mut self, delta: &egui::TexturesDelta) {
        let Gpu { device, queue, .. } = &self.gpu;
        for (id, changes) in &delta.set {
            for change in changes {
                self.renderer.update_texture(device, queue, *id, change);
            }
        }
    }

    fn free_textures(&mut self, mut delta: egui::TexturesDelta) {
        for id in &delta.free {
            self.renderer.free_texture(id);
        }
        delta.clear();
    }

    fn paint(
        &mut self,
        view: &mut impl View,
        frame: &SurfaceTexture,
        shapes: &[egui::ClippedPrimitive],
        pixels_per_point: f32,
        dark: bool,
    ) {
        let (width, height) = self.interface.size();
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point,
        };
        let has_one_layer = cfg!(target_os = "linux");
        if has_one_layer && view.prepare_picture(&self.gpu, (width, height)) {
            self.window.request_redraw();
        }
        let Gpu { device, queue, .. } = &self.gpu;
        let mut encoder = device.create_command_encoder(&Default::default());
        self.renderer
            .update_buffers(device, queue, &mut encoder, shapes, &screen);
        let background = if has_one_layer {
            solid(view.background(dark))
        } else {
            wgpu::Color::TRANSPARENT
        };
        let mut pass = begin_pass(&mut encoder, frame, background);
        if has_one_layer {
            view.paint_picture(&mut pass);
        }
        self.renderer.render(&mut pass, shapes, &screen);
        drop(pass);
        queue.submit([encoder.finish()]);
    }

    #[cfg(target_os = "macos")]
    pub fn draw_picture(&mut self, view: &mut impl View) -> Result<(), Unavailable> {
        if view.prepare_picture(&self.gpu, self.picture.size()) {
            self.window.request_redraw();
        }
        let frame = match self.picture.next_frame(&self.gpu.device) {
            Ok(frame) => frame,
            Err(Unavailable::NotNow) => return Ok(()),
            Err(again) => return Err(again),
        };
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let mut pass = begin_pass(&mut encoder, &frame, solid(view.background(true)));
        view.paint_picture(&mut pass);
        drop(pass);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn tallest(window: &Window) -> f64 {
    let height = match window.current_monitor() {
        Some(monitor) => Some(monitor.size().height),
        None => window.available_monitors().map(|m| m.size().height).min(),
    };
    height.filter(|h| *h > 0).map_or(f64::INFINITY, |h| {
        f64::from(h) / window.scale_factor() - BARS_OF_THE_DESKTOP
    })
}

fn attributes(options: &Options) -> WindowAttributes {
    let logical = |(w, h): (f64, f64)| LogicalSize::new(w, h);
    let icon = icons::decode(icons::APP).and_then(|p| Icon::from_rgba(p.rgba, p.w, p.h).ok());
    let attributes = Window::default_attributes()
        .with_title(&options.title)
        .with_inner_size(logical(options.size))
        .with_min_inner_size(logical(options.smallest))
        .with_window_icon(icon)
        .with_visible(false);
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::WindowAttributesExtWayland;
        use winit::window::Theme::{Dark, Light};
        let theme = crate::platform::prefers_dark().map(|dark| if dark { Dark } else { Light });
        attributes.with_name("eagle", "eagle").with_theme(theme)
    }
    #[cfg(target_os = "macos")]
    attributes
}

fn start_egui(window: &Window, device: &wgpu::Device, waker: &Waker) -> egui_winit::State {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let waker = Mutex::new(waker.clone());
    ctx.set_request_repaint_callback(move |request| {
        if request.delay.is_zero() {
            let _ = waker.lock().unwrap().send_event(Wake::Interface);
        }
    });
    egui_winit::State::new(
        ctx,
        egui::ViewportId::ROOT,
        window,
        Some(window.scale_factor() as f32),
        window.theme(),
        Some(device.limits().max_texture_dimension_2d as usize),
    )
}

fn solid(color: Color32) -> wgpu::Color {
    let [r, g, b, _] = color.to_array().map(|v| f64::from(v) / 255.0);
    wgpu::Color { r, g, b, a: 1.0 }
}

fn begin_pass(
    encoder: &mut CommandEncoder,
    frame: &SurfaceTexture,
    background: wgpu::Color,
) -> RenderPass<'static> {
    let view = frame.texture.create_view(&Default::default());
    encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: LoadOp::Clear(background),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
        .forget_lifetime()
}
