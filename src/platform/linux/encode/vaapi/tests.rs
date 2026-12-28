use super::display::{Display, Handle, render_nodes};
use super::layout::{BGRX, DrmSurface, Plain, RGB32, SurfaceAttribute, surface_attribute};
use super::*;
use crate::i18n::Msg;
use crate::media::annexb::nal_units;
use crate::media::picture::{Picture as Decoded, Plane, Planes};
use crate::platform::imp::decode::Decoder;
use crate::platform::imp::encode::Source;
use crate::proto::CursorShape;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const FPS: u32 = 60;
const PADDING: u32 = 64;

struct Packet {
    is_key: bool,
    size: (u32, u32),
    data: Vec<u8>,
}

struct Collect {
    bitrate: AtomicU32,
    packets: Mutex<Vec<Packet>>,
}

impl Collect {
    fn at(bitrate: u32) -> Arc<Self> {
        Arc::new(Collect {
            bitrate: bitrate.into(),
            packets: Mutex::default(),
        })
    }

    fn take(&self) -> Vec<Packet> {
        std::mem::take(&mut self.packets.lock().unwrap())
    }
}

impl Sink for Collect {
    fn has_room(&self) -> bool {
        true
    }
    fn bitrate(&self) -> u32 {
        self.bitrate.load(Relaxed)
    }
    fn packet(&self, _: Codec, is_key: bool, size: (u32, u32), data: Vec<u8>) {
        let packet = Packet { is_key, size, data };
        self.packets.lock().unwrap().push(packet);
    }
    fn cursor(&self, _: Option<CursorShape>) {}
    fn notice(&self, _: Msg) {}
}

struct Scene {
    size: (u32, u32),
    stride: u32,
}

impl Scene {
    fn new(size: (u32, u32)) -> Self {
        Scene {
            size,
            stride: size.0 * 4 + PADDING,
        }
    }

    fn rgb(&self, x: u32, y: u32, step: u32) -> [u8; 3] {
        let (width, height) = self.size;
        let box_at = (step * 8) % (width - 64);
        if (box_at..box_at + 64).contains(&x) && (32..96).contains(&y) {
            return [230, 40, 40];
        }
        let bars = [[255, 255, 255], [20, 160, 60], [30, 60, 220], [0, 0, 0]];
        if y < height / 2 {
            bars[(x * 4 / width) as usize]
        } else {
            let shade = (x * 255 / width) as u8;
            [shade, shade, 255 - shade]
        }
    }

    fn draw(&self, step: u32) -> Vec<u8> {
        let (width, height) = self.size;
        let mut bgrx = vec![0; (self.stride * height) as usize];
        for (y, row) in bgrx.chunks_mut(self.stride as usize).enumerate() {
            for (x, pixel) in row[..width as usize * 4].chunks_mut(4).enumerate() {
                let [r, g, b] = self.rgb(x as u32, y as u32, step);
                pixel.copy_from_slice(&[b, g, r, 0]);
            }
        }
        bgrx
    }

    fn frame<'a>(&self, source: Source<'a>) -> Frame<'a> {
        Frame {
            size: self.size,
            stride: self.stride,
            source,
        }
    }

    fn worst_error(&self, step: u32, decoded: &Decoded) -> f32 {
        let (width, height) = (decoded.w / 8, decoded.h / 8);
        let mut worst = 0.0f32;
        for (column, row) in (0..width).flat_map(|x| (0..height).map(move |y| (x, y))) {
            let (x, y) = (column * 8 + 4, row * 8 + 4);
            let wanted = self.rgb(x, y, step);
            let neighbors = [
                (x - 4, y - 4),
                (x + 3, y - 4),
                (x - 4, y + 3),
                (x + 3, y + 3),
            ];
            let differs = |(nx, ny): (u32, u32)| {
                let near = self.rgb(nx, ny, step);
                near.iter().zip(wanted).any(|(a, b)| a.abs_diff(b) > 4)
            };
            if neighbors.into_iter().any(differs) {
                continue;
            }
            let shown = rgb_at(decoded, x as usize, y as usize);
            for (shown, wanted) in shown.into_iter().zip(wanted) {
                worst = worst.max((shown - f32::from(wanted)).abs());
            }
        }
        worst
    }
}

