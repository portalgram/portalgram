use crate::Welcome;
use gpui::{Context, Div, Pixels, Point, RenderImage, Window, div, img, prelude::*};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Fade,
    Wave,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fade => "fade",
            Self::Wave => "wave",
        }
    }
}

#[derive(Default)]
pub struct Transition {
    capturing: bool,
    source: Option<Arc<image::RgbaImage>>,
    frame: Option<Arc<RenderImage>>,
    mask: Option<Arc<RenderImage>>,
    origin: (f32, f32),
    mode: Mode,
    palette: u64,
    background: u64,
    requested: Option<Instant>,
    started: Option<Instant>,
    tick: u128,
    mask_pending: bool,
    generation: u64,
}

fn outside_circle(source: &image::RgbaImage, center: (f32, f32), radius: f32) -> image::RgbaImage {
    let mut image = source.clone();
    if radius <= 0. {
        return image;
    }
    let width = image.width() as i32;
    for y in 0..image.height() {
        let dy = y as f32 + 0.5 - center.1;
        if dy.abs() > radius + 0.5 {
            continue;
        }
        let outer = ((radius + 0.5).powi(2) - dy * dy).max(0.).sqrt();
        let inner = ((radius - 0.5).max(0.).powi(2) - dy * dy).max(0.).sqrt();
        let left = ((center.0 - inner).ceil() as i32).clamp(0, width);
        let right = ((center.0 + inner).floor() as i32).clamp(left, width);
        let offset = y as usize * width as usize * 4;
        image.as_mut()[offset + left as usize * 4..offset + right as usize * 4].fill(0);
        for (from, till) in [
            ((center.0 - outer - 1.).floor() as i32, left),
            (right, (center.0 + outer + 1.).ceil() as i32),
        ] {
            for x in from.max(0)..till.min(width) {
                let distance = (x as f32 + 0.5 - center.0).hypot(dy);
                let coverage = (distance - radius + 0.5).clamp(0., 1.);
                let alpha = source.get_pixel(x as u32, y)[3];
                image.get_pixel_mut(x as u32, y)[3] = (f32::from(alpha) * coverage).round() as u8;
            }
        }
    }
    image
}

impl Transition {
    pub fn blocks_input(&self, palette: u64) -> bool {
        self.frame.is_some() && self.palette != palette
    }
}

impl Welcome {
    pub fn change_theme(
        &mut self,
        command: &'static str,
        origin: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.theme.capturing || self.theme.started.is_some() {
            return;
        }
        if command == "menu:night_confirm" && self.theme.frame.is_some() {
            self.theme.requested = Some(Instant::now());
            self.login.command(command);
            return;
        }
        self.cancel_theme_transition();
        self.theme.capturing = true;
        self.theme.mode = self.settings.theme_mode;
        self.theme.palette = self.login.palette_revision;
        self.theme.background = self.login.background_revision;
        let width = self.viewport_width.max(1.);
        let height = self.viewport_height.max(1.);
        self.theme.origin = (f32::from(origin.x) / width, f32::from(origin.y) / height);
        cx.spawn(async move |entity, cx| {
            let image = cx
                .background_executor()
                .spawn(async { crate::platform::capture_own_client() })
                .await;
            let _ = entity.update(cx, |view, cx| {
                view.theme.capturing = false;
                if let Some(image) = image {
                    view.theme.frame = Some(Arc::new(RenderImage::new([image::Frame::new(
                        image.clone(),
                    )])));
                    view.theme.source = Some(Arc::new(image));
                    view.theme.requested = Some(Instant::now());
                    view.theme.started = None;
                }
                view.login.command(command);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_theme_transition(&mut self) {
        self.theme.generation = self.theme.generation.wrapping_add(1);
        self.theme.mask_pending = false;
        self.theme.tick = 0;
        if let Some(frame) = self.theme.frame.take() {
            self.login.retired_images.push(frame);
        }
        if let Some(frame) = self.theme.mask.take() {
            self.login.retired_images.push(frame);
        }
        self.theme.source = None;
        self.theme.started = None;
        self.theme.requested = None;
    }

    pub fn theme_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.theme.frame.is_none() {
            return div();
        }
        if self
            .theme
            .requested
            .is_some_and(|time| time.elapsed().as_secs_f32() > 12.)
        {
            self.cancel_theme_transition();
            return div();
        }
        if self.login.palette_revision == self.theme.palette {
            return div();
        }
        if self.theme.started.is_none()
            && (self.login.background_revision != self.theme.background
                || self
                    .theme
                    .requested
                    .is_some_and(|time| time.elapsed().as_secs_f32() >= 0.5))
        {
            self.theme.started = Some(Instant::now());
        }
        let elapsed = self
            .theme
            .started
            .map(|time| time.elapsed().as_secs_f32())
            .unwrap_or(0.);
        let progress = (elapsed / 0.4).min(1.);
        if progress >= 1. {
            self.cancel_theme_transition();
            return div();
        }
        window.request_animation_frame();
        let image = if self.theme.mode == Mode::Wave {
            let tick = (elapsed * 60.).floor() as u128 + 1;
            if tick != self.theme.tick && !self.theme.mask_pending {
                let source = self.theme.source.as_ref().unwrap().clone();
                let center = (
                    self.theme.origin.0 * source.width() as f32,
                    self.theme.origin.1 * source.height() as f32,
                );
                let reach = center
                    .0
                    .max(source.width() as f32 - center.0)
                    .hypot(center.1.max(source.height() as f32 - center.1));
                let radius = reach * (1. - (1. - progress).powi(3));
                let generation = self.theme.generation;
                self.theme.mask_pending = true;
                cx.spawn(async move |entity, cx| {
                    let pixels = cx
                        .background_executor()
                        .spawn(async move { outside_circle(&source, center, radius) })
                        .await;
                    let _ = entity.update(cx, |view, cx| {
                        if view.theme.generation != generation {
                            return;
                        }
                        if let Some(old) = view
                            .theme
                            .mask
                            .replace(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
                        {
                            view.login.retired_images.push(old);
                        }
                        view.theme.mask_pending = false;
                        cx.notify();
                    });
                })
                .detach();
                self.theme.tick = tick;
            }
            self.theme
                .mask
                .as_ref()
                .unwrap_or_else(|| self.theme.frame.as_ref().unwrap())
                .clone()
        } else {
            self.theme.frame.as_ref().unwrap().clone()
        };
        div().absolute().inset_0().child(
            div()
                .id("theme-transition-blocker")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|_, _, _, cx| cx.stop_propagation()),
                )
                .child(
                    img(image)
                        .size_full()
                        .object_fit(gpui::ObjectFit::Fill)
                        .opacity(if self.theme.mode == Mode::Fade {
                            1. - progress
                        } else {
                            1.
                        }),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wave_preserves_the_old_frame_then_reveals_monotonically() {
        let source = image::RgbaImage::from_pixel(32, 32, image::Rgba([4, 8, 12, 255]));
        assert_eq!(super::outside_circle(&source, (8., 12.), 0.), source);
        let a = super::outside_circle(&source, (8., 12.), 4.);
        let b = super::outside_circle(&source, (8., 12.), 8.);
        assert!(a.pixels().any(|pixel| pixel[3] > 0 && pixel[3] < 255));
        assert!(a.pixels().zip(b.pixels()).all(|(a, b)| b[3] <= a[3]));
        assert!(
            super::outside_circle(&source, (8., 12.), 100.)
                .pixels()
                .all(|pixel| pixel[3] == 0)
        );
    }
}
