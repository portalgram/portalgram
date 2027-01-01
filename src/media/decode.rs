use image::{ImageDecoder, ImageReader, RgbaImage};
use std::io::Cursor;

pub const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_PIXELS: u64 = 40 * 1024 * 1024;

pub fn photo(bytes: &[u8]) -> Result<RgbaImage, String> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err("The image exceeds the supported size.".into());
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Cannot identify the image format.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| "Cannot decode this image.")?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("The image resolution exceeds the supported size.".into());
    }
    let orientation = decoder
        .orientation()
        .map_err(|_| "Invalid image orientation.")?;
    let mut image = image::DynamicImage::from_decoder(decoder)
        .map_err(|_| "The image data is incomplete or damaged.")?;
    image.apply_orientation(orientation);
    let mut pixels = image.into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_source_jpeg_and_preserves_dimensions() {
        let source = image::RgbImage::from_pixel(73, 41, image::Rgb([220, 30, 10]));
        let mut bytes = Cursor::new(Vec::new());
        source
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        let decoded = photo(bytes.get_ref()).unwrap();
        assert_eq!(decoded.dimensions(), (73, 41));
        let pixel = decoded.get_pixel(20, 20);
        assert!(pixel[2] > 210 && pixel[0] < 20 && pixel[3] == 255);
    }

    #[test]
    fn rejects_damaged_and_oversized_images() {
        assert!(photo(b"not an image").is_err());
        assert!(photo(&vec![0; MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn transparent_png_keeps_straight_alpha_for_gpui() {
        let source = image::RgbaImage::from_pixel(2, 2, image::Rgba([200, 80, 20, 128]));
        let mut bytes = Cursor::new(Vec::new());
        source
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let decoded = photo(bytes.get_ref()).unwrap();
        assert_eq!(decoded.get_pixel(0, 0).0, [20, 80, 200, 128]);
    }
}
