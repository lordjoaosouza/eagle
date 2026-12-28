use super::appkit::has_glass;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions,
    NSGlassEffectView, NSGlassEffectViewStyle, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CAAutoresizingMask, CAMetalLayer};
use std::collections::BTreeMap;
use std::ffi::c_void;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pane {
    pub rect: egui::Rect,
    pub radius: f32,
}

type Asked = Vec<(&'static str, Pane)>;

pub fn ask(ctx: &egui::Context, id: &'static str, pane: Pane) {
    let place = egui::Id::unique("panes");
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Asked>(place).push((id, pane)));
}

pub fn take_asked(ctx: &egui::Context) -> Asked {
    let place = egui::Id::unique("panes");
    ctx.data_mut(|d| d.remove_temp(place).unwrap_or_default())
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "EagleUntouchableView"]
    #[ivars = ()]
    struct UntouchableView;

    impl UntouchableView {
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> Option<Retained<NSView>> {
            None
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl UntouchableView {
    fn covering(host: &NSView, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let v: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: host.bounds()] };
        v.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        host.addSubview(&v);
        v
    }
}

pub struct Layers {
    picture: Retained<CAMetalLayer>,
    interface: Retained<CAMetalLayer>,
    between: Retained<UntouchableView>,
    panes: BTreeMap<&'static str, (Retained<NSView>, Pane)>,
}

impl Layers {
    pub fn new(window: &Window) -> Option<Layers> {
        let mtm = MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let host: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        let scale = window.scale_factor();
        let picture = metal_layer(scale, true);
        picture.setAutoresizingMask(
            CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable,
        );
        let interface = metal_layer(scale, false);
        let show = |layer: &CAMetalLayer| {
            let v = UntouchableView::covering(host, mtm);
            v.setLayer(Some(layer));
            v.setWantsLayer(true);
        };
        show(&picture);
        let between = UntouchableView::covering(host, mtm);
        let dark = unsafe { NSAppearanceNameDarkAqua };
        between.setAppearance(NSAppearance::appearanceNamed(dark).as_deref());
        show(&interface);
        Some(Layers {
            picture,
            interface,
            between,
            panes: BTreeMap::new(),
        })
    }

    pub fn picture(&self) -> *mut c_void {
        Retained::as_ptr(&self.picture).cast_mut().cast()
    }

    pub fn interface(&self) -> *mut c_void {
        Retained::as_ptr(&self.interface).cast_mut().cast()
    }

    pub fn resize(&self, window: &Window) {
        let size = window.inner_size();
        for layer in [&self.picture, &self.interface] {
            layer.setContentsScale(window.scale_factor());
            layer.setDrawableSize(CGSize {
                width: size.width.into(),
                height: size.height.into(),
            });
        }
    }

    pub fn show_panes(&mut self, wanted: &[(&'static str, Pane)]) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        self.panes.retain(|id, (view, _)| {
            let keep = wanted.iter().any(|(w, _)| w == id);
            if !keep {
                view.removeFromSuperview();
            }
            keep
        });
        for (id, pane) in wanted {
            let known = self.panes.get(id);
            if known.is_some_and(|(_, shown)| shown == pane) {
                continue;
            }
            let view = known.map_or_else(
                || {
                    let v = translucent_view(mtm);
                    self.between.addSubview(&v);
                    v
                },
                |(view, _)| view.clone(),
            );
            place(&view, pane);
            self.panes.insert(id, (view, *pane));
        }
    }
}

fn metal_layer(scale: f64, opaque: bool) -> Retained<CAMetalLayer> {
    let layer = CAMetalLayer::new();
    layer.setContentsScale(scale);
    layer.setOpaque(opaque);
    layer
}

fn translucent_view(mtm: MainThreadMarker) -> Retained<NSView> {
    if has_glass() {
        let glass = NSGlassEffectView::new(mtm);
        glass.setStyle(NSGlassEffectViewStyle::Regular);
        return Retained::into_super(glass);
    }
    let v = NSVisualEffectView::new(mtm);
    v.setMaterial(NSVisualEffectMaterial::HUDWindow);
    v.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
    v.setState(NSVisualEffectState::FollowsWindowActiveState);
    v.setWantsLayer(true);
    Retained::into_super(v)
}

fn place(view: &NSView, pane: &Pane) {
    let (min, size) = (pane.rect.min, pane.rect.size());
    view.setFrame(NSRect::new(
        NSPoint::new(min.x.into(), min.y.into()),
        NSSize::new(size.x.into(), size.y.into()),
    ));
    let radius = f64::from(pane.radius);
    if has_glass()
        && let Some(glass) = view.downcast_ref::<NSGlassEffectView>()
    {
        glass.setCornerRadius(radius);
    } else if let Some(layer) = view.layer() {
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true);
    }
}
