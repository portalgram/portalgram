use crate::{
    Welcome,
    ui::{metrics as st, raster::Raster},
};
use gpui::{
    Context, Div, FontWeight, Window, div, linear_color_stop, linear_gradient, prelude::*, px, rgb,
    rgba,
};
use std::{collections::BTreeMap, sync::Arc, time::Instant};
pub(crate) mod animation;
mod cover;
pub mod gifts;
mod music;
pub mod playlist;
mod rating;

fn layer_top(height: f32) -> f32 {
    (height / 24.)
        .floor()
        .clamp(st::PROFILE_LAYER_TOP_MIN, st::PROFILE_LAYER_TOP_MAX)
}

impl Welcome {
    fn profile_width(&self) -> f32 {
        st::PROFILE_WIDTH.min((self.viewport_width - 2. * st::PROFILE_LAYER_MARGIN).max(0.))
    }

    fn profile_layer_height(&self) -> f32 {
        (self.viewport_height - 2. * layer_top(self.viewport_height)).max(0.)
    }
}

pub struct Field {
    pub id: String,
    pub title: String,
    pub value: String,
    pub icon: String,
}
pub struct Profile {
    pub peer: u64,
    pub fields: Vec<Field>,
    pub values: BTreeMap<String, String>,
    avatar_data: String,
    pub avatar: Arc<Raster>,
}
impl Profile {
    pub fn text(&self, id: &str) -> String {
        self.values.get(id).cloned().unwrap_or_default()
    }
    fn rgb(&self, id: &str, fallback: u32) -> u32 {
        self.values
            .get(id)
            .and_then(|value| u32::from_str_radix(value, 16).ok())
            .filter(|value| *value <= 0xffffff)
            .unwrap_or(fallback)
    }
    fn rgba(&self, id: &str, fallback: u32) -> u32 {
        let alpha = self
            .values
            .get(&format!("{id}_alpha"))
            .and_then(|value| value.parse::<u8>().ok())
            .unwrap_or(255);
        (self.rgb(id, fallback) << 8) | u32::from(alpha)
    }
    pub fn decode(data: &str, old: Option<&Self>) -> Option<Self> {
        let (peer, data) = data.split_once('|')?;
        let peer = peer.parse::<u64>().ok().filter(|id| *id != 0)?;
        let bytes = crate::codec::unhex_limited(data, 2 * 1024 * 1024)?;
        let text = String::from_utf8(bytes).ok()?;
        let decode = |hex: &str| String::from_utf8(crate::codec::unhex_limited(hex, 65536)?).ok();
        let mut values = BTreeMap::new();
        let mut fields = Vec::new();
        let mut avatar_data = String::new();
        for line in text.lines().take(128) {
            let mut cells = line.split('\t');
            let id = cells.next()?.to_owned();
            let title = cells.next()?;
            if id == "avatar" {
                avatar_data = title.into();
            } else if let Some(value) = cells.next() {
                fields.push(Field {
                    id,
                    title: decode(title)?,
                    value: decode(value)?,
                    icon: cells.next()?.into(),
                });
            } else {
                values.insert(id, decode(title)?);
            }
        }
        values
            .get("id")?
            .parse::<u64>()
            .ok()
            .filter(|id| *id != 0)?;
        let avatar = if let Some(old) =
            old.filter(|old| old.peer == peer && old.avatar_data == avatar_data)
        {
            old.avatar.clone()
        } else {
            Arc::new(Raster::decode(&crate::codec::unhex_limited(
                &avatar_data,
                1024 * 1024,
            )?)?)
        };
        Some(Self {
            peer,
            fields,
            values,
            avatar_data,
            avatar,
        })
    }
}