fn rgb_at(picture: &Decoded, x: usize, y: usize) -> [f32; 3] {
    let Planes::I420 { y: luma, u, v } = &picture.planes;
    let sample =
        |plane: &Plane, x: usize, y: usize| f32::from(plane.data[y * plane.stride as usize + x]);
    let luma = (sample(luma, x, y) - 16.0) * 255.0 / 219.0;
    let u = (sample(u, x / 2, y / 2) - 128.0) * 255.0 / 224.0;
    let v = (sample(v, x / 2, y / 2) - 128.0) * 255.0 / 224.0;
    [
        luma + 1.5748 * v,
        luma - 0.1873 * u - 0.4681 * v,
        luma + 1.8556 * u,
    ]
    .map(|c| c.clamp(0.0, 255.0))
}

struct Shared {
    surface: Handle,
    fd: i32,
    stride: u32,
    modifier: u64,
}

fn share(display: &Arc<Display>, size: (u32, u32)) -> Shared {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Modifiers {
        count: u32,
        list: *const u64,
    }
    const MODIFIERS: u32 = 9;
    const COMPOSED: u32 = 8;
    const LINEAR: u64 = 0;
    let mut linear_only = Modifiers {
        count: 1,
        list: &LINEAR,
    };
    let mut attributes = [
        SurfaceAttribute::integer(surface_attribute::PIXEL_FORMAT, BGRX as i32),
        SurfaceAttribute::pointer(MODIFIERS, &mut linear_only),
    ];
    let surface = display.surface(RGB32, size, &mut attributes).unwrap();
    let mut layout = DrmSurface::blank();
    let exported = display.export(&surface, COMPOSED, &mut layout);
    exported.unwrap();
    Shared {
        surface,
        fd: layout.objects[0].fd,
        stride: layout.layers[0].strides[0],
        modifier: layout.objects[0].modifier,
    }
}

fn check_every_picture(codec: Codec, size: (u32, u32), uses_dmabuf: bool) {
    const STEPS: u32 = 30;
    let label = format!("{codec:?} {size:?} dmabuf={uses_dmabuf}");
    let sink = Collect::at(40_000_000);
    let mut encoder = HardwareEncoder::new(codec, size, FPS, sink.clone()).expect(&label);
    let mut decoder = Decoder::new(codec).unwrap();
    let mut scene = Scene::new(size);
    let display = Display::open(&render_nodes()[0]).unwrap();
    let shared: Vec<Shared> = (0..3 * u32::from(uses_dmabuf))
        .map(|_| share(&display, size))
        .collect();
    if let Some(first) = shared.first() {
        assert_eq!(first.modifier, 0, "{label}: linear");
        scene.stride = first.stride;
    }
    let image = display.image(BGRX, size).unwrap();
    let mut worst = 0.0f32;
    for step in 0..STEPS {
        let bgrx = scene.draw(step);
        let source = if uses_dmabuf {
            let number = step as usize % shared.len();
            let shared = &shared[number];
            let row = size.0 as usize * 4;
            let rows = bgrx.chunks(scene.stride as usize).map(|r| &r[..row]);
            display.send_rows(&image, rows, &shared.surface).unwrap();
            display.wait(&shared.surface).unwrap();
            Source::DmaBuf {
                fd: shared.fd,
                number: number as u64 + 1,
                modifier: shared.modifier,
            }
        } else {
            Source::Memory(&bgrx)
        };
        assert!(encoder.encode(&scene.frame(source), step == 25), "{label}");
        let packets = sink.take();
        assert_eq!(packets.len(), 1, "{label}: one packet per picture");
        let packet = &packets[0];
        assert_eq!(packet.is_key, step == 0 || step == 25, "{label}");
        assert_eq!(packet.size, even(size), "{label}");
        let decoded = decoder.decode(&packet.data).expect(&label);
        let decoded = decoded.expect("the picture comes out at once");
        assert_eq!((decoded.w, decoded.h), even(size), "{label}");
        worst = worst.max(scene.worst_error(step, &decoded));
    }
    println!("{label}: worst error {worst:.1}");
    assert!(worst < 10.0, "{label}: {worst}");
}

