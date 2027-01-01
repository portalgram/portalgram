use crate::Welcome;
use gpui::{Context, Div, Pixels, Point, RenderImage, Window, div, img, prelude::*};
use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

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
    reveal: Option<gpui::Entity<Reveal>>,
    done: Rc<Cell<bool>>,
    origin: (f32, f32),
    mode: Mode,
    palette: u64,
    background: u64,
    requested: Option<Instant>,
    ready: Option<Instant>,
    generation: u64,
}
struct Reveal {
    source: Arc<image::RgbaImage>,
    frame: Arc<RenderImage>,
    mask: Option<Arc<RenderImage>>,
    origin: (f32, f32),
    mode: Mode,
    started: Instant,
    pending: bool,
    scheduled: bool,
    done: Rc<Cell<bool>>,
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
    pub fn finished(&self) -> bool {
        self.done.get()
    }
}

impl gpui::Render for Reveal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let progress = (self.started.elapsed().as_secs_f32() / 0.4).min(1.);
        if progress >= 1. {
            self.done.set(true);
            return div();
        }
        if !self.scheduled {
            self.scheduled = true;
            let entity = cx.entity().downgrade();
            window.on_next_frame(move |_, cx| {
                let _ = entity.update(cx, |view, cx| {
                    view.scheduled = false;
                    cx.notify();
                });
            });
        }
        if self.mode == Mode::Wave && !self.pending {
            self.pending = true;
            let source = self.source.clone();
            let center = (
                self.origin.0 * source.width() as f32,
                self.origin.1 * source.height() as f32,
            );
            let reach = center
                .0
                .max(source.width() as f32 - center.0)
                .hypot(center.1.max(source.height() as f32 - center.1));
            let radius = reach * (1. - (1. - progress).powi(3));
            cx.spawn(async move |entity, cx| {
                let pixels = cx
                    .background_executor()
                    .spawn(async move { outside_circle(&source, center, radius) })
                    .await;
                let _ = entity.update(cx, |view, cx| {
                    if let Some(old) = view
                        .mask
                        .replace(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
                    {
                        cx.drop_image(old, None);
                    }
                    view.pending = false;
                    cx.notify();
                });
            })
            .detach();
        }
        let image = self.mask.as_ref().unwrap_or(&self.frame).clone();
        div().absolute().inset_0().child(
            img(image)
                .size_full()
                .object_fit(gpui::ObjectFit::Fill)
                .opacity(if self.mode == Mode::Fade {
                    1. - progress
                } else {
                    1.
                }),
        )
    }
}

impl Welcome {
    pub fn change_theme(
        &mut self,
        command: &'static str,
        origin: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.theme.capturing || self.theme.reveal.is_some() {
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
        self.theme.origin = (
            f32::from(origin.x) / self.viewport_width.max(1.),
            f32::from(origin.y) / self.viewport_height.max(1.),
        );
        let generation = self.theme.generation;
        cx.spawn(async move |entity, cx| {
            let image = cx
                .background_executor()
                .spawn(async { crate::platform::capture_own_client() })
                .await;
            let _ = entity.update(cx, |view, cx| {
                if view.theme.generation != generation {
                    return;
                }
                view.theme.capturing = false;
                if let Some(image) = image {
                    view.theme.frame = Some(Arc::new(RenderImage::new([image::Frame::new(
                        image.clone(),
                    )])));
                    view.theme.source = Some(Arc::new(image));
                    view.theme.requested = Some(Instant::now());
                }
                view.login.command(command);
                cx.notify();
            });
        })
        .detach();
    }
    pub fn cancel_theme_transition(&mut self) {
        self.theme.generation = self.theme.generation.wrapping_add(1);
        self.theme.capturing = false;
        self.theme.reveal = None;
        if let Some(frame) = self.theme.frame.take() {
            self.login.retired_images.push(frame);
        }
        self.theme.source = None;
        self.theme.requested = None;
        self.theme.ready = None;
        self.theme.done = Rc::new(Cell::new(false));
    }
    pub fn theme_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.theme.frame.is_none() {
            return div();
        }
        if self.theme.finished()
            || self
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
        if self.theme.reveal.is_none() {
            let ready = *self.theme.ready.get_or_insert_with(Instant::now);
            if self.login.background_revision != self.theme.background
                || ready.elapsed().as_secs_f32() >= 0.1
            {
                let source = self.theme.source.as_ref().unwrap().clone();
                let frame = self.theme.frame.as_ref().unwrap().clone();
                let origin = self.theme.origin;
                let mode = self.theme.mode;
                let done = self.theme.done.clone();
                self.theme.reveal = Some(cx.new(|cx| {
                    cx.on_release(|view: &mut Reveal, cx| {
                        if let Some(mask) = view.mask.take() {
                            cx.drop_image(mask, None);
                        }
                    })
                    .detach();
                    Reveal {
                        source,
                        frame,
                        mask: None,
                        origin,
                        mode,
                        started: Instant::now(),
                        pending: false,
                        scheduled: false,
                        done,
                    }
                }));
            } else {
                window.request_animation_frame();
            }
        }
        let mut layer = div()
            .id("theme-transition-blocker")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            );
        if let Some(reveal) = &self.theme.reveal {
            layer = layer.child(reveal.clone());
        } else {
            layer = layer.child(img(self.theme.frame.as_ref().unwrap().clone()).size_full());
        }
        div().absolute().inset_0().child(layer)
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
