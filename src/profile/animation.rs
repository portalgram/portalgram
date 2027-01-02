use gpui::{RenderImage, div, img, prelude::*, px};
use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};
pub(crate) struct Animation {
    data: Arc<[u8]>,
    kind: char,
    player: Option<crate::ui::lottie::Player>,
    frame: Option<Arc<RenderImage>>,
    started: Instant,
    pending: bool,
    failed: bool,
    visible: Rc<Cell<Instant>>,
    scheduled: Rc<Cell<bool>>,
    edge: f32,
    paused: Option<Instant>,
    error: String,
}
impl Animation {
    pub fn new(
        kind: char,
        data: Arc<[u8]>,
        edge: f32,
        error: String,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        cx.on_release(|view: &mut Self, cx| {
            if let Some(frame) = view.frame.take() {
                cx.drop_image(frame, None);
            }
        })
        .detach();
        Self {
            data,
            kind,
            player: None,
            frame: None,
            started: Instant::now(),
            pending: false,
            failed: false,
            visible: Rc::new(Cell::new(Instant::now())),
            scheduled: Rc::new(Cell::new(false)),
            edge,
            paused: None,
            error,
        }
    }
    pub fn set_active(&mut self, active: bool, cx: &mut gpui::Context<Self>) {
        if active {
            if let Some(paused) = self.paused.take() {
                self.started += paused.elapsed();
                cx.notify();
            }
        } else if self.paused.is_none() {
            self.paused = Some(Instant::now());
            cx.notify();
        }
    }
}
impl gpui::Render for Animation {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        let edge = (self.edge * window.scale_factor()).round().clamp(1., 768.) as u32;
        if self.kind == 'j' {
            if self.visible.get() > Instant::now() && self.paused.is_none() && !self.failed {
                let player = self
                    .player
                    .get_or_insert_with(|| crate::ui::lottie::Player::new(self.data.clone(), edge));
                player.tick(self.started.elapsed().as_secs_f64(), edge);
                if let Some(frame) = player.take() {
                    if let Some(old) = self.frame.replace(frame) {
                        cx.drop_image(old, None);
                    }
                }
                self.failed = player.failed();
            }
        } else if self.visible.get() > Instant::now()
            && !self.pending
            && !self.failed
            && self.frame.is_none()
        {
            self.pending = true;
            let data = self.data.clone();
            cx.spawn(async move |entity, cx| {
                let pixels = cx
                    .background_executor()
                    .spawn(async move {
                        let mut reader = image::ImageReader::new(std::io::Cursor::new(&*data))
                            .with_guessed_format()
                            .ok()?;
                        let mut limits = image::Limits::default();
                        limits.max_image_width = Some(1024);
                        limits.max_image_height = Some(1024);
                        limits.max_alloc = Some(16 * 1024 * 1024);
                        reader.limits(limits);
                        let mut pixels = reader.decode().ok()?.into_rgba8();
                        for pixel in pixels.pixels_mut() {
                            pixel.0.swap(0, 2);
                        }
                        Some(pixels)
                    })
                    .await;
                let _ = entity.update(cx, |v, cx| {
                    v.pending = false;
                    if let Some(pixels) = pixels {
                        v.frame = Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])));
                    } else {
                        v.failed = true;
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let mut body = div().relative().size(px(self.edge)).flex_shrink_0();
        if let Some(frame) = &self.frame {
            body = body.child(img(frame.clone()).size_full());
        }
        if self.failed {
            body = body.child(div().text_size(px(11.)).child(self.error.clone()));
        }
        let visible = self.visible.clone();
        let measured = self.visible.clone();
        let scheduled = self.scheduled.clone();
        let entity = cx.entity().downgrade();
        let moving = self.kind == 'j' && self.paused.is_none();
        body.child(
            gpui::canvas(
                move |bounds, window, _| {
                    let intersection = bounds.intersect(&window.content_mask().bounds);
                    if intersection.size.width > px(0.) && intersection.size.height > px(0.) {
                        measured.set(Instant::now() + std::time::Duration::from_millis(100));
                    }
                },
                move |_, _, window, _| {
                    if visible.get() > Instant::now() && !scheduled.replace(true) {
                        let scheduled = scheduled.clone();
                        window.on_next_frame(move |_, cx| {
                            scheduled.set(false);
                            let _ = entity.update(cx, |view, cx| {
                                if view.visible.get() > Instant::now()
                                    && (moving || view.frame.is_none())
                                    && !view.failed
                                {
                                    cx.notify();
                                }
                            });
                        });
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}