macro_rules! pictures_come_back_as_they_were {
    ($($name:ident: $size:expr;)*) => {
        $(mod $name {
            use super::*;

            #[test]
            #[ignore = "needs a graphics card"]
            fn in_h264() {
                check_every_picture(Codec::H264, $size, false);
                check_every_picture(Codec::H264, $size, true);
            }

            #[test]
            #[ignore = "needs a graphics card"]
            fn in_hevc() {
                check_every_picture(Codec::Hevc, $size, false);
                check_every_picture(Codec::Hevc, $size, true);
            }
        })*
    };
}

pictures_come_back_as_they_were! {
    full_hd: (1920, 1080);
    odd: (1281, 803);
    small: (642, 362);
    quad_hd: (2560, 1440);
    four_k: (3840, 2160);
}

fn unit_kinds(codec: Codec, data: &[u8]) -> Vec<u8> {
    nal_units(data)
        .map(|unit| match codec {
            Codec::H264 => unit[0] & 0x1f,
            Codec::Hevc => unit[0] >> 1,
        })
        .collect()
}

#[test]
#[ignore = "needs a graphics card"]
fn key_pictures_bring_their_parameters() {
    for (codec, wanted) in [
        (Codec::H264, &[7, 8, 5][..]),
        (Codec::Hevc, &[32, 33, 34, 20]),
    ] {
        let size = (1280, 800);
        let sink = Collect::at(8_000_000);
        let mut encoder = HardwareEncoder::new(codec, size, FPS, sink.clone()).unwrap();
        let scene = Scene::new(size);
        for step in 0..12 {
            let bgrx = scene.draw(step);
            let frame = scene.frame(Source::Memory(&bgrx));
            assert!(encoder.encode(&frame, step == 5 || step == 6));
        }
        for (step, packet) in sink.take().iter().enumerate() {
            let is_key = [0, 5, 6].contains(&step);
            assert_eq!(packet.is_key, is_key);
            let kinds = unit_kinds(codec, &packet.data);
            let kinds: Vec<u8> = kinds.into_iter().filter(|k| *k != 9 && *k != 35).collect();
            assert_eq!(
                kinds,
                if is_key { wanted } else { &[1] },
                "{codec:?} {step}"
            );
        }
    }
}

fn film_in_a_window(scene: &Scene, step: u32) -> Vec<u8> {
    const WINDOW: (usize, usize) = (960, 540);
    const STRONGEST: u8 = 32;
    let mut state = step + 1;
    let mut bgrx = scene.draw(step);
    for row in bgrx.chunks_mut(scene.stride as usize).take(WINDOW.1) {
        for channel in &mut row[..WINDOW.0 * 4] {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *channel = channel.saturating_add((state >> 24) as u8 % STRONGEST);
        }
    }
    bgrx
}

