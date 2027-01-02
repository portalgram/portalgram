use crate::{Welcome, emoji};
use gpui::{App, Context, Div, Entity, RenderImage, Window, div, img, prelude::*, px};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, mpsc},
    time::Instant,
};
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Span {
    pub start: usize,
    pub end: usize,
    pub document: u64,
}
pub(crate) fn spans(text: &str, data: &str) -> Vec<Span> {
    let Some(bytes) = crate::codec::unhex_limited(data, 128 * 1024) else {
        return vec![];
    };
    let Ok(data) = std::str::from_utf8(&bytes) else {
        return vec![];
    };
    let mut boundaries = BTreeMap::new();
    let mut utf16 = 0;
    for (offset, ch) in text.char_indices() {
        boundaries.insert(utf16, offset);
        utf16 += ch.len_utf16();
    }
    boundaries.insert(utf16, text.len());
    let mut result = vec![];
    for row in data.split(';').filter(|s| !s.is_empty()).take(1024) {
        let f = row.split(',').collect::<Vec<_>>();
        if f.len() != 3 {
            continue;
        }
        let (Ok(start), Ok(length), Ok(document)) = (
            f[0].parse::<usize>(),
            f[1].parse::<usize>(),
            f[2].parse::<u64>(),
        ) else {
            continue;
        };
        let Some(end) = start.checked_add(length) else {
            continue;
        };
        if let (Some(&start), Some(&end)) = (boundaries.get(&start), boundaries.get(&end)) {
            if start < end && document > 0 && result.last().is_none_or(|s: &Span| s.end <= start) {
                result.push(Span {
                    start,
                    end,
                    document,
                });
            }
        }
    }
    result
}
enum Source {
    Lottie(crate::ui::lottie::Player),
    Video(portalgram::media::playback::Player),
    Static(mpsc::Receiver<Option<image::RgbaImage>>),
}
struct Sprite {
    source: Source,
    frame: Option<Arc<RenderImage>>,
    failed: bool,
    started: Instant,
    tint: Option<u32>,
}
impl Sprite {
    fn new(kind: char, data: Arc<[u8]>, edge: u32, color: Option<u32>) -> Self {
        let tint = kind
            .is_ascii_uppercase()
            .then_some(color.unwrap_or(0xffffff));
        let source = match kind.to_ascii_lowercase() {
            'j' => Source::Lottie(crate::ui::lottie::Player::colored(data, edge, tint)),
            'v' => Source::Video(portalgram::media::playback::Player::new(
                portalgram::media::Source::Bytes(data),
                true,
                true,
                true,
            )),
            _ => {
                let (tx, rx) = mpsc::sync_channel(1);
                std::thread::spawn(move || {
                    let pixels = (|| {
                        let mut reader = image::ImageReader::new(std::io::Cursor::new(&*data))
                            .with_guessed_format()
                            .ok()?;
                        let mut limits = image::Limits::default();
                        limits.max_image_width = Some(1024);
                        limits.max_image_height = Some(1024);
                        limits.max_alloc = Some(16 * 1024 * 1024);
                        reader.limits(limits);
                        let mut pixels = reader.decode().ok()?.into_rgba8();
                        for p in pixels.pixels_mut() {
                            p.0.swap(0, 2);
                        }
                        Some(pixels)
                    })();
                    let _ = tx.send(pixels);
                });
                Source::Static(rx)
            }
        };
        Self {
            source,
            frame: None,
            failed: false,
            started: Instant::now(),
            tint,
        }
    }
    fn poll(&mut self, edge: u32, cx: &mut App) {
        if let Source::Lottie(player) = &self.source {
            player.tick(self.started.elapsed().as_secs_f64(), edge);
            self.failed = player.failed();
            if let Some(frame) = player.take() {
                if let Some(old) = self.frame.replace(frame) {
                    cx.drop_image(old, None);
                }
            }
            return;
        }
        let pixels = match &self.source {
            Source::Lottie(_) => unreachable!(),
            Source::Video(player) => {
                self.failed = player.status().error.is_some();
                player.take_frame().map(|f| f.pixels)
            }
            Source::Static(rx) => match rx.try_recv() {
                Ok(p) => {
                    self.failed = p.is_none();
                    p
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    if self.frame.is_none() {
                        self.failed = true;
                    }
                    None
                }
                _ => None,
            },
        };
        if let Some(mut pixels) = pixels {
            if let Some(color) = self.tint {
                for pixel in pixels.pixels_mut() {
                    pixel.0[0] = color as u8;
                    pixel.0[1] = (color >> 8) as u8;
                    pixel.0[2] = (color >> 16) as u8;
                }
            }
            if let Some(old) = self
                .frame
                .replace(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
            {
                cx.drop_image(old, None);
            }
        }
    }
}
#[derive(Default)]
struct Store {
    identity: usize,
    peer: u64,
    sender: Option<mpsc::SyncSender<Vec<u8>>>,
    data: BTreeMap<u64, (char, Arc<[u8]>)>,
    pending: BTreeMap<u64, Instant>,
    sprites: BTreeMap<(u64, u32, Option<u32>), Sprite>,
    views: BTreeMap<(u64, u16, u16, Option<u16>, Option<u32>), Entity<View>>,
}
thread_local! {static STORE:RefCell<Store>=RefCell::new(Store::default());}
impl Welcome {
    pub(crate) fn sync_inline_assets(&mut self, cx: &mut Context<Self>) {
        STORE.with(|s| {
            let mut s = s.borrow_mut();
            let identity = self
                .login
                .native
                .as_ref()
                .map(|b| Arc::as_ptr(&b.artwork) as usize)
                .unwrap_or(0);
            if identity != s.identity {
                for sprite in s.sprites.values_mut() {
                    if let Some(frame) = sprite.frame.take() {
                        cx.drop_image(frame, None);
                    }
                }
                *s = Store::default();
                s.identity = identity;
            }
            s.peer = self.login.selected_chat.unwrap_or(0);
            s.sender = self.login.native.as_ref().map(|b| b.artwork_requests());
            for data in std::mem::take(&mut self.login.inline_assets) {
                let f = data.split('|').collect::<Vec<_>>();
                if f.len() != 3 {
                    continue;
                }
                let Ok(id) = f[0].parse::<u64>() else {
                    continue;
                };
                let Some(kind) = f[1]
                    .chars()
                    .next()
                    .filter(|c| matches!(c, 'j' | 'p' | 'v' | 'e' | 'J' | 'P' | 'V'))
                else {
                    continue;
                };
                let Some(bytes) = crate::codec::unhex_limited(f[2], 8 * 1024 * 1024) else {
                    continue;
                };
                while s.data.len() >= 64
                    || s.data.values().map(|(_, b)| b.len()).sum::<usize>() + bytes.len()
                        > 32 * 1024 * 1024
                {
                    let Some((&old, _)) = s.data.first_key_value() else {
                        break;
                    };
                    s.data.remove(&old);
                    s.sprites.retain(|(doc, _, _), _| *doc != old);
                }
                s.data.insert(id, (kind, Arc::from(bytes)));
                s.pending.remove(&id);
            }
        });
    }
}
fn frame(id: u64, edge: u32, color: Option<u32>, cx: &mut App) -> (Option<Arc<RenderImage>>, bool) {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let Some((kind, data)) = s.data.get(&id).cloned() else {
            if s.pending
                .get(&id)
                .is_none_or(|t| t.elapsed().as_secs_f32() > 3.)
            {
                if s.sender.as_ref().is_some_and(|sender| {
                    sender
                        .try_send(format!("inline_asset:{}|{id}\n", s.peer).into_bytes())
                        .is_ok()
                }) {
                    s.pending.insert(id, Instant::now());
                }
            }
            return (None, false);
        };
        if kind == 'e' {
            return (None, true);
        }
        let color = kind
            .is_ascii_uppercase()
            .then_some(color.unwrap_or(0xffffff));
        let key = (id, edge, color);
        while s.sprites.len() >= 64 && !s.sprites.contains_key(&key) {
            s.sprites.pop_first();
        }
        let sprite = s
            .sprites
            .entry(key)
            .or_insert_with(|| Sprite::new(kind, data, edge, color));
        sprite.poll(edge, cx);
        (sprite.frame.clone(), sprite.failed)
    })
}
struct View {
    id: u64,
    edge: f32,
    width: f32,
    height: f32,
    fallback: Option<u16>,
    color: Option<u32>,
    visible: Rc<Cell<Instant>>,
    scheduled: Rc<Cell<bool>>,
}
impl gpui::Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (picture, failed) = if self.visible.get() > Instant::now() {
            frame(
                self.id,
                (self.edge * window.scale_factor()).ceil().clamp(1., 768.) as u32,
                self.color,
                cx,
            )
        } else {
            (None, false)
        };
        let mut body = div()
            .relative()
            .w(px(self.width))
            .h(px(self.height))
            .flex_shrink_0();
        if let Some(picture) = picture {
            body = body.child(img(picture).size_full().object_fit(gpui::ObjectFit::Cover));
        } else if let Some(id) = self.fallback {
            body = body.child(emoji::element(id, self.edge));
        }
        let visible = self.visible.clone();
        let measured = self.visible.clone();
        let scheduled = self.scheduled.clone();
        let entity = cx.entity().downgrade();
        body.child(
            gpui::canvas(
                move |bounds, window, _| {
                    if !bounds.intersect(&window.content_mask().bounds).is_empty() {
                        measured.set(Instant::now() + std::time::Duration::from_millis(100));
                    }
                },
                move |_, _, window, _| {
                    if visible.get() > Instant::now() && !failed && !scheduled.replace(true) {
                        let scheduled = scheduled.clone();
                        window.on_next_frame(move |_, cx| {
                            scheduled.set(false);
                            let _ = entity.update(cx, |v, cx| {
                                if v.visible.get() > Instant::now() {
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
pub(crate) fn element_rect(
    id: u64,
    fallback: Option<u16>,
    width: f32,
    height: f32,
    cx: &mut App,
) -> Div {
    element_inner(id, fallback, width, height, None, cx)
}
pub(crate) fn colored_element(
    id: u64,
    fallback: Option<u16>,
    edge: f32,
    color: u32,
    cx: &mut App,
) -> Div {
    element_inner(id, fallback, edge, edge, Some(color), cx)
}
fn element_inner(
    id: u64,
    fallback: Option<u16>,
    width: f32,
    height: f32,
    color: Option<u32>,
    cx: &mut App,
) -> Div {
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        let key = (id, width as u16, height as u16, fallback, color);
        while s.views.len() >= 96 && !s.views.contains_key(&key) {
            s.views.pop_first();
        }
        let view = s.views.entry(key).or_insert_with(|| {
            cx.new(|_| View {
                id,
                edge: width.max(height),
                width,
                height,
                fallback,
                color,
                visible: Rc::new(Cell::new(Instant::now())),
                scheduled: Rc::new(Cell::new(false)),
            })
        });
        div().w(px(width)).h(px(height)).child(view.clone())
    })
}
pub(crate) fn tgs_ready(id: u64, edge: f32, window: &mut Window, cx: &mut App) -> bool {
    let physical = (edge * window.scale_factor()).ceil().clamp(1., 768.) as u32;
    if let Some(ready) = STORE.with(|store| {
        let store = store.borrow();
        store.sprites.get(&(id, physical, None)).and_then(|sprite| {
            if sprite.frame.is_some() {
                Some(true)
            } else if sprite.failed {
                Some(false)
            } else {
                None
            }
        })
    }) {
        return ready;
    }
    let (picture, failed) = frame(
        id,
        (edge * window.scale_factor()).ceil().clamp(1., 768.) as u32,
        None,
        cx,
    );
    if picture.is_none() && !failed {
        window.on_next_frame(|window, _| window.refresh());
    }
    picture.is_some()
}
#[cfg(test)]
mod tests {
    #[test]
    fn utf16_spans_preserve_document_ids_and_reject_split_surrogates() {
        let text = "a😀 b❤️";
        let data = "1,2,9007199254740993;5,2,7;"
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let spans = super::spans(text, &data);
        assert_eq!(spans.len(), 2);
        assert_eq!(&text[spans[0].start..spans[0].end], "😀");
        assert_eq!(spans[0].document, 9007199254740993);
        assert!(super::spans(text, "322c312c373b").is_empty());
    }
}
