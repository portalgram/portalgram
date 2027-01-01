use super::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub struct Track {
    pub id: u64,
    pub prefix: String,
    pub title: String,
    pub status: String,
    pub icon: u8,
    pub cover: bool,
    pub loaded: bool,
    pub progress: u16,
    pub loading: bool,
    pub corner: bool,
}
pub struct List {
    pub peer: u64,
    pub generation: u64,
    pub known: bool,
    pub done: bool,
    pub total: i32,
    pub title: String,
    pub empty: String,
    pub colors: [u32; 6],
    pub tracks: Vec<Track>,
}
fn text(value: &str) -> Option<String> {
    String::from_utf8(crate::codec::unhex_limited(value, 65536)?).ok()
}
fn flag(value: &str) -> Option<bool> {
    match value {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}
impl List {
    pub fn decode(wire: &str) -> Option<Self> {
        let mut f = wire.splitn(9, '|');
        let peer = f.next()?.parse::<u64>().ok().filter(|id| *id != 0)?;
        let generation = f.next()?.parse().ok()?;
        let known = flag(f.next()?)?;
        let done = flag(f.next()?)?;
        let total = f.next()?.parse::<i32>().ok().filter(|count| *count >= -1)?;
        let title = text(f.next()?)?;
        let empty = text(f.next()?)?;
        let colors = f
            .next()?
            .split(',')
            .map(|value| u32::from_str_radix(value, 16).ok())
            .collect::<Option<Vec<_>>>()?;
        let colors: [u32; 6] = colors.try_into().ok()?;
        if colors[..5].iter().any(|color| *color > 0xffffff) {
            return None;
        }
        let rows =
            String::from_utf8(crate::codec::unhex_limited(f.next()?, 8 * 1024 * 1024)?).ok()?;
        let mut ids = std::collections::BTreeSet::new();
        let mut tracks = Vec::new();
        for line in rows.lines() {
            let mut cells = line.split('\t');
            let id = cells.next()?.parse::<u64>().ok().filter(|id| *id != 0)?;
            if !ids.insert(id) {
                return None;
            }
            let row = Track {
                id,
                prefix: text(cells.next()?)?,
                title: text(cells.next()?)?,
                status: text(cells.next()?)?,
                icon: cells
                    .next()?
                    .parse::<u8>()
                    .ok()
                    .filter(|value| *value <= 3)?,
                cover: flag(cells.next()?)?,
                loaded: flag(cells.next()?)?,
                progress: cells
                    .next()?
                    .parse::<u16>()
                    .ok()
                    .filter(|value| *value <= 1000)?,
                loading: flag(cells.next()?)?,
                corner: flag(cells.next()?)?,
            };
            if cells.next().is_some() {
                return None;
            }
            tracks.push(row);
        }
        Some(Self {
            peer,
            generation,
            known,
            done,
            total,
            title,
            empty,
            colors,
            tracks,
        })
    }
}
pub fn decode_cover(hex: &str) -> Option<Raster> {
    let bytes = crate::codec::unhex_limited(hex, 1024 * 1024)?;
    if bytes.is_empty() {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(256);
    limits.max_image_height = Some(256);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();
    let side = image.width().min(image.height());
    if side == 0 {
        return None;
    }
    let image = image::imageops::crop_imm(
        &image,
        (image.width() - side) / 2,
        (image.height() - side) / 2,
        side,
        side,
    )
    .to_image();
    Some(Raster::from_pixels(image))
}
#[derive(Default)]
pub(super) struct View {
    shown: bool,
    opened: Option<Instant>,
    closing: Option<Instant>,
    epoch: Option<(u64, u64)>,
    requests: Rc<RefCell<BTreeMap<u64, Instant>>>,
    more: Rc<Cell<Option<Instant>>>,
    scroll: gpui::ScrollHandle,
}
impl View {
    pub(super) fn scroll_key(&self, key: &str, height: f32) {
        let delta = match key {
            "up" => st::PLAYLIST_ROW_HEIGHT,
            "down" => -st::PLAYLIST_ROW_HEIGHT,
            "pageup" => height * 0.8,
            "pagedown" => -height * 0.8,
            "home" => f32::MAX,
            "end" => -f32::MAX,
            _ => return,
        };
        let y = (f32::from(self.scroll.offset().y) + delta)
            .clamp(-f32::from(self.scroll.max_offset().y), 0.);
        self.scroll.set_offset(gpui::point(px(0.), px(y)));
    }
    pub(super) fn open(&mut self) {
        self.shown = true;
        self.opened = Some(Instant::now());
        self.closing = None;
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
    }
    fn close(&mut self) {
        self.shown = false;
        self.closing.get_or_insert_with(Instant::now);
    }
    pub(super) fn tick(&mut self) {
        if !self.visible() {
            self.opened = None;
            self.closing = None;
        }
    }
    pub(super) fn visible(&self) -> bool {
        self.shown
            || self
                .closing
                .is_some_and(|time| time.elapsed().as_secs_f32() < 0.15)
    }
    pub(super) fn opacity(&self) -> f32 {
        self.closing
            .map(|time| 1. - (time.elapsed().as_secs_f32() / 0.15).min(1.))
            .unwrap_or_else(|| {
                self.opened
                    .map(|time| (time.elapsed().as_secs_f32() / 0.15).min(1.))
                    .unwrap_or(0.)
            })
    }
}
impl Welcome {
    pub(crate) fn sync_profile_playlist(&mut self) {
        if !self.profile.visible() {
            self.login.profile_music = None;
            self.login.profile_music_covers.clear();
            self.profile.playlist = View::default();
            return;
        }
        let epoch = self
            .login
            .profile_music
            .as_ref()
            .map(|list| (list.peer, list.generation));
        if epoch != self.profile.playlist.epoch {
            self.profile.playlist.epoch = epoch;
            self.profile.playlist.requests.borrow_mut().clear();
            self.profile.playlist.more.set(None);
        }
    }
    pub(super) fn close_profile_playlist(&mut self) {
        self.profile.playlist.close();
        if let Some(list) = self
            .login
            .profile_music
            .as_ref()
            .filter(|list| Some(list.peer) == self.profile.peer)
        {
            self.login.command(&format!(
                "peer_music:{}|{}|close",
                list.peer, list.generation
            ));
        }
    }
    fn music_command(&mut self, action: &str, id: u64) {
        if let Some(list) = self.login.profile_music.as_ref().filter(|list| {
            Some(list.peer) == self.profile.peer && list.tracks.iter().any(|track| track.id == id)
        }) {
            self.login.command(&format!(
                "peer_music:{}|{}|{action}|{id}",
                list.peer, list.generation
            ));
        }
    }
    pub(super) fn profile_playlist(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.profile.playlist.visible() {
            return div();
        }
        let opacity = self.profile.playlist.opacity()
            * self
                .profile
                .closing
                .map(|time| 1. - (time.elapsed().as_secs_f32() / 0.2).min(1.))
                .unwrap_or(1.);
        if opacity < 1. {
            window.request_animation_frame();
        }
        let list = self
            .login
            .profile_music
            .as_ref()
            .filter(|list| Some(list.peer) == self.profile.peer);
        let colors = list.map(|list| list.colors).unwrap_or([
            self.color(0x17212b),
            self.color(0xf5f5f5),
            self.color(0x708499),
            self.color(0x5288c1),
            0xffffff,
            0x00000066,
        ]);
        let title = list
            .map(|list| list.title.clone())
            .or_else(|| {
                self.login
                    .user_profile
                    .as_ref()
                    .map(|profile| profile.text("music_list_title"))
            })
            .unwrap_or_default();
        let empty = list
            .map(|list| list.empty.clone())
            .or_else(|| {
                self.login
                    .user_profile
                    .as_ref()
                    .map(|profile| profile.text("music_loading"))
            })
            .unwrap_or_default();
        let width = self.profile_width();
        let back = div()
            .id("playlist-back")
            .relative()
            .size(px(st::PLAYLIST_HEADER))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(self.icons.kit["info_back"].render());
        let back = self
            .ripple_icon(
                "playlist-back".into(),
                back,
                (st::PLAYLIST_HEADER / 2., st::PLAYLIST_HEADER / 2.),
                st::PLAYLIST_HEADER,
                cx,
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.close_profile_playlist();
                cx.stop_propagation();
                cx.notify();
            }));
        let close = div()
            .id("playlist-close")
            .relative()
            .size(px(st::PLAYLIST_HEADER))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(self.icons.kit["info_close"].render());
        let close = self
            .ripple_icon(
                "playlist-close".into(),
                close,
                (st::PLAYLIST_HEADER / 2., st::PLAYLIST_HEADER / 2.),
                st::PLAYLIST_HEADER,
                cx,
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.close_user_profile();
                cx.stop_propagation();
                cx.notify();
            }));
        let header = div()
            .h(px(st::PLAYLIST_HEADER))
            .w_full()
            .flex()
            .items_center()
            .flex_shrink_0()
            .rounded_t(px(st::CHOICE_RADIUS))
            .child(back)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(close);
        let mut rows = div().w_full().flex().flex_col().pt(px(6.)).pb(px(2.));
        if let Some(list) = list {
            for track in &list.tracks {
                let id = track.id;
                let context_peer = list.peer;
                let context_epoch = list.generation;
                let cover = self
                    .login
                    .profile_music_covers
                    .get(&id)
                    .and_then(|cover| cover.as_ref());
                let mut thumb = div()
                    .absolute()
                    .left(px(st::PLAYLIST_ICON_LEFT))
                    .top(px(st::PLAYLIST_ICON_TOP))
                    .size(px(st::PLAYLIST_THUMB))
                    .rounded_full()
                    .bg(rgb(colors[3]))
                    .flex()
                    .items_center()
                    .justify_center();
                if let Some(cover) = cover {
                    thumb = thumb
                        .rounded(px(st::PLAYLIST_COVER_RADIUS))
                        .child(
                            cover
                                .render(st::PLAYLIST_THUMB, st::PLAYLIST_THUMB, self.display_scale)
                                .rounded(px(st::PLAYLIST_COVER_RADIUS)),
                        )
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(st::PLAYLIST_COVER_RADIUS))
                                .bg(rgba(colors[5])),
                        );
                }
                let icon = match track.icon {
                    1 => "profile_song_pause",
                    2 => "profile_song_download",
                    3 => "profile_song_cancel",
                    _ => "profile_song_play",
                };
                thumb = thumb.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.icons.kit[icon].render_tinted(colors[4])),
                );
                if track.loading {
                    window.request_animation_frame();
                    let progress = (f32::from(track.progress) / 1000.).max(0.05);
                    thumb = thumb.child(
                        gpui::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let radius = f32::from(bounds.size.width) / 2. - 2.;
                                let mut path = gpui::PathBuilder::stroke(px(2.));
                                let segments = (progress * 96.).ceil().max(1.) as usize;
                                for step in 0..=segments {
                                    let angle = -std::f32::consts::FRAC_PI_2
                                        + std::f32::consts::TAU * progress * step as f32
                                            / segments as f32;
                                    let point = bounds.center()
                                        + gpui::point(
                                            px(radius * angle.cos()),
                                            px(radius * angle.sin()),
                                        );
                                    if step == 0 {
                                        path.move_to(point);
                                    } else {
                                        path.line_to(point);
                                    }
                                }
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, rgb(colors[4]));
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    );
                }
                let label = format!("{}{}", track.prefix, track.title);
                let styled = gpui::StyledText::new(label).with_highlights(
                    (!track.prefix.is_empty()).then_some((
                        0..track.prefix.len(),
                        gpui::HighlightStyle {
                            font_weight: Some(FontWeight::SEMIBOLD),
                            ..Default::default()
                        },
                    )),
                );
                let mut row = div()
                    .id(("profile-song", id))
                    .relative()
                    .w_full()
                    .h(px(st::PLAYLIST_ROW_HEIGHT))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(self.color(0x202b36))))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                            view.open_music_context(
                                context_peer,
                                context_epoch,
                                id,
                                event.position,
                            );
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .child(thumb)
                    .child(
                        div()
                            .absolute()
                            .left(px(st::PLAYLIST_TEXT_LEFT))
                            .right(px(st::PLAYLIST_TEXT_RIGHT))
                            .top(px(st::PLAYLIST_NAME_TOP))
                            .truncate()
                            .text_size(px(13.))
                            .text_color(rgb(colors[1]))
                            .child(styled),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(st::PLAYLIST_TEXT_LEFT))
                            .right(px(st::PLAYLIST_TEXT_RIGHT))
                            .top(px(st::PLAYLIST_STATUS_TOP))
                            .truncate()
                            .text_size(px(13.))
                            .text_color(rgb(colors[2]))
                            .child(track.status.clone()),
                    );
                if track.corner && !track.loaded {
                    let loading = track.loading;
                    let icon = if loading {
                        "profile_song_corner_cancel"
                    } else {
                        "profile_song_corner_download"
                    };
                    row = row.child(
                        div()
                            .id(("profile-song-download", id))
                            .absolute()
                            .left(px(st::PLAYLIST_ICON_LEFT
                                + st::PLAYLIST_THUMB
                                + st::PLAYLIST_CORNER_SKIP
                                - st::PLAYLIST_CORNER))
                            .top(px(st::PLAYLIST_ICON_TOP
                                + st::PLAYLIST_THUMB
                                + st::PLAYLIST_CORNER_SKIP
                                - st::PLAYLIST_CORNER))
                            .size(px(st::PLAYLIST_CORNER))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(colors[0]))
                            .bg(rgb(colors[3]))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.icons.kit[icon].render_tinted(colors[4]))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.music_command(if loading { "cancel" } else { "download" }, id);
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    );
                }
                if track.cover && !self.login.profile_music_covers.contains_key(&id) {
                    let (peer, generation) = (list.peer, list.generation);
                    let requests = self.profile.playlist.requests.clone();
                    let sender = self
                        .login
                        .native
                        .as_ref()
                        .map(|backend| backend.artwork_requests());
                    row = row.child(
                        gpui::canvas(
                            move |bounds, window, _| {
                                let intersect = bounds.intersect(&window.content_mask().bounds);
                                if intersect.size.width <= px(0.) || intersect.size.height <= px(0.)
                                {
                                    return;
                                }
                                let mut requests = requests.borrow_mut();
                                if requests
                                    .get(&id)
                                    .is_none_or(|time| time.elapsed().as_secs_f32() > 2.)
                                {
                                    if sender.as_ref().is_some_and(|sender| {
                                        sender
                                            .try_send(
                                                format!(
                                                    "peer_music:{peer}|{generation}|cover|{id}\n"
                                                )
                                                .into_bytes(),
                                            )
                                            .is_ok()
                                    }) {
                                        requests.insert(id, Instant::now());
                                    }
                                }
                            },
                            |_, _, _, _| (),
                        )
                        .absolute()
                        .inset_0(),
                    );
                }
                rows = rows.child(
                    self.ripple_row(format!("profile-song-{id}"), row, cx)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.music_command("toggle", id);
                            cx.stop_propagation();
                            cx.notify();
                        })),
                );
            }
            if list.tracks.is_empty() {
                rows = rows.child(
                    div()
                        .p(px(24.))
                        .text_center()
                        .text_color(rgb(colors[2]))
                        .child(empty),
                );
            }
            if !list.done
                && (!list.known || list.total < 0 || list.tracks.len() < (list.total as usize))
                && !list.tracks.is_empty()
            {
                let (peer, generation) = (list.peer, list.generation);
                let more = self.profile.playlist.more.clone();
                let sender = self
                    .login
                    .native
                    .as_ref()
                    .map(|backend| backend.artwork_requests());
                rows = rows.child(
                    div().h(px(st::PLAYLIST_ROW_HEIGHT)).relative().child(
                        gpui::canvas(
                            move |bounds, window, _| {
                                let intersect = bounds.intersect(&window.content_mask().bounds);
                                if intersect.size.height > px(0.)
                                    && more
                                        .get()
                                        .is_none_or(|time| time.elapsed().as_secs_f32() > 1.)
                                {
                                    if sender.as_ref().is_some_and(|sender| {
                                        sender
                                            .try_send(
                                                format!("peer_music:{peer}|{generation}|more\n")
                                                    .into_bytes(),
                                            )
                                            .is_ok()
                                    }) {
                                        more.set(Some(Instant::now()));
                                    }
                                }
                            },
                            |_, _, _, _| (),
                        )
                        .absolute()
                        .inset_0(),
                    ),
                );
            }
        } else {
            rows = rows.child(
                div()
                    .p(px(24.))
                    .text_center()
                    .text_color(rgb(colors[2]))
                    .child(empty),
            );
        }
        let body = div()
            .id("profile-playlist-scroll")
            .w_full()
            .max_h(px((self.profile_layer_height()
                - st::PLAYLIST_HEADER
                - st::CHOICE_RADIUS)
                .max(0.)))
            .overflow_y_scroll()
            .track_scroll(&self.profile.playlist.scroll)
            .child(rows);
        let panel = div()
            .w(px(width))
            .max_h(px(self.profile_layer_height()))
            .rounded(px(st::CHOICE_RADIUS))
            .overflow_hidden()
            .occlude()
            .bg(rgb(colors[0]))
            .text_color(rgb(colors[1]))
            .opacity(opacity)
            .child(header)
            .child(body)
            .child(div().h(px(st::CHOICE_RADIUS)));
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(layer_top(self.viewport_height)))
            .child(
                div()
                    .id("profile-playlist-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.close_user_profile();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(text: &str) -> String {
        text.as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
    #[test]
    fn saved_music_keeps_ids_order_source_text_and_rejects_bad_rows() {
        let row = format!(
            "9007199254740993\t{}\t{}\t{}\t0\t1\t0\t0\t0\t1",
            hex("Artist"),
            hex(" – Track"),
            hex("02:00, 120 KB")
        );
        let wire = format!(
            "42|7|1|0|12|{}|{}|17212b,ffffff,708499,5288c1,ffffff,00000066|{}",
            hex("Music"),
            hex("Empty"),
            hex(&row)
        );
        let list = List::decode(&wire).unwrap();
        assert_eq!(list.peer, 42);
        assert_eq!(list.generation, 7);
        assert!(!list.done);
        assert_eq!(list.tracks[0].id, 9007199254740993);
        assert_eq!(list.tracks[0].prefix, "Artist");
        assert_eq!(list.tracks[0].title, " – Track");
        assert!(List::decode(&wire.replace("|1|0|12|", "|x|0|12|")).is_none());
        assert!(List::decode(&wire.replace(&hex(&row), &hex(&format!("{row}\n{row}")))).is_none());
        assert!(
            List::decode(&wire.replace(
                &hex(&row),
                &hex(&row.replace("\t0\t1\t0\t0\t0\t1", "\t0\t1\t0\t1001\t0\t1"))
            ))
            .is_none()
        );
        assert!(decode_cover("").is_none());
        assert!(decode_cover("abcdef").is_none());
    }
}