fn check_the_bitrate_changes(codec: Codec) {
    const SECONDS_EACH: u32 = 2;
    let sink = Collect::at(6_000_000);
    let scene = Scene::new((1920, 1080));
    let mut encoder = HardwareEncoder::new(codec, scene.size, FPS, sink.clone()).unwrap();
    let mut decoder = Decoder::new(codec).unwrap();
    let pictures: Vec<_> = (0..12).map(|step| film_in_a_window(&scene, step)).collect();
    for (turn, bitrate) in [6_000_000, 30_000_000, 60_000_000, 12_000_000]
        .into_iter()
        .enumerate()
    {
        sink.bitrate.store(bitrate, Relaxed);
        for step in 0..FPS * SECONDS_EACH {
            let bgrx = &pictures[step as usize % pictures.len()];
            assert!(encoder.encode(&scene.frame(Source::Memory(bgrx)), false));
        }
        let packets = sink.take();
        let keys = packets.iter().filter(|p| p.is_key).count();
        assert_eq!(keys, usize::from(turn == 0), "{codec:?}");
        for packet in &packets {
            assert!(decoder.decode(&packet.data).unwrap().is_some());
        }
        let settled = &packets[FPS as usize..];
        let bytes: usize = settled.iter().map(|p| p.data.len()).sum();
        let measured = bytes as f64 * 8.0 * f64::from(FPS) / settled.len() as f64;
        println!("{codec:?}: asked {bitrate}, got {measured:.0}");
        let share = measured / f64::from(bitrate);
        assert!((0.7..1.2).contains(&share), "{codec:?}: {share}");
    }
}

#[test]
#[ignore = "needs a graphics card"]
fn the_bitrate_changes_without_a_new_key_picture_in_h264() {
    check_the_bitrate_changes(Codec::H264);
}

#[test]
#[ignore = "needs a graphics card"]
fn the_bitrate_changes_without_a_new_key_picture_in_hevc() {
    check_the_bitrate_changes(Codec::Hevc);
}

#[test]
#[ignore = "needs a graphics card"]
fn a_still_screen_costs_almost_nothing() {
    for codec in [Codec::H264, Codec::Hevc] {
        let size = (1920, 1080);
        let sink = Collect::at(12_000_000);
        let mut encoder = HardwareEncoder::new(codec, size, FPS, sink.clone()).unwrap();
        let scene = Scene::new(size);
        let bgrx = scene.draw(0);
        for _ in 0..60 {
            assert!(encoder.encode(&scene.frame(Source::Memory(&bgrx)), false));
        }
        let sizes: Vec<usize> = sink.take().iter().map(|p| p.data.len()).collect();
        println!("{codec:?}: {sizes:?}");
        assert!(sizes[50..].iter().all(|size| *size < 2_000), "{codec:?}");
    }
}

#[test]
#[ignore = "needs a graphics card"]
fn sizes_the_card_cannot_encode_are_refused() {
    for size in [(64, 64), (20_000, 20_000)] {
        let sink = Collect::at(1_000_000);
        assert!(HardwareEncoder::new(Codec::Hevc, size, FPS, sink).is_none());
    }
}

#[test]
#[ignore = "needs a graphics card"]
fn colors_stay_exact() {
    const LARGEST_ROUNDING: f32 = 2.0;
    let size = (640, 480);
    let scene = Scene::new(size);
    for codec in [Codec::H264, Codec::Hevc] {
        for color in [
            [255, 255, 255],
            [0, 0, 0],
            [128, 128, 128],
            [20, 160, 60],
            [30, 60, 220],
            [230, 40, 40],
        ] {
            let sink = Collect::at(20_000_000);
            let mut encoder = HardwareEncoder::new(codec, size, FPS, sink.clone()).unwrap();
            let [r, g, b] = color;
            let bgrx = [b, g, r, 0].repeat((scene.stride / 4 * size.1) as usize);
            assert!(encoder.encode(&scene.frame(Source::Memory(&bgrx)), false));
            let mut decoder = Decoder::new(codec).unwrap();
            let shown = decoder.decode(&sink.take()[0].data).unwrap().unwrap();
            let shown = rgb_at(&shown, 300, 300);
            for (shown, wanted) in shown.into_iter().zip(color) {
                let error = (shown - f32::from(wanted)).abs();
                assert!(error < LARGEST_ROUNDING, "{codec:?} {color:?}: {shown:?}");
            }
        }
    }
}
