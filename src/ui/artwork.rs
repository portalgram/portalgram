use crate::{Welcome, backend::ArtworkFrames, history::Message};
use gpui::{RenderImage, div, img, prelude::*, px};
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

pub struct Artwork {
    requests: std::sync::mpsc::SyncSender<Vec<u8>>,
    frames: ArtworkFrames,
    peer: u64,
    id: i64,
    frame: Option<Arc<RenderImage>>,
    logical_size: (f32, f32),
    available: f32,
    bottom: f32,
    visible: Rc<Cell<bool>>,
    requested: Option<Instant>,
    scheduled: Rc<Cell<bool>>,
}

impl Artwork {
    fn schedule(entity: gpui::WeakEntity<Self>, window: &mut gpui::Window) {
        window.on_next_frame(move |window, cx| {
            let keep = entity
                .update(cx, |art, cx| {
                    art.step(cx);
                    let keep = art.visible.get();
                    if !keep {
                        art.scheduled.set(false);
                    }
                    keep
                })
                .unwrap_or(false);
            if keep {
                Self::schedule(entity, window);
            }
        });
    }

    fn step(&mut self, cx: &mut gpui::Context<Self>) {
        if !self.visible.get() {
            if let Some(frame) = self.frame.take() {
                cx.drop_image(frame, None);
            }
            return;
        }
        let frame = self.frames.lock().unwrap().remove(&(self.peer, self.id));
        if let Some((pixels, dpr, bottom)) = frame {
            self.bottom = bottom;
            self.logical_size = (
                pixels.width() as f32 / dpr.max(1.),
                pixels.height() as f32 / dpr.max(1.),
            );
            let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
            if let Some(old) = self.frame.replace(image) {
                cx.drop_image(old, None);
            }
            cx.notify();
        }
        if self
            .requested
            .is_none_or(|last| last.elapsed() >= Duration::from_millis(250))
        {
            let command = format!("artwork:{}|{}\n", self.id, self.available.round() as u32);
            let sent = self.requests.try_send(command.into_bytes()).is_ok();
            if sent {
                self.requested = Some(Instant::now());
            }
        }
    }
}

impl gpui::Render for Artwork {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        let scale = (self.available / self.logical_size.0.max(1.)).min(1.);
        let mut body = div()
            .relative()
            .flex_shrink_0()
            .w(px(self.logical_size.0 * scale))
            .h(px((self.logical_size.1 + self.bottom) * scale));
        if let Some(frame) = &self.frame {
            body = body.child(
                img(frame.clone())
                    .w(px(self.logical_size.0 * scale))
                    .h(px(self.logical_size.1 * scale)),
            );
        }
        let measured = self.visible.clone();
        let visible = self.visible.clone();
        let entity = cx.entity().downgrade();
        let scheduled = self.scheduled.clone();
        body.child(
            gpui::canvas(
                move |bounds, window, _| {
                    let intersection = bounds.intersect(&window.content_mask().bounds);
                    measured
                        .set(intersection.size.width > px(0.) && intersection.size.height > px(0.));
                },
                move |_, _, window, _| {
                    if visible.get() && !scheduled.replace(true) {
                        Self::schedule(entity.clone(), window);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}

impl Welcome {
    pub fn artwork(
        &self,
        message: &Message,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let id = message.id;
        let peer = self.login.selected_chat.unwrap_or(0);
        let available = (self.viewport_width - self.content_left() - self.picker_reserved() - 32.)
            .clamp(64., 512.);
        let source = self
            .login
            .native
            .as_ref()
            .map(|backend| (backend.artwork.clone(), backend.artwork_requests()));
        let mut views = self.artwork_views.borrow_mut();
        let mut body = div().id(("artwork", id as u64)).relative().flex_shrink_0();
        if let Some((source, requests)) = source {
            let view = views.entry((peer, id)).or_insert_with(|| {
                cx.new(|cx| {
                    cx.on_release(|art: &mut Artwork, cx| {
                        if let Some(frame) = art.frame.take() {
                            cx.drop_image(frame, None);
                        }
                    })
                    .detach();
                    Artwork {
                        requests,
                        frames: source,
                        peer,
                        id,
                        frame: None,
                        logical_size: (112., 112.),
                        available,
                        bottom: 0.,
                        visible: Rc::new(Cell::new(false)),
                        requested: None,
                        scheduled: Rc::new(Cell::new(false)),
                    }
                })
            });
            view.update(cx, |art, _| art.available = available);
            body = body.child(view.clone()).child(
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .px(px(6.))
                    .rounded(px(4.))
                    .bg(gpui::rgb(self.color(0x1e2c3a)))
                    .child(self.message_info(message, true, window)),
            );
        }
        body.when(message.sticker, |d| {
            d.cursor_pointer().on_click(cx.listener(move |v, _, _, cx| {
                v.open_sticker_pack(id);
                cx.stop_propagation();
                cx.notify();
            }))
        })
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                view.open_message_context(id, event.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
    }
}