#[derive(Default)]
pub struct State {
    playlist: playlist::View,
    backdrop: std::cell::RefCell<Option<gpui::Entity<cover::Backdrop>>>,
    music: music::Motion,
    gifts: gifts::GiftViews,
    gift_requests: std::rc::Rc<std::cell::RefCell<BTreeMap<u32, Instant>>>,
    pub peer: Option<u64>,
    opened: Option<Instant>,
    closing: Option<Instant>,
    rating: Option<Instant>,
    scroll: gpui::ScrollHandle,
    rating_closing: Option<Instant>,
}
impl State {
    pub fn sync(&mut self, profile: Option<&Profile>) {
        if let Some(profile) =
            profile.filter(|profile| Some(profile.peer) == self.peer && self.closing.is_none())
        {
            let initial = self.opened.is_none();
            self.music.sync(profile, initial);
            self.opened.get_or_insert_with(Instant::now);
        }
    }
    pub fn tick(&mut self) {
        self.playlist.tick();
        self.gifts.tick();
        if self
            .rating_closing
            .is_some_and(|time| time.elapsed().as_secs_f32() >= 0.2)
        {
            self.rating = None;
            self.rating_closing = None;
        }
    }
    pub fn visible(&self) -> bool {
        self.peer.is_some()
            && self
                .closing
                .is_none_or(|start| start.elapsed().as_secs_f32() < 0.2)
    }
}
impl Welcome {
    pub(crate) fn open_my_profile(&mut self) {
        if let Some(peer) = self
            .login
            .profile
            .as_ref()
            .and_then(|profile| profile.peer)
            .or_else(|| {
                self.login
                    .known_chats
                    .values()
                    .find(|chat| chat.saved)
                    .map(|chat| chat.id)
            })
        {
            self.open_user_profile(peer);
        }
    }
    pub(crate) fn open_user_profile(&mut self, peer: u64) {
        self.profile.peer = Some(peer);
        self.profile.opened = None;
        self.profile.music = music::Motion::default();
        self.profile.backdrop.borrow_mut().take();
        self.profile.closing = None;
        self.profile.rating = None;
        self.profile.gifts = gifts::GiftViews::default();
        self.profile.playlist = playlist::View::default();
        self.profile.rating_closing = None;
        self.profile.scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.login.command(&format!("peer_profile:open:{peer}"));
    }
    pub(crate) fn close_user_profile(&mut self) {
        self.profile.rating = None;
        self.profile.rating_closing = None;
        self.profile.closing.get_or_insert_with(Instant::now);
        self.login.command("peer_profile:close");
    }
    fn profile_action(&mut self, action: &str) {
        if action == "posts" {
            self.toast = Some(Instant::now());
        } else if let Some(peer) = self.profile.peer {
            self.login
                .command(&format!("peer_profile:action:{peer}|{action}"));
            if action == "gifts" {
                self.profile.gifts.open();
            } else if action == "music" {
                self.login.profile_music = None;
                self.login.profile_music_covers.clear();
                self.profile.playlist.open();
            } else if action != "mute" {
                self.close_user_profile();
            }
        }
    }
    pub(crate) fn user_profile_key(&mut self, key: &str) {
        if self.profile.playlist.visible() {
            if key == "escape" {
                self.close_profile_playlist();
            } else {
                self.profile.playlist.scroll_key(key, self.viewport_height);
            }
            return;
        }
        if self.profile.gifts.visible() {
            if key == "escape" {
                if self.profile.gifts.selected.is_some() {
                    self.profile.gifts.close_detail();
                } else {
                    self.profile.gifts.close();
                }
            }
            return;
        }
        if self.profile.rating.is_some() {
            if matches!(key, "enter" | "escape") {
                self.close_profile_rating();
            }
            return;
        }
        let delta = match key {
            "up" => 40.,
            "down" => -40.,
            "pageup" => self.viewport_height * 0.8,
            "pagedown" => -self.viewport_height * 0.8,
            "home" => f32::MAX,
            "end" => -f32::MAX,
            _ => 0.,
        };
        if delta != 0. {
            let y = (f32::from(self.profile.scroll.offset().y) + delta)
                .clamp(-f32::from(self.profile.scroll.max_offset().y), 0.);
            self.profile.scroll.set_offset(gpui::point(px(0.), px(y)));
        }
        if key == "escape" {
            self.close_user_profile();
        }
    }
    fn profile_row(
        &self,
        id: String,
        title: String,
        icon: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let mut row = div()
            .id(gpui::SharedString::from(format!("profile-row-{id}")))
            .relative()
            .w_full()
            .h(px(st::PROFILE_ROW_HEIGHT))
            .pl(px(if icon.is_empty() {
                st::PROFILE_MAIN_TEXT
            } else {
                st::PROFILE_ROW_TEXT
            }))
            .pr(px(8.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(|style| style.bg(rgb(self.color(0x202b36))))
            .text_size(px(13.))
            .text_color(rgb(self.color(if id == "contact" && icon.is_empty() {
                0x6ab3f6
            } else if id == "block" {
                0xe85a5a
            } else {
                0xf5f5f5
            })));
        if let Some(image) = self.icons.kit.get(icon) {
            let inset = if matches!(icon, "profile_gifts" | "create_poll") {
                4.
            } else {
                0.
            };
            row = row.child(
                image
                    .render()
                    .absolute()
                    .left(px(st::PROFILE_ROW_ICON + inset))
                    .top(px((st::PROFILE_ROW_HEIGHT - image.dimensions().1) / 2.)),
            );
        }
        let action = id.clone();
        self.ripple_row(
            format!("profile-row-{id}"),
            row.child(div().flex_1().min_w_0().truncate().child(title)),
            cx,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.profile_action(&action);
            cx.stop_propagation();
            cx.notify();
        }))
    }
    fn profile_copy_link(
        &self,
        id: String,
        value: String,
        username: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let link = div()
            .id(gpui::SharedString::from(id.clone()))
            .max_w_full()
            .min_w_0()
            .relative()
            .overflow_hidden()
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(rgb(self.color(if username || id == "profile-user-id" {
                0x6ab3f6
            } else {
                0xf5f5f5
            })))
            .child(value.clone());
        self.ripple_rounded(
            id,
            link,
            st::CHOICE_RADIUS,
            self.color(0x6ab3f6),
            st::PROFILE_ACTION_RIPPLE_ALPHA,
            cx,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.copy_profile_text(&value, username, cx);
            cx.stop_propagation();
            cx.notify();
        }))
    }
    fn copy_profile_text(&mut self, value: &str, username: bool, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value.to_owned()));
        self.login.notice = Some((
            Instant::now(),
            self.dialog_text(
                if username {
                    "username_copied"
                } else {
                    "copied"
                },
                "Copied to clipboard",
            ),
        ));
    }
    pub(crate) fn user_profile_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.profile.visible() {
            return div();
        }
        let Some(profile) = self
            .login
            .user_profile
            .as_ref()
            .filter(|profile| Some(profile.peer) == self.profile.peer)
        else {
            return div();
        };
        let opacity = self
            .profile
            .closing
            .map(|time| 1. - (time.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or_else(|| {
                (self.profile.opened.unwrap().elapsed().as_secs_f32() / 0.2).min(1.)
            });
        if opacity < 1. {
            window.request_animation_frame();
        }
        let mut cover = div()
            .relative()
            .rounded_t(px(st::CHOICE_RADIUS))
            .h(px(st::PROFILE_COVER_HEIGHT + self.profile.music.reserve()))
            .overflow_hidden()
            .flex_shrink_0()
            .w_full()
            .bg(rgb(profile.rgb("cover_bg", self.color(0x17212b))))
            .child(self.profile_background(profile, cx))
            .child(
                profile
                    .avatar
                    .render(
                        st::PROFILE_PHOTO_SIZE,
                        st::PROFILE_PHOTO_SIZE,
                        self.display_scale,
                    )
                    .rounded_full()
                    .absolute()
                    .top(px(st::PROFILE_PHOTO_TOP))
                    .left(gpui::relative(0.5))
                    .ml(px(-st::PROFILE_PHOTO_SIZE / 2.)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(st::PROFILE_TITLE_TOP))
                    .w_full()
                    .text_center()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(profile.rgb("cover_fg", self.color(0xf5f5f5))))
                    .child(profile.text("name")),
            )
            .child(
                div()
                    .id("profile-rating")
                    .absolute()
                    .top(px(st::PROFILE_STATUS_TOP))
                    .w_full()
                    .h(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(rgba(profile.rgba(
                        "cover_status",
                        self.color(if profile.text("online") == "1" {
                            0x6ab3f6
                        } else {
                            0x708499
                        }),
                    )))
                    .when_some(
                        rating::Rating::decode(&profile.text("rating")),
                        |row, rating| {
                            row.child(
                                div()
                                    .relative()
                                    .w(px(if rating.level < 0 { 22. } else { 24. }))
                                    .h(px(18.))
                                    .cursor_pointer()
                                    .child(
                                        self.icons.kit[&*rating.shape()]
                                            .render()
                                            .absolute()
                                            .left(px(if rating.level < 0 { 2. } else { -4. }))
                                            .top(px(if rating.level < 0 { 1. } else { -4. })),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(-4.))
                                            .top(px(-4.))
                                            .size(px(26.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(9.))
                                            .line_height(px(26.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(self.color(0x5288c1)))
                                            .child(if rating.level < 0 {
                                                String::new()
                                            } else {
                                                rating.level.to_string()
                                            }),
                                    ),
                            )
                        },
                    )
                    .child(profile.text("status"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        if view
                            .login
                            .user_profile
                            .as_ref()
                            .is_some_and(|profile| profile.values.contains_key("rating"))
                        {
                            view.profile.rating = Some(Instant::now());
                            view.profile.rating_closing = None;
                            cx.notify();
                        }
                        cx.stop_propagation();
                    })),
            );
        let collectible = profile.text("collectible");
        if !collectible.is_empty() {
            cover = cover.child(
                div()
                    .absolute()
                    .top(px(st::PROFILE_PHOTO_TOP + st::PROFILE_PHOTO_SIZE - 12.))
                    .w_full()
                    .text_center()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .child(collectible),
            );
        }
        let close = div()
            .id("user-profile-close")
            .relative()
            .absolute()
            .top(px(6.))
            .right(px(6.))
            .size(px(40.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(
                self.icons.kit["profile_close"]
                    .render_tinted(profile.rgb("action_fg", self.color(0xf5f5f5))),
            );
        cover = cover.child(
            self.ripple_icon("profile-close".into(), close, (20., 20.), 40., cx)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.close_user_profile();
                    cx.stop_propagation();
                    cx.notify();
                })),
        );
        let mut actions = div()
            .absolute()
            .top(px(st::PROFILE_COVER_HEIGHT
                - st::PROFILE_ACTION_BOTTOM
                - st::PROFILE_ACTION_HEIGHT))
            .left(px(st::PROFILE_ACTION_SIDE))
            .right(px(st::PROFILE_ACTION_SIDE))
            .flex()
            .gap(px(st::PROFILE_ACTION_GAP));
        let action_rows = if profile.text("self") == "1" {
            vec![
                ("self_photo", "profile_set_photo"),
                ("self_story", "profile_add_story"),
                ("self_edit", "profile_edit_info"),
            ]
        } else {
            vec![
                ("chat", "profile_message"),
                (
                    "mute",
                    if profile.text("muted") == "1" {
                        "profile_unmute"
                    } else {
                        "profile_mute"
                    },
                ),
                ("call", "profile_call"),
                ("more", "profile_more"),
            ]
        };
        for (id, icon) in action_rows {
            if (id == "call" && profile.text("calls") != "1")
                || (id == "self_story" && profile.text(id).is_empty())
            {
                continue;
            }
            let button = div()
                .id(gpui::SharedString::from(format!("profile-action-{id}")))
                .relative()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .h(px(st::PROFILE_ACTION_HEIGHT))
                .rounded(px(st::CHOICE_RADIUS))
                .bg(rgb(profile.rgb("action_bg", self.color(0x202b36))))
                .cursor_pointer()
                .text_color(rgb(profile.rgb("action_fg", self.color(0xf5f5f5))))
                .child(
                    div()
                        .absolute()
                        .top(px(st::PROFILE_ACTION_ICON_TOP))
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            self.icons.kit[icon]
                                .render_tinted(profile.rgb("action_fg", self.color(0xf5f5f5))),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(st::PROFILE_ACTION_TEXT_TOP))
                        .left(px(st::PROFILE_ACTION_TEXT_PADDING))
                        .right(px(st::PROFILE_ACTION_TEXT_PADDING))
                        .text_center()
                        .truncate()
                        .text_size(px(11.))
                        .line_height(px(15.))
                        .child(profile.text(id)),
                );
            actions = actions.child(
                self.ripple_rounded(
                    format!("profile-action-{id}"),
                    button,
                    st::CHOICE_RADIUS,
                    profile.rgb("action_fg", self.color(0xf5f5f5)),
                    st::PROFILE_ACTION_RIPPLE_ALPHA,
                    cx,
                )
                .on_click(cx.listener(
                    move |view, event: &gpui::ClickEvent, _, cx| {
                        if id == "more" {
                            if let Some(peer) = view.profile.peer {
                                view.open_chat_context(peer, event.position());
                            }
                        } else {
                            view.profile_action(id);
                        }
                        cx.stop_propagation();
                        cx.notify();
                    },
                )),
            );
        }
        cover = cover
            .child(actions)
            .child(self.profile_music(profile, window, cx));
        let mut details = div().flex().flex_col().w_full().py(px(8.));
        for (index, field) in profile
            .fields
            .iter()
            .filter(|field| {
                !field.id.starts_with("media_")
                    && !field.id.starts_with("rating_")
                    && field.id != "groups"
            })
            .enumerate()
        {
            details = details.child(
                div()
                    .px(px(24.))
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(self.profile_copy_link(
                        format!("profile-field-{index}"),
                        field.value.clone(),
                        field.id == "username",
                        cx,
                    ))
                    .child(
                        div()
                            .mt(px(3.))
                            .text_size(px(13.))
                            .text_color(rgb(self.color(0x708499)))
                            .child(field.title.clone()),
                    ),
            );
        }
        details = details.child(
            div()
                .px(px(24.))
                .py(px(10.))
                .flex()
                .flex_col()
                .items_start()
                .child(self.profile_copy_link(
                    "profile-user-id".into(),
                    profile.text("id"),
                    false,
                    cx,
                ))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(self.color(0x708499)))
                        .child(if profile.text("dc").is_empty() {
                            self.custom_text("DC аватарки неизвестен", "Avatar DC: unknown")
                        } else {
                            format!("DC {}", profile.text("dc"))
                        }),
                ),
        );
        if profile.text("self") != "1" && profile.text("contact") != "1" {
            details = details.child(self.profile_row(
                "contact".into(),
                profile.text("contact_action"),
                "",
                cx,
            ));
        }
        let mut tabs = div().w_full().py(px(8.)).flex().flex_col();
        if profile.text("posts_count").parse::<i32>().unwrap_or(0) > 0 {
            tabs = tabs.child(self.profile_row(
                "posts".into(),
                profile.text("posts"),
                "profile_posts",
                cx,
            ));
        }
        if profile.text("gift_count").parse::<u64>().unwrap_or(0) > 0 {
            tabs = tabs.child(self.profile_row(
                "gifts".into(),
                profile.text("gifts"),
                "profile_gifts",
                cx,
            ));
        }
        for field in profile
            .fields
            .iter()
            .filter(|field| field.id.starts_with("media_") || field.id == "groups")
        {
            let title = if field.value.is_empty() {
                field.title.clone()
            } else {
                format!("{} {}", field.value, field.title)
            };
            tabs = tabs.child(self.profile_row(field.id.clone(), title, &field.icon, cx));
        }
        if profile.text("contact") == "1" && profile.text("self") != "1" {
            tabs = tabs.child(self.profile_row(
                "contact".into(),
                profile.text("contact_action"),
                "profile_edit",
                cx,
            ));
            tabs = tabs.child(self.profile_row(
                "delete_contact".into(),
                profile.text("delete_contact"),
                "profile_delete",
                cx,
            ));
        }
        if profile.text("self") != "1" && !profile.text("block").is_empty() {
            tabs = tabs.child(self.profile_row(
                "block".into(),
                profile.text("block"),
                "profile_block",
                cx,
            ));
        }
        let content = div().flex().flex_col().w_full().child(cover);
        let body = div()
            .id("profile-scroll")
            .w_full()
            .rounded(px(st::CHOICE_RADIUS))
            .max_h(px(self.profile_layer_height()))
            .overflow_y_scroll()
            .track_scroll(&self.profile.scroll)
            .child(content)
            .child(details)
            .child(div().h(px(8.)).bg(rgb(self.color(0x101921))))
            .child(tabs);
        let panel = div()
            .id("user-profile-panel")
            .w(px(self.profile_width()))
            .max_h(px(self.profile_layer_height()))
            .flex()
            .flex_col()
            .bg(rgb(self.color(0x17212b)))
            .rounded(px(st::CHOICE_RADIUS))
            .overflow_hidden()
            .occlude()
            .opacity(
                opacity
                    * if self.profile.playlist.visible() {
                        1. - self.profile.playlist.opacity()
                    } else if self.profile.gifts.visible() {
                        1. - self.profile.gifts.opacity()
                    } else {
                        1.
                    },
            )
            .child(body);
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(layer_top(self.viewport_height)))
            .child(
                div()
                    .id("profile-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x00000066))
                    .opacity(opacity)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.close_user_profile();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(panel)
            .child(self.profile_rating(window, cx))
            .child(self.profile_gifts_layer(window, cx))
            .child(self.profile_playlist(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_layer_uses_source_top_anchor_at_different_window_heights() {
        assert_eq!(layer_top(300.), st::PROFILE_LAYER_TOP_MIN);
        assert_eq!(layer_top(800.), 33.);
        assert_eq!(layer_top(1200.), st::PROFILE_LAYER_TOP_MAX);
    }
    #[test]
    fn profile_snapshot_preserves_integer_ids_and_reuses_avatars() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let hex = |bytes: &[u8]| {
            bytes
                .iter()
                .map(|value| format!("{value:02x}"))
                .collect::<String>()
        };
        let payload = format!(
            "id\t{}\nname\t{}\navatar\t{}\nusername\t{}\t{}\t\nusername\t{}\t{}\t",
            hex(b"9007199254740993"),
            hex(b"Test user"),
            hex(png.get_ref()),
            hex(b"Username"),
            hex(b"@first"),
            hex(b"Username"),
            hex(b"@second")
        );
        let wire = format!("9007199254740993|{}", hex(payload.as_bytes()));
        let a = Profile::decode(&wire, None).unwrap();
        let b = Profile::decode(&wire, Some(&a)).unwrap();
        assert_eq!(a.peer, 9007199254740993);
        assert_eq!(a.text("id"), "9007199254740993");
        assert_eq!(a.fields.len(), 2);
        assert!(Arc::ptr_eq(&a.avatar, &b.avatar));
        assert!(Profile::decode("0|", Some(&a)).is_none());
        assert!(Profile::decode("1|zz", None).is_none());
    }
}
