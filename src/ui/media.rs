use crate::{
    Welcome,
    history::Message,
    ui::{metrics as st, text::Layout},
};
use gpui::{Context, Div, RenderImage, Window, div, img, prelude::*, px, rgb, rgba};
use portalgram::media::{Attachment, Key, Kind, layout, worker::Worker};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

fn previewable(message: &Message) -> bool {
    message.media.is_some()
        || message.document.as_ref().is_some_and(|document| {
            document.image || document.mime.starts_with("video/") || document.mime == "image/gif"
        })
}

pub struct Cached {
    source: Option<portalgram::media::Source>,
    image: Option<Arc<RenderImage>>,
    error: Option<String>,
    full: bool,
    used: Cell<Instant>,
    bytes: usize,
}

pub struct Viewer {
    pub(crate) key: Key,
    opened: Instant,
    closing: Option<Instant>,
    rotation: u8,
    rotated: Option<Arc<RenderImage>>,
}

#[derive(Default)]
pub struct State {
    pub worker: Worker,
    images: BTreeMap<Key, Cached>,
    requested: Rc<RefCell<BTreeMap<(Key, bool), Instant>>>,
    pub viewer: Option<Viewer>,
}

impl State {
    fn discard_viewer(&mut self, cx: &mut Context<Welcome>) {
        if let Some(image) = self.viewer.take().and_then(|viewer| viewer.rotated) {
            cx.drop_image(image, None);
        }
    }
    pub fn synchronize(&mut self, peer: Option<u64>, authorized: bool, cx: &mut Context<Welcome>) {
        if self
            .viewer
            .as_ref()
            .is_some_and(|viewer| Some(viewer.key.0) != peer)
        {
            self.discard_viewer(cx);
        }
        self.requested
            .borrow_mut()
            .retain(|(key, _), _| Some(key.0) == peer);
        if !authorized && (!self.images.is_empty() || self.viewer.is_some()) {
            for cached in std::mem::take(&mut self.images).into_values() {
                if let Some(image) = cached.image {
                    cx.drop_image(image, None);
                }
            }
            self.worker = Worker::default();
            self.discard_viewer(cx);
            self.requested.borrow_mut().clear();
        }
    }
    pub fn poll(&mut self, cx: &mut Context<Welcome>) -> bool {
        let mut changed = false;
        while let Ok(decoded) = self.worker.results.try_recv() {
            if let Some(rotation) = decoded.rotation {
                if let Some(viewer) = self
                    .viewer
                    .as_mut()
                    .filter(|viewer| viewer.key == decoded.key && viewer.rotation == rotation)
                {
                    match decoded.image {
                        Ok(pixels) => {
                            let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
                            if let Some(old) = viewer.rotated.replace(image) {
                                cx.drop_image(old, None);
                            }
                        }
                        Err(error) => {
                            if let Some(cached) = self.images.get_mut(&decoded.key) {
                                cached.error = Some(error);
                            }
                        }
                    }
                    changed = true;
                }
                continue;
            }
            let (image, error, bytes) = match decoded.image {
                Ok(pixels) => {
                    let length = pixels.as_raw().len()
                        + match &decoded.source {
                            Some(portalgram::media::Source::Bytes(bytes)) => bytes.len(),
                            _ => 0,
                        };
                    (
                        Some(Arc::new(RenderImage::new([image::Frame::new(pixels)]))),
                        None,
                        length,
                    )
                }
                Err(error) => (None, Some(error), 0),
            };
            if self
                .images
                .get(&decoded.key)
                .is_some_and(|cached| cached.full && !decoded.full && cached.image.is_some())
            {
                continue;
            }
            if image.is_none() {
                if let Some(cached) = self
                    .images
                    .get_mut(&decoded.key)
                    .filter(|cached| cached.image.is_some())
                {
                    cached.error = error;
                    changed = true;
                    continue;
                }
            }
            if let Some(old) = self.images.insert(
                decoded.key,
                Cached {
                    source: decoded.source,
                    image,
                    error,
                    full: decoded.full,
                    used: Cell::new(Instant::now()),
                    bytes,
                },
            ) {
                if let Some(image) = old.image {
                    cx.drop_image(image, None);
                }
            }
            while self.images.values().map(|image| image.bytes).sum::<usize>() > 128 * 1024 * 1024
                || self.images.len() > 80
            {
                let victim = self
                    .images
                    .iter()
                    .filter(|(key, _)| {
                        **key != decoded.key
                            && self
                                .viewer
                                .as_ref()
                                .is_none_or(|viewer| viewer.key != **key)
                    })
                    .min_by_key(|(_, entry)| entry.used.get())
                    .map(|(key, _)| *key);
                let Some(victim) = victim else { break };
                if let Some(old) = self.images.remove(&victim).and_then(|entry| entry.image) {
                    cx.drop_image(old, None);
                }
                self.requested
                    .borrow_mut()
                    .retain(|(key, _), _| *key != victim);
            }
            if decoded.full {
                if let Some(viewer) = self
                    .viewer
                    .as_ref()
                    .filter(|viewer| viewer.key == decoded.key && viewer.rotation != 0)
                {
                    self.worker.rotate(viewer.key, viewer.rotation);
                }
            }
            changed = true;
        }
        if self
            .viewer
            .as_ref()
            .and_then(|viewer| viewer.closing)
            .is_some_and(|start| start.elapsed().as_millis() >= st::VIEWER_FADE as u128)
        {
            self.discard_viewer(cx);
            changed = true;
        }
        changed
    }

