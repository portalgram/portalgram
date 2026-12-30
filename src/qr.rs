use gpui::RenderImage;

pub fn decode(frame: &str) -> Option<RenderImage> {
    if frame.len() > 2_000_000 || frame.len() % 2 != 0 {
        return None;
    }
    let bytes = frame
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let digit = |b: u8| char::from(b).to_digit(16).map(|n| n as u8);
            Some((digit(pair[0])? << 4) | digit(pair[1])?)
        })
        .collect::<Option<Vec<_>>>()?;
    let header = bytes.get(..24)?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n") || &header[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(header[16..20].try_into().ok()?);
    if header[16..20] != header[20..24] || !(204..=1024).contains(&width) {
        return None;
    }
    let mut buffer = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let logo = image::load_from_memory(include_bytes!("../assets/icons/qr_logo.png"))
        .ok()?
        .into_rgba8();
    let size = (width * 44 / 204).max(1);
    let logo = image::imageops::resize(&logo, size, size, image::imageops::FilterType::Lanczos3);
    image::imageops::overlay(
        &mut buffer,
        &logo,
        i64::from((width - size) / 2),
        i64::from((width - size) / 2),
    );
    for pixel in buffer.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(RenderImage::new([image::Frame::new(buffer)]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_wrong_dimensions_and_malformed_input() {
        assert!(super::decode("123").is_none());
        assert!(super::decode("zz").is_none());
        assert!(super::decode("89504e470d0a1a0a0000000d49484452000000cc00000001").is_none());
    }
}
