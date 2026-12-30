use gpui::{Img, RenderImage, img, prelude::*, px};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

#[derive(Clone)]
pub struct Raster {
    original: Arc<image::RgbaImage>,
    rendered: Arc<RefCell<BTreeMap<(u32, u32), Arc<RenderImage>>>>,
}

impl Raster {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let pixels = image::load_from_memory(bytes).ok()?.into_rgba8();
        if pixels.width() > 4096 || pixels.height() > 4096 {
            return None;
        }
        Some(Self {
            original: Arc::new(pixels),
            rendered: Arc::new(RefCell::new(BTreeMap::new())),
        })
    }

    pub fn render(&self, width: f32, height: f32, scale: f32) -> Img {
        let key = (
            (width * scale).round().max(1.) as u32,
            (height * scale).round().max(1.) as u32,
        );
        let mut rendered = self.rendered.borrow_mut();
        let image = rendered
            .entry(key)
            .or_insert_with(|| {
                let mut pixels = resize(&self.original, key.0, key.1);
                for pixel in pixels.pixels_mut() {
                    pixel.0.swap(0, 2);
                }
                Arc::new(RenderImage::new([image::Frame::new(pixels)]))
            })
            .clone();
        img(image).w(px(width)).h(px(height))
    }
}

pub fn resize(original: &image::RgbaImage, width: u32, height: u32) -> image::RgbaImage {
    if original.dimensions() == (width, height) {
        return original.clone();
    }
    let premultiplied =
        image::Rgba32FImage::from_fn(original.width(), original.height(), |x, y| {
            let pixel = original.get_pixel(x, y);
            let alpha = f32::from(pixel[3]) / 255.;
            let linear = |index: usize| {
                let value = f32::from(pixel[index]) / 255.;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            image::Rgba([
                linear(0) * alpha,
                linear(1) * alpha,
                linear(2) * alpha,
                alpha,
            ])
        });
    let scaled = image::imageops::resize(
        &premultiplied,
        width,
        height,
        image::imageops::FilterType::Lanczos3,
    );
    image::RgbaImage::from_fn(width, height, |x, y| {
        let pixel = scaled.get_pixel(x, y);
        let alpha = pixel[3].clamp(0., 1.);
        let channel = |index: usize| {
            if alpha > 0. {
                let value = (pixel[index] / alpha).clamp(0., 1.);
                let srgb = if value <= 0.0031308 {
                    value * 12.92
                } else {
                    1.055 * value.powf(1. / 2.4) - 0.055
                };
                (srgb * 255.).round().clamp(0., 255.) as u8
            } else {
                0
            }
        };
        image::Rgba([
            channel(0),
            channel(1),
            channel(2),
            (alpha * 255.).round() as u8,
        ])
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn filtering_preserves_ink_without_transparent_color_halos() {
        let image = image::RgbaImage::from_fn(24, 24, |x, _| {
            if x < 12 {
                image::Rgba([255, 255, 255, 255])
            } else {
                image::Rgba([255, 0, 0, 0])
            }
        });
        let filtered = super::resize(&image, 13, 13);
        assert!(
            filtered
                .pixels()
                .any(|pixel| pixel[3] > 0 && pixel[3] < 255)
        );
        for pixel in filtered.pixels().filter(|pixel| pixel[3] > 0) {
            assert_eq!(pixel[0], 255);
            assert_eq!(pixel[0], pixel[1]);
            assert_eq!(pixel[1], pixel[2]);
        }
    }
}