    fn request(&self, key: Key, full: bool, backend: Option<&crate::backend::Backend>) {
        if self
            .images
            .get(&key)
            .is_some_and(|entry| entry.full && entry.error.is_some())
        {
            return;
        }
        if self
            .images
            .get(&key)
            .is_some_and(|entry| entry.image.is_some() && (!full || entry.full))
        {
            return;
        }
        let mut requested = self.requested.borrow_mut();
        if requested
            .get(&(key, full))
            .is_some_and(|last| last.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        let Some(backend) = backend else { return };
        if backend
            .artwork_requests()
            .try_send(format!("media:{}|{}\n", key.1, u8::from(full)).into_bytes())
            .is_ok()
        {
            requested.insert((key, full), Instant::now());
        }
    }

    fn close(&mut self) {
        if let Some(viewer) = &mut self.viewer {
            viewer.closing.get_or_insert_with(Instant::now);
        }
    }
}

impl Welcome {
    pub(crate) fn media_source(&self, key: Key) -> Option<portalgram::media::Source> {
        self.media.images.get(&key).and_then(|cached| {
            cached.used.set(Instant::now());
            cached.source.clone()
        })
    }
    pub(crate) fn media_image(&self, key: Key) -> Option<Arc<RenderImage>> {
        self.media
            .images
            .get(&key)
            .and_then(|cached| cached.image.clone())
    }
    pub(crate) fn media_observer(&self, key: Key, hidden: bool) -> Div {
        if hidden || self.media.images.contains_key(&key) {
            return div();
        }
        let Some(backend) = self.login.native.as_ref() else {
            return div();
        };
        let input = backend.artwork_requests();
        let requested = self.media.requested.clone();
        div().absolute().inset_0().child(
            gpui::canvas(
                move |bounds, window, _| {
                    let viewport =
                        gpui::Bounds::new(gpui::point(px(0.), px(0.)), window.viewport_size());
                    if !bounds.intersects(&viewport) {
                        return;
                    }
                    let mut requested = requested.borrow_mut();
                    if requested
                        .get(&(key, false))
                        .is_some_and(|last| last.elapsed() < Duration::from_secs(3))
                    {
                        return;
                    }
                    if input
                        .try_send(format!("media:{}|0\n", key.1).into_bytes())
                        .is_ok()
                    {
                        requested.insert((key, false), Instant::now());
                    }
                },
                |_, _, _, _| (),
            )
            .size_full(),
        )
    }
    pub(crate) fn media_caption(
        &self,
        message: &Message,
        text: &str,
        width: f32,
        custom: &[crate::inline_assets::Span],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let layout = Layout::with_custom(
            text,
            width - 22.,
            st::FONT_SIZE,
            self.color(0xffffff),
            18.,
            custom,
            window,
        );
        let info = Layout::new(&message.time, width, st::FONT_SIZE, 0xffffff, 18., window).width
            + st::DATE_SPACE
            + if message.out {
                st::SEND_STATE_SPACE
            } else {
                0.
            }
            - st::DATE_DELTA_X;
        let extra = if layout.last_x + info > width - 22. {
            18.
        } else {
            0.
        };
        let height = layout.height + 16. + extra;
        div()
            .relative()
            .w(px(width))
            .h(px(height))
            .child(
                div()
                    .absolute()
                    .left(px(11.))
                    .top(px(6.))
                    .child(layout.render_custom(18., cx)),
            )
            .child(
                div()
                    .absolute()
                    .right(px(8.))
                    .bottom(px(5.))
                    .child(self.message_info(message, false, window)),
            )
    }
    pub fn media_album(
        &self,
        messages: &[&Message],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(last) = messages.last() else {
            return div();
        };
        let available = (f32::from(window.viewport_size().width)
            - self.content_left()
            - self.picker_reserved()
            - 72.)
            .max(1.);
        let width = available.min(st::MEDIA_MAX_SIZE).round();
        let dimensions = messages
            .iter()
            .filter_map(|message| {
                message
                    .media
                    .as_ref()
                    .map(|media| (media.width, media.height))
            })
            .collect::<Vec<_>>();
        let tiles = portalgram::media::album::layout(
            &dimensions,
            width as u32,
            st::MEDIA_MIN_SIZE as u32,
            st::MEDIA_GROUP_SKIP as u32,
        );
        let height = tiles
            .iter()
            .map(|tile| tile.y + tile.height)
            .fold(0., f32::max);
        let mut content = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .overflow_hidden();
        let captions = messages
            .iter()
            .filter_map(|message| message.media.as_ref())
            .filter(|media| !media.caption.is_empty())
            .collect::<Vec<_>>();
        let has_caption = captions.len() == 1;
        for (message, tile) in messages.iter().zip(tiles) {
            let key = (self.login.selected_chat.unwrap_or(0), message.id);
            let hidden = message.spoiler && !self.login.revealed.contains(&message.id);
            let mut item = div()
                .id(("album-item", message.id as u64))
                .absolute()
                .left(px(tile.x))
                .top(px(tile.y))
                .w(px(tile.width))
                .h(px(tile.height))
                .overflow_hidden()
                .bg(rgb(self.color(0x233141)))
                .cursor_pointer()
                .when(tile.x == 0. && tile.y == 0., |item| {
                    item.rounded_tl(px(st::BUBBLE_RADIUS))
                })
                .when(tile.x + tile.width >= width && tile.y == 0., |item| {
                    item.rounded_tr(px(st::BUBBLE_RADIUS))
                })
                .when(
                    !has_caption && tile.x == 0. && tile.y + tile.height >= height,
                    |item| item.rounded_bl(px(st::BUBBLE_RADIUS)),
                )
                .when(
                    !has_caption && tile.x + tile.width >= width && tile.y + tile.height >= height,
                    |item| item.rounded_br(px(st::BUBBLE_RADIUS)),
                );
            if let Some(image) =
                self.media
                    .images
                    .get(&key)
                    .filter(|_| !hidden)
                    .and_then(|cached| {
                        cached.used.set(Instant::now());
                        cached.image.clone()
                    })
            {
                item = item.child(
                    img(image)
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover)
                        .when(tile.x == 0. && tile.y == 0., |item| {
                            item.rounded_tl(px(st::BUBBLE_RADIUS))
                        })
                        .when(tile.x + tile.width >= width && tile.y == 0., |item| {
                            item.rounded_tr(px(st::BUBBLE_RADIUS))
                        })
                        .when(
                            !has_caption && tile.x == 0. && tile.y + tile.height >= height,
                            |item| item.rounded_bl(px(st::BUBBLE_RADIUS)),
                        )
                        .when(
                            !has_caption
                                && tile.x + tile.width >= width
                                && tile.y + tile.height >= height,
                            |item| item.rounded_br(px(st::BUBBLE_RADIUS)),
                        ),
                );
            }
            if hidden
                || message
                    .media
                    .as_ref()
                    .is_some_and(|media| media.kind == Kind::Video)
            {
                item = item.child(
                    div()
                        .absolute()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .size(px(48.))
                                .rounded_full()
                                .bg(rgba(0x00000088))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(self.icons.play.render()),
                        ),
                );
            }
            if !hidden
                && message
                    .media
                    .as_ref()
                    .is_some_and(|media| media.kind == Kind::Animation)
                && self.media_source(key).is_some()
            {
                let corners = u8::from(tile.x == 0. && tile.y == 0.)
                    | u8::from(tile.x + tile.width >= width && tile.y == 0.) * 2
                    | u8::from(!has_caption && tile.x == 0. && tile.y + tile.height >= height) * 4
                    | u8::from(
                        !has_caption
                            && tile.x + tile.width >= width
                            && tile.y + tile.height >= height,
                    ) * 8;
                item = item.child(
                    self.media_player(
                        key,
                        crate::ui::player::Placement::Inline {
                            width: tile.width,
                            height: tile.height,
                            corners,
                        },
                        true,
                        cx,
                    )
                    .absolute()
                    .inset_0(),
                );
            }
            let id = message.id;
            item = item.child(self.media_observer(key, hidden));
            item = item
                .on_click(cx.listener(move |view, _, _, cx| {
                    if hidden {
                        view.login.revealed.insert(id);
                    } else if !view.login.selected_messages.is_empty() {
                        view.login.toggle_selection(id);
                    } else {
                        view.open_media(key);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                        view.open_message_context(id, event.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                );
            content = content.child(item);
        }
        let caption = if captions.len() == 1 {
            captions[0].caption.as_str()
        } else {
            ""
        };
        if caption.is_empty() {
            content = content.child(
                div()
                    .absolute()
                    .right(px(8.))
                    .bottom(px(5.))
                    .rounded(px(4.))
                    .px(px(4.))
                    .bg(rgba(0x00000066))
                    .child(self.message_info(last, true, window)),
            );
        }
        let mut body = div()
            .w(px(width))
            .flex_shrink_0()
            .rounded(px(st::BUBBLE_RADIUS))
            .overflow_hidden()
            .bg(rgb(self.color(if last.out { 0x2b5278 } else { 0x182533 })))
            .child(content);
        if !caption.is_empty() {
            body = body.child(
                self.media_caption(
                    last,
                    caption,
                    width,
                    messages
                        .iter()
                        .find(|m| {
                            m.media
                                .as_ref()
                                .is_some_and(|media| !media.caption.is_empty())
                        })
                        .map(|m| m.custom_emoji.as_slice())
                        .unwrap_or(&[]),
                    window,
                    cx,
                ),
            );
        }
        body
    }
    pub(crate) fn open_media(&mut self, key: Key) {
        self.context.close();
        let moving = self
            .login
            .messages
            .iter()
            .find(|message| message.id == key.1)
            .is_some_and(|message| {
                message
                    .media
                    .as_ref()
                    .is_some_and(|media| media.kind != Kind::Photo)
                    || message.document.as_ref().is_some_and(|file| {
                        file.mime.starts_with("video/") || file.mime == "image/gif"
                    })
            });
        if moving {
            self.login.command("media_pause_legacy");
        }
        if let Some(image) = self.media.viewer.take().and_then(|viewer| viewer.rotated) {
            self.login.retired_images.push(image);
        }
        self.media.viewer = Some(Viewer {
            key,
            opened: Instant::now(),
            closing: None,
            rotation: 0,
            rotated: None,
        });
        self.media.requested.borrow_mut().remove(&(key, true));
        if let Some(backend) = &mut self.login.native {
            backend.send(&format!("media:{}|1", key.1)).ok();
        }
    }

    pub fn media_key(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(viewer) = &self.media.viewer {
            if let Some(player) =
                self.media_players
                    .borrow()
                    .get(&(viewer.key.0, viewer.key.1, true))
            {
                if player.update(cx, |view, _| view.key(key)) {
                    cx.notify();
                    return;
                }
            }
        }
        match key {
            "escape" => self.media.close(),
            "left" => self.navigate_media(-1),
            "right" => self.navigate_media(1),
            _ => (),
        }
        cx.notify();
    }

    fn navigate_media(&mut self, direction: isize) {
        let Some(viewer) = &self.media.viewer else {
            return;
        };
        let items = self
            .login
            .messages
            .iter()
            .filter(|message| previewable(message))
            .map(|message| message.id)
            .collect::<Vec<_>>();
        let Some(index) = items.iter().position(|id| *id == viewer.key.1) else {
            return;
        };
        if let Some(id) = index
            .checked_add_signed(direction)
            .and_then(|index| items.get(index))
        {
            self.open_media((viewer.key.0, *id));
        }
    }

    pub fn media_message(
        &self,
        message: &Message,
        media: &Attachment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = (self.login.selected_chat.unwrap_or(0), message.id);
        let available = (f32::from(window.viewport_size().width)
            - self.content_left()
            - self.picker_reserved()
            - 72.)
            .max(1.);
        let geometry = layout::message(
            media.width,
            media.height,
            available,
            st::MEDIA_MAX_SIZE,
            st::MEDIA_MIN_SIZE,
        );
        let hidden = message.spoiler && !self.login.revealed.contains(&message.id);
        let mut surface = div()
            .relative()
            .w(px(geometry.width))
            .h(px(geometry.height))
            .overflow_hidden()
            .bg(rgb(self.color(0x233141)))
            .rounded_tl(px(st::BUBBLE_RADIUS))
            .rounded_tr(px(st::BUBBLE_RADIUS))
            .when(media.caption.is_empty(), |surface| {
                surface
                    .rounded_bl(px(st::BUBBLE_RADIUS))
                    .rounded_br(px(st::BUBBLE_RADIUS))
            });
        if let Some(cached) = self.media.images.get(&key).filter(|_| !hidden) {
            cached.used.set(Instant::now());
            if let Some(image) = &cached.image {
                surface = surface.child(
                    img(image.clone())
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover)
                        .rounded_tl(px(st::BUBBLE_RADIUS))
                        .rounded_tr(px(st::BUBBLE_RADIUS))
                        .when(media.caption.is_empty(), |image| {
                            image
                                .rounded_bl(px(st::BUBBLE_RADIUS))
                                .rounded_br(px(st::BUBBLE_RADIUS))
                        }),
                );
            }
        }
        if media.kind == Kind::Video || hidden {
            surface = surface.child(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(48.))
                            .rounded_full()
                            .bg(rgba(0x00000088))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.icons.play.render()),
                    ),
            );
        }
        if !hidden && media.kind == Kind::Animation && self.media_source(key).is_some() {
            surface = surface.child(
                self.media_player(
                    key,
                    crate::ui::player::Placement::Inline {
                        width: geometry.width,
                        height: geometry.height,
                        corners: if media.caption.is_empty() { 15 } else { 3 },
                    },
                    true,
                    cx,
                )
                .absolute()
                .inset_0(),
            );
        }
        if media.caption.is_empty() {
            surface = surface.child(
                div()
                    .absolute()
                    .right(px(8.))
                    .bottom(px(5.))
                    .rounded(px(4.))
                    .px(px(4.))
                    .bg(rgba(0x00000066))
                    .child(self.message_info(message, true, window)),
            );
        }
        surface = surface.child(self.media_observer(key, hidden));
        let id = message.id;
        let mut body = div()
            .relative()
            .flex_shrink_0()
            .w(px(geometry.width))
            .rounded(px(st::BUBBLE_RADIUS))
            .overflow_hidden()
            .id(("message-media", id as u64))
            .cursor_pointer()
            .bg(rgb(self.color(if message.out {
                0x2b5278
            } else {
                0x182533
            })))
            .child(surface)
            .on_click(cx.listener(move |view, _, _, cx| {
                if !view.login.selected_messages.is_empty() {
                    view.login.toggle_selection(id);
                } else if hidden {
                    view.login.revealed.insert(id);
                } else {
                    view.open_media(key);
                }
                cx.notify();
            }))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                    view.open_message_context(id, event.position);
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        if !media.caption.is_empty() {
            body = body.child(self.media_caption(
                message,
                &media.caption,
                geometry.width,
                &message.custom_emoji,
                window,
                cx,
            ));
        }
        div().flex_shrink_0().child(body)
    }

    pub fn media_viewer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(viewer) = &self.media.viewer else {
            return div();
        };
        let Some(message) = self.login.messages.iter().find(|message| {
            message.id == viewer.key.1 && Some(viewer.key.0) == self.login.selected_chat
        }) else {
            return div();
        };
        let document_media = message.document.as_ref().map(|document| Attachment {
            kind: if document.mime == "image/gif" {
                Kind::Animation
            } else if document.mime.starts_with("video/") {
                Kind::Video
            } else {
                Kind::Photo
            },
            width: 640,
            height: 480,
            album: 0,
            duration_ms: 0,
            caption: document.caption.clone(),
        });
        let Some(media) = message.media.as_ref().or(document_media.as_ref()) else {
            return div();
        };
        let t = (viewer.opened.elapsed().as_secs_f32() * 1000. / st::VIEWER_FADE).min(1.);
        let opacity = viewer
            .closing
            .map(|start| (1. - start.elapsed().as_secs_f32() * 1000. / st::VIEWER_FADE).max(0.))
            .unwrap_or(t);
        if opacity < 1. {
            window.request_animation_frame();
        }
        self.media
            .request(viewer.key, true, self.login.native.as_ref());
        let cached = self.media.images.get(&viewer.key);
        let shown = viewer
            .rotated
            .as_ref()
            .or_else(|| cached.and_then(|cached| cached.image.as_ref()));
        let dimensions = shown
            .map(|image| {
                let size = image.size(0);
                (size.width.0 as u32, size.height.0 as u32)
            })
            .unwrap_or((media.width, media.height));
        let geometry = layout::viewer(
            dimensions.0,
            dimensions.1,
            (self.viewport_width, self.viewport_height),
            media.kind == Kind::Video,
            st::VIEWER_CONTROLLER_HEIGHT,
            6.,
        );
        let mut layer = div()
            .id("media-viewer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .opacity(opacity)
            .bg(rgba(0x222222eb))
            .text_color(rgb(0xffffff))
            .font_family("Open Sans")
            .on_scroll(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.media.close();
                cx.notify();
            }));
        if media.kind != Kind::Photo && self.media_source(viewer.key).is_some() {
            layer = layer.child(
                self.media_player(
                    viewer.key,
                    crate::ui::player::Placement::Viewer {
                        width: self.viewport_width,
                        height: self.viewport_height,
                        image: geometry,
                    },
                    media.kind == Kind::Animation,
                    cx,
                )
                .absolute()
                .inset_0(),
            );
        } else if let Some(image) = shown {
            layer = layer.child(
                div()
                    .absolute()
                    .left(px(geometry.x))
                    .top(px(geometry.y))
                    .w(px(geometry.width))
                    .h(px(geometry.height))
                    .id("media-viewer-content")
                    .child(
                        img(image.clone())
                            .size_full()
                            .object_fit(gpui::ObjectFit::Contain),
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation())),
            );
        } else {
            let error = cached
                .and_then(|cached| cached.error.clone())
                .unwrap_or_else(|| "Loading…".into());
            layer = layer.child(
                div()
                    .absolute()
                    .top(px(self.viewport_height / 2.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .text_size(px(13.))
                    .child(error),
            );
        }
        let close = div()
            .id("media-viewer-close")
            .absolute()
            .top_0()
            .right_0()
            .w(px(44.))
            .h(px(32.))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(|style| style.bg(rgba(0xffffff18)))
            .child(self.icons.kit["viewer_close"].render())
            .on_click(cx.listener(|view, _, _, cx| {
                view.media.close();
                cx.stop_propagation();
                cx.notify();
            }));
        layer = layer.child(close);
        let id = message.id;
        let mut toolbar = div().absolute().right_0().bottom_0().flex();
        for (index, (icon, action)) in [
            ("viewer_download", "media_save"),
            ("viewer_rotate", "rotate"),
            ("viewer_more", "context"),
        ]
        .into_iter()
        .filter(|(_, action)| *action != "rotate" || media.kind == Kind::Photo)
        .enumerate()
        {
            let button = div()
                .id(("viewer-action", index))
                .w(px(st::VIEWER_ICON_WIDTH))
                .h(px(st::VIEWER_ICON_HEIGHT))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .hover(|style| style.bg(rgba(0xffffff18)))
                .child(self.icons.kit[icon].render())
                .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
                    if action == "context" {
                        view.open_message_context(id, event.position());
                    } else if action == "rotate" {
                        if let Some(viewer) = &mut view.media.viewer {
                            let rotation = (viewer.rotation + 1) % 4;
                            if view.media.worker.rotate(viewer.key, rotation) {
                                viewer.rotation = rotation;
                            }
                        }
                    } else {
                        view.login.command(&format!("{action}:{id}"));
                    }
                    cx.stop_propagation();
                    cx.notify();
                }));
            toolbar = toolbar.child(self.ripple_icon(
                format!("viewer-action-{index}"),
                button,
                (st::VIEWER_ICON_WIDTH / 2., st::VIEWER_ICON_HEIGHT / 2.),
                st::VIEWER_ICON_OVER,
                cx,
            ));
        }
        layer = layer.child(toolbar);
        if shown.is_some() {
            if let Some(error) = cached.and_then(|cached| cached.error.as_ref()) {
                layer = layer.child(
                    div()
                        .absolute()
                        .bottom(px(st::VIEWER_ICON_HEIGHT))
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .rounded(px(8.))
                                .px(px(19.))
                                .py(px(13.))
                                .bg(rgba(0x000000bb))
                                .text_size(px(13.))
                                .child(error.clone()),
                        ),
                );
            }
        }
        let label = format!(
            "{}  {}",
            self.login
                .active_chat
                .as_ref()
                .map(|chat| chat.name.as_str())
                .unwrap_or_default(),
            message.time
        );
        layer = layer.child(
            div()
                .absolute()
                .left(px(st::VIEWER_TEXT_LEFT))
                .bottom(px(st::VIEWER_TEXT_TOP))
                .text_size(px(13.))
                .child(label),
        );
        let items = self
            .login
            .messages
            .iter()
            .filter(|message| previewable(message))
            .collect::<Vec<_>>();
        let index = items
            .iter()
            .position(|message| message.id == id)
            .unwrap_or(0);
        for direction in [-1isize, 1] {
            if index
                .checked_add_signed(direction)
                .is_none_or(|index| index >= items.len())
            {
                continue;
            }
            let nav = div()
                .id(("viewer-navigation", (direction + 1) as usize))
                .absolute()
                .top(px(st::VIEWER_HEADER_TOP))
                .bottom(px(st::VIEWER_HEADER_TOP))
                .w(px(st::VIEWER_CONTROL_SIZE))
                .cursor_pointer()
                .when(direction < 0, |row| row.left_0())
                .when(direction > 0, |row| row.right_0())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    self.icons.kit[if direction < 0 {
                        "viewer_previous"
                    } else {
                        "viewer_next"
                    }]
                    .render(),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.navigate_media(direction);
                    cx.stop_propagation();
                    cx.notify();
                }));
            layer = layer.child(nav);
        }
        div().absolute().top_0().left_0().size_full().child(layer)
    }
}
