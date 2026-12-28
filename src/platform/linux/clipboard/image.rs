use arboard::ImageData;
use png::{BitDepth, ColorType, Compression, Decoder, Encoder, Transformations};
use std::io::Cursor;

const LARGEST_IMAGE: usize = 512 << 20;

pub fn to_png(image: &ImageData) -> Option<Vec<u8>> {
    let mut png = vec![];
    let mut encoder = Encoder::new(&mut png, image.width as u32, image.height as u32);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&image.bytes)
        .ok()?;
    Some(png)
}

pub fn from_png(png: &[u8]) -> Option<ImageData<'static>> {
    let mut decoder = Decoder::new(Cursor::new(png));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let size = reader.output_buffer_size().filter(|s| *s < LARGEST_IMAGE)?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        ColorType::Rgba => pixels,
        ColorType::GrayscaleAlpha => {
            let pairs = pixels.as_chunks::<2>().0;
            pairs.iter().flat_map(|[v, a]| [*v, *v, *v, *a]).collect()
        }
        _ => return None,
    };
    Some(ImageData {
        width: frame.width as usize,
        height: frame.height as usize,
        bytes: rgba.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_travel_as_png() {
        let image = ImageData {
            width: 2,
            height: 1,
            bytes: vec![1, 2, 3, 255, 4, 5, 6, 0].into(),
        };
        let back = from_png(&to_png(&image).unwrap()).unwrap();
        assert_eq!((back.width, back.height), (2, 1));
        assert_eq!(back.bytes, image.bytes);
        assert!(from_png(b"not a png").is_none());
    }

    #[test]
    fn gray_images_become_rgba() {
        let mut png = vec![];
        let mut encoder = Encoder::new(&mut png, 2, 1);
        encoder.set_color(ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[7, 9]).unwrap();
        writer.finish().unwrap();
        let image = from_png(&png).unwrap();
        assert_eq!(*image.bytes, [7, 7, 7, 255, 9, 9, 9, 255]);
    }
}
