use gpui::{Img, RenderImage, img, prelude::*, px};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

#[derive(Clone)]
pub struct Monochrome {
    original: Arc<image::ImageBuffer<image::Luma<f32>, Vec<f32>>>,
    alpha: std::rc::Rc<RefCell<BTreeMap<(u32, u32), Arc<Vec<u8>>>>>,
    rendered: std::rc::Rc<RefCell<BTreeMap<(u32, u32, u32), Arc<RenderImage>>>>,
}

impl Monochrome {
    pub fn decode(bytes: &[u8]) -> Self {
        Self::from_pixels(image::load_from_memory(bytes).unwrap().into_rgba8())
    }
    pub(crate) fn from_pixels(pixels: image::RgbaImage) -> Self {
        Self {
            original: Arc::new(image::ImageBuffer::from_fn(
                pixels.width(),
                pixels.height(),
                |x, y| image::Luma([f32::from(pixels.get_pixel(x, y)[3]) / 255.]),
            )),
            alpha: Default::default(),
            rendered: Default::default(),
        }
    }
    fn coverage(&self, size: (u32, u32)) -> Arc<Vec<u8>> {
        self.alpha
            .borrow_mut()
            .entry(size)
            .or_insert_with(|| {
                let pixels = image::imageops::resize(
                    &*self.original,
                    size.0,
                    size.1,
                    image::imageops::FilterType::Lanczos3,
                );
                Arc::new(
                    pixels
                        .pixels()
                        .map(|pixel| (pixel[0].clamp(0., 1.) * 255.).round() as u8)
                        .collect(),
                )
            })
            .clone()
    }
    pub fn render(&self, width: f32, height: f32, scale: f32, color: u32) -> Img {
        let size = (
            (width * scale).round().max(1.) as u32,
            (height * scale).round().max(1.) as u32,
        );
        let key = (size.0, size.1, color);
        let mut rendered = self.rendered.borrow_mut();
        if !rendered.contains_key(&key) {
            let alpha = self.coverage(size);
            let pixels = image::RgbaImage::from_fn(size.0, size.1, |x, y| {
                let a = alpha[(y * size.0 + x) as usize];
                if a == 0 {
                    image::Rgba([0, 0, 0, 0])
                } else {
                    image::Rgba([color as u8, (color >> 8) as u8, (color >> 16) as u8, a])
                }
            });
            while rendered.len() >= 8 {
                rendered.pop_first();
            }
            rendered.insert(key, Arc::new(RenderImage::new([image::Frame::new(pixels)])));
        }
        img(rendered[&key].clone()).w(px(width)).h(px(height))
    }
}

#[derive(Clone)]
pub struct Raster {
    original: Arc<image::RgbaImage>,
    rendered: Arc<RefCell<BTreeMap<(u32, u32), Arc<RenderImage>>>>,
}

impl Raster {
    pub(crate) fn from_pixels(pixels: image::RgbaImage) -> Self {
        Self {
            original: Arc::new(pixels),
            rendered: Arc::new(RefCell::new(BTreeMap::new())),
        }
    }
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
    fn monochrome_cache_preserves_alpha_and_reuses_scaled_masks() {
        let pixels = image::RgbaImage::from_fn(29, 23, |x, y| {
            image::Rgba([41, 128, 203, ((x * 13 + y * 7) % 256) as u8])
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        pixels
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let mask = super::Monochrome::decode(bytes.get_ref());
        let coverage = mask.coverage((17, 11));
        let reference = super::resize(&pixels, 17, 11);
        assert!(
            reference
                .pixels()
                .zip(coverage.iter())
                .all(|(pixel, alpha)| pixel[3].abs_diff(*alpha) <= 1)
        );
        assert!(std::sync::Arc::ptr_eq(&coverage, &mask.coverage((17, 11))));
        mask.render(17., 11., 1., 0x123456);
        mask.render(17., 11., 1., 0xabcdef);
        assert_eq!(mask.alpha.borrow().len(), 1);
        assert_eq!(mask.rendered.borrow().len(), 2);
    }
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
