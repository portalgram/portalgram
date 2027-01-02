#![windows_subsystem = "windows"]
mod backend;
mod caption;
mod chats;
mod codec;
mod context_menu;
mod countries;
mod emoji;
mod folders;
mod form;
mod history;
mod inline_assets;
mod login;
mod menu;
mod picker;
mod platform;
mod profile;
mod qr;
mod screens;
mod search;
mod settings;
mod ui;
use login::{Login, Page};
mod welcome;

use gpui::{
    App, Bounds, Context, FontWeight, Image, ImageFormat, Window, WindowBounds, WindowOptions, div,
    img, linear_color_stop, linear_gradient, prelude::*, px, rgb, size,
};
use std::sync::Arc;
use welcome::{Cover, Metrics, pg_content_top, pg_cover};

struct Welcome {
    picker: picker::State,
    sticker_pack: picker::pack::State,
    profile: profile::State,
    search: search::State,
    preferences_page: Option<&'static str>,
    navigation: ui::history_navigation::Navigation,
    media_players: std::cell::RefCell<
        std::collections::BTreeMap<(u64, i64, bool), gpui::Entity<ui::player::PlayerView>>,
    >,
    media: ui::media::State,
    artwork_views: std::cell::RefCell<
        std::collections::BTreeMap<(u64, i64), gpui::Entity<ui::artwork::Artwork>>,
    >,
    form: form::State,
    context: context_menu::State,
    round_seek: Option<ui::round::Seek>,
    display_scale: f32,
    viewport_width: f32,
    viewport_height: f32,
    theme: ui::theme_transition::Transition,
    previous_field_height: f32,
    background_size: (u32, u32),
    illustration_shown: bool,
    illustration_played: bool,
    sending: Vec<ui::sending::Flight>,
    send_nonce: u64,
    settings: settings::State,
    ripples: Vec<ui::ripple::Ripple>,
    history_scroll: gpui::ScrollHandle,
    caret_since: std::time::Instant,
    caret_lit: bool,
    read: Option<(u64, i64)>,
    login: Login,
    focus: gpui::FocusHandle,
    icons: ui::icons::Icons,
    toast: Option<std::time::Instant>,
    graphics: Vec<Arc<Image>>,
}

impl Welcome {
    fn color(&self, color: u32) -> u32 {
        self.login.palette.get(&color).copied().unwrap_or(color)
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
                if this
                    .update(cx, |view, cx| {
                        if view.theme.finished() {
                            view.cancel_theme_transition();
                            cx.notify();
                        }
                        view.media.synchronize(
                            view.login.selected_chat,
                            view.login.page == Page::Chats,
                            cx,
                        );
                        if view.media.poll(cx) {
                            cx.notify();
                        }
                        view.media_players
                            .borrow_mut()
                            .retain(|(peer, id, viewer), _| {
                                Some(*peer) == view.login.selected_chat
                                    && view.media_source((*peer, *id)).is_some()
                                    && if *viewer {
                                        view.media
                                            .viewer
                                            .as_ref()
                                            .is_some_and(|shown| shown.key == (*peer, *id))
                                    } else {
                                        view.login.messages.iter().any(|message| message.id == *id)
                                    }
                            });
                        if view.login.page == Page::Chats
                            && (view.login.selected_chat.is_some() || view.login.search_focused)
                        {
                            let lit = (view.caret_since.elapsed().as_millis() / 500) % 2 == 0;
                            if view.caret_lit != lit {
                                view.caret_lit = lit;
                                cx.notify();
                            }
                        }
                        if view.login.native.is_some() {
                            let revision = view.login.revision;
                            let old_count = view.login.messages.len();
                            if view.login.poll() {
                                view.login.menu = false;
                            }
                            if let Some((peer, id, false)) = view.login.history_position.take() {
                                if view.login.selected_chat == Some(peer)
                                    && view
                                        .navigation
                                        .pending
                                        .is_some_and(|(target, _)| target == id)
                                {
                                    view.cancel_history_navigation();
                                }
                            }
                            if view.navigation.pending.is_some_and(|(_, since)| {
                                view.login
                                    .notice
                                    .as_ref()
                                    .is_some_and(|(at, _)| *at >= since)
                            }) {
                                view.cancel_history_navigation();
                            }
                            for data in std::mem::take(&mut view.login.media_data) {
                                view.media.worker.submit(data);
                            }
                            if revision != view.login.revision {
                                let selected = view.login.selected_chat;
                                view.artwork_views.borrow_mut().retain(|(peer, id), _| {
                                    Some(*peer) == selected
                                        && view
                                            .login
                                            .messages
                                            .iter()
                                            .any(|message| message.id == *id && message.artwork)
                                });
                            }
                            view.synchronize_sending();
                            if let Some(data) = view.login.context_data.take() {
                                view.context.receive(&data);
                            }
                            if let Some(data) = view.login.form_data.take() {
                                view.form.receive(&data);
                            }
                            if view.login.native.is_none() || view.login.page != Page::Chats {
                                view.form.reset();
                                view.context.close();
                            }
                            if old_count != view.login.messages.len()
                                && !view.login.loading_older
                                && !view.navigating_history()
                            {
                                view.history_scroll.scroll_to_bottom();
                            }
                            if old_count != view.login.messages.len() {
                                view.login.loading_older = false;
                            }
                            if revision != view.login.revision {
                                cx.notify();
                            }
                        }
                        let visible = (view.form.visible(), view.context.visible());
                        view.login.retired_images.extend(view.form.take_retired());
                        view.login
                            .retired_images
                            .extend(view.context.take_retired());
                        for image in std::mem::take(&mut view.login.retired_images) {
                            cx.drop_image(image, None);
                        }
                        if visible != (view.form.visible(), view.context.visible()) {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let graphics = [
            include_bytes!(concat!(env!("OUT_DIR"), "/left.png")).as_slice(),
            include_bytes!(concat!(env!("OUT_DIR"), "/right.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/plane_trace.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/plane_inner.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/plane_outer.png")),
            include_bytes!(concat!(env!("OUT_DIR"), "/plane_top.png")),
        ]
        .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
        .into();
        let mut login = Login::new();
        login.resume();
        Self {
            picker: picker::State::default(),
            sticker_pack: picker::pack::State::default(),
            profile: profile::State::default(),
            search: search::State::default(),
            preferences_page: None,
            navigation: ui::history_navigation::Navigation::default(),
            media_players: std::cell::RefCell::new(std::collections::BTreeMap::new()),
            media: ui::media::State::default(),
            artwork_views: std::cell::RefCell::new(std::collections::BTreeMap::new()),
            form: form::State::default(),
            context: context_menu::State::default(),
            round_seek: None,
            display_scale: 1.,
            viewport_width: 800.,
            viewport_height: 624.,
            theme: ui::theme_transition::Transition::default(),
            previous_field_height: ui::metrics::FIELD_HEIGHT,
            background_size: (0, 0),
            illustration_shown: false,
            illustration_played: false,
            settings: settings::State::new(),
            sending: Vec::new(),
            send_nonce: 0,
            ripples: Vec::new(),
            graphics,
            icons: ui::icons::Icons::new(),
            toast: None,
            history_scroll: gpui::ScrollHandle::new(),
            caret_since: std::time::Instant::now(),
            caret_lit: true,
            read: None,
            login,
            focus,
        }
    }
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.login.notification_session_reset) {
            self.preferences_page = None;
            self.settings.reset_notification_session();
            self.context.close();
        }
        self.profile.tick();
        self.sync_search();
        self.sync_picker();
        self.sync_sticker_pack();
        self.sync_notification_dialog();
        self.sync_inline_assets(cx);
        self.profile.sync(self.login.user_profile.as_ref());
        self.sync_profile_gifts();
        self.sync_profile_playlist();
        if self.login.page != Page::Chats {
            self.search = search::State::default();
            self.profile = profile::State::default();
        }
        self.icons
            .set_palette(&self.login.palette, window.is_window_active());
        if window.is_window_active() && self.login.native_visible {
            if let Some(backend) = self.login.native.as_mut() {
                if backend.send("portal").is_ok() {
                    self.login.native_visible = false;
                }
            }
        }
        self.display_scale = window.scale_factor();
        self.viewport_width = f32::from(window.viewport_size().width);
        self.viewport_height = f32::from(window.viewport_size().height);
        self.icons.set_scale(window.scale_factor());
        if !window.is_window_active() {
            self.context.close();
            self.release_ripples();
        }
        let field_height = self.compose_field_height(window);
        if field_height != self.previous_field_height {
            let distance = self.history_scroll.offset().y + self.history_scroll.max_offset().y;
            if f32::from(distance).abs() <= 1. {
                self.history_scroll.scroll_to_bottom();
            }
            self.previous_field_height = field_height;
        }
        let background_size = (
            (f32::from(window.viewport_size().width)
                - self.content_left()
                - self.picker_background_reserved())
            .max(1.)
            .round() as u32,
            (f32::from(window.viewport_size().height) - caption::HEIGHT as f32)
                .max(1.)
                .round() as u32,
        );
        if self.login.page == Page::Chats
            && !self.login.loading_dialogs
            && background_size != self.background_size
        {
            if self.login.native.as_mut().is_some_and(|backend| {
                backend
                    .send(&format!(
                        "background:{}|{}",
                        background_size.0, background_size.1
                    ))
                    .is_ok()
            }) {
                self.background_size = background_size;
            }
        }
        if self.login.page != Page::Chats {
            self.background_size = (0, 0);
        }
        let illustration_shown =
            self.settings.shown && self.settings.page == settings::Page::Folders;
        if illustration_shown != self.illustration_shown {
            if let Some(backend) = self.login.native.as_mut() {
                if backend
                    .send(if illustration_shown {
                        "illustration:filters"
                    } else {
                        "illustration:stop"
                    })
                    .is_ok()
                {
                    self.illustration_shown = illustration_shown;
                    self.illustration_played = false;
                    if illustration_shown {
                        if let Some(old) = self.login.illustration.take() {
                            self.login.retired_images.push(old);
                        }
                    }
                }
            }
        }
        if self.illustration_shown && !self.illustration_played && self.settings.page_settled() {
            if let Some(backend) = self.login.native.as_mut() {
                if backend.send("illustration:play").is_ok() {
                    self.illustration_played = true;
                }
            }
        }
        self.animate_ripples(window);
        self.animate_history_navigation(window);
        if self.sending_animating() {
            self.history_scroll.scroll_to_bottom();
            window.request_animation_frame();
        }
        self.settings.restore_icon(window.scale_factor());
        let preferences_page = match (self.login.page == Page::Chats && self.settings.shown)
            .then_some(self.settings.page)
        {
            Some(settings::Page::Notifications) => Some("preferences:notifications"),
            Some(settings::Page::Reactions) => Some("preferences:reactions"),
            Some(settings::Page::NotificationType(0)) => Some("notification:open:private"),
            Some(settings::Page::NotificationType(1)) => Some("notification:open:groups"),
            Some(settings::Page::NotificationType(_)) => Some("notification:open:channels"),
            _ => None,
        };
        if preferences_page != self.preferences_page {
            self.login
                .command(preferences_page.unwrap_or("preferences:close"));
            self.preferences_page = preferences_page;
        }
        if self.login.night_changed.elapsed().as_secs_f32() < 0.12 {
            window.request_animation_frame();
        }
        if self.login.menu_changed.elapsed().as_secs_f32() < 0.2 {
            window.request_animation_frame();
        }
        if window.is_window_active()
            && !self.navigation.detached
            && !self.profile.visible()
            && !self.navigating_history()
            && !self.settings.visible()
            && self.media.viewer.is_none()
            && f32::from(self.history_scroll.offset().y + self.history_scroll.max_offset().y).abs()
                <= 1.
        {
            if let Some((peer, id)) = self
                .login
                .selected_chat
                .zip(self.login.messages.last().map(|m| m.id))
            {
                if self.read != Some((peer, id)) {
                    if self
                        .login
                        .native
                        .as_mut()
                        .is_some_and(|b| b.send("read").is_ok())
                    {
                        self.read = Some((peer, id));
                    }
                }
            }
        }
        if self.login.messages.iter().any(|message| {
            message.voice.as_ref().is_some_and(|voice| {
                voice.playing
                    || voice.transition.elapsed().as_secs_f32() < 0.18
                    || voice.observed.elapsed().as_secs_f32() < 0.2
            })
        }) {
            window.request_animation_frame();
        }
        let toast = self
            .login
            .notice
            .as_ref()
            .map(|(start, text)| (*start, text.clone()))
            .filter(|(start, _)| self.toast.is_none_or(|other| *start > other))
            .or_else(|| self.toast.map(|start| (start, "In dev...".to_owned())))
            .filter(|(start, _)| start.elapsed().as_secs_f32() < 3.);
        if toast.is_some() {
            window.request_animation_frame();
        }
        let bounds = window.viewport_size();
        let width = f32::from(bounds.width) as i32;
        let height = f32::from(bounds.height) as i32 - caption::HEIGHT;
        let root = div()
            .id("portalgram-root")
            .font_family("Open Sans")
            .text_size(px(13.))
            .text_color(rgb(self.color(0xf5f5f5)))
            .capture_any_mouse_up(cx.listener(|view, event: &gpui::MouseUpEvent, _, cx| {
                if event.button == gpui::MouseButton::Left {
                    view.picker_release();
                }
                if event.button == gpui::MouseButton::Left && view.release_ripples() {
                    cx.notify();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .child(self.icons.bar(window, &self.login.palette))
            .child(self.content(width, height, window, cx));
        let root = root.child(self.media_viewer(window, cx));
        let root = root.child(self.user_profile_layer(window, cx));
        let root = root.child(self.sticker_pack_layer(window, cx));
        let root = root.child(self.notification_dialog(window, cx));
        let root = root.child(self.confirmation(window, cx));
        let root = root.child(self.context_layer(window, cx));
        let root = root.child(self.form_layer(window, cx));
        let root = root.child(self.preference_choice(window, cx));
        let root = root.child(self.theme_overlay(window, cx));
        root.when(toast.is_some(), |root| {
            let (start, text) = toast.unwrap();
            let elapsed = start.elapsed().as_secs_f32();
            root.child(
                div()
                    .absolute()
                    .top(px(f32::from(bounds.height) / 2. - 22.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .opacity((elapsed / 0.2).min(3. - elapsed).min(1.))
                            .bg(gpui::rgba(0x000000bb))
                            .rounded(px(8.))
                            .px(px(19.))
                            .py(px(13.))
                            .font_family("Open Sans")
                            .text_size(px(13.))
                            .text_color(rgb(self.color(0xffffff)))
                            .child(text.to_owned()),
                    ),
            )
        })
    }
}

impl Welcome {
    fn content(
        &self,
        width: i32,
        height: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let root = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .relative()
            .bg(rgb(self.color(0x17212b)))
            .font_family("Open Sans")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|view, event: &gpui::KeyDownEvent, window, cx| {
                if view.theme.blocks_input(view.login.palette_revision) {
                    return;
                }
                if view.notification_dialog_key(event, cx) {
                    cx.notify();
                    return;
                }
                if view.preference_choice_key(&event.keystroke.key) {
                    cx.notify();
                    return;
                }
                if view.sticker_pack.visible()
                    && !view.login.warning.as_ref().is_some_and(|s| s.visible())
                {
                    if event.keystroke.key == "escape" {
                        view.close_sticker_pack();
                    } else if event.keystroke.key == "enter" {
                        view.sticker_pack_action();
                    }
                    cx.notify();
                    return;
                }
                let previous_compose = view.login.compose.len();
                if view.form.visible() {
                    if let Some(command) = view.form.key(&event.keystroke.key) {
                        view.login.command(&command);
                    }
                    cx.notify();
                    return;
                }
                if view.context.visible() {
                    if let Some(command) = view.context.key(&event.keystroke.key) {
                        view.login.command(&command);
                    }
                    cx.notify();
                    return;
                }
                if view.profile.visible() {
                    view.user_profile_key(&event.keystroke.key);
                    cx.notify();
                    return;
                }
                if view.media.viewer.is_some()
                    && !view
                        .login
                        .warning
                        .as_ref()
                        .is_some_and(|warning| warning.visible())
                {
                    view.media_key(&event.keystroke.key, cx);
                    cx.stop_propagation();
                    return;
                }
                view.caret_since = std::time::Instant::now();
                view.caret_lit = true;
                if view.login.warning.as_ref().is_some_and(|s| s.visible()) {
                    if matches!(event.keystroke.key.as_str(), "escape" | "enter") {
                        if event.keystroke.key == "enter" {
                            view.accept_confirmation(
                                gpui::point(
                                    px(view.viewport_width / 2.),
                                    px(view.viewport_height / 2.),
                                ),
                                cx,
                            );
                        } else {
                            view.cancel_confirmation();
                        }
                    }
                } else if event.keystroke.key == "escape" && view.settings.visible() {
                    view.settings.back();
                } else if view.settings.visible() && view.settings.popup {
                } else if view.settings.visible() && view.settings.searching {
                    if event.keystroke.key == "backspace" {
                        view.settings.query.pop();
                    } else if let Some(text) = &event.keystroke.key_char {
                        if view.settings.query.len() < 128 {
                            view.settings.query.push_str(text);
                        }
                    }
                } else if !view.settings.visible() {
                    if view.login.page == Page::Chats && view.picker_key(event, cx) {
                        cx.notify();
                        return;
                    }
                    if view.login.page == Page::Chats && view.dialog_search_key(event, cx) {
                        cx.notify();
                        return;
                    }
                    if event.keystroke.key == "enter" && view.login.page == Page::Chats {
                        if event.keystroke.modifiers.shift {
                            if view.login.can_send && view.login.compose.len() < 16384 {
                                view.login.compose.push('\n');
                            }
                        } else {
                            view.submit_message(window, cx);
                        }
                    } else {
                        view.login.key(event, cx);
                    }
                }
                if view.login.can_send && previous_compose != view.login.compose.len() {
                    if let Some(backend) = view.login.native.as_mut() {
                        let _ = backend.send(if view.login.compose.is_empty() {
                            "typing:0"
                        } else {
                            "typing:1"
                        });
                    }
                }
                cx.notify();
            }));
        let elapsed = self.login.changed.elapsed().as_secs_f64();
        let entering = self.login.page == Page::Start;
        let animate = self.login.cover_transition;
        let progress = if animate {
            welcome::pg_cover_progress(entering, elapsed / 0.2)
        } else {
            1.0
        };
        let shown = if entering { progress } else { 1.0 - progress };
        if animate && elapsed < 0.2 {
            window.request_animation_frame();
        }
        if !entering && (!animate || elapsed >= 0.2) {
            return root.child(self.screen(width, height, window, cx));
        }
        let top = pg_content_top(Metrics {
            height,
            step_height: 406,
            min_top: 76,
            next_top: 266,
            extra: 30,
            minimum_height: 480,
            full_height: 590,
        });
        let pos = pg_cover(Cover {
            width,
            max_width: 880,
            step_width: 380,
            minimum_gap: 120,
            left_width: 240,
            right_width: 280,
            height: 208,
            top: ((shown - 1.0) * 208.0).round() as i32,
            plane_width: 202,
            plane_offset: 50,
            plane_y: 46,
            departing: i32::from(!entering),
            aspect: 1,
        });
        let mut cover = div()
            .absolute()
            .top(px(((shown - 1.0) * 208.0).round() as f32))
            .w_full()
            .h(px(208.))
            .overflow_hidden()
            .bg(linear_gradient(
                180.,
                linear_color_stop(rgb(self.color(0x124a82)), 0.),
                linear_color_stop(rgb(self.color(0x23659f)), 1.),
            ));
        for (i, layer) in self.graphics.iter().enumerate() {
            let (x, y, w, h) = match i {
                0 => (pos.left, 48, 240, 160),
                1 => (pos.right, 48, 280, 160),
                _ => (pos.plane_x, 46, 202, 143),
            };
            cover = cover.child(
                img(layer.clone())
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(w as f32))
                    .h(px(h as f32)),
            );
        }
        let row = |offset| {
            div()
                .absolute()
                .opacity(shown as f32)
                .top(px((top + offset) as f32 + 25. * (1. - shown as f32)))
                .w_full()
                .flex()
                .justify_center()
        };
        if !entering {
            return root
                .child(self.screen(width, height, window, cx))
                .child(cover);
        }
        root.child(cover)
            .when(self.login.error.is_some(), |root| {
                root.child(
                    row(325)
                        .text_color(rgb(self.color(0xc43c3c)))
                        .child("Could not start PortalBackend.exe"),
                )
            })
            .child(
                row(132)
                    .text_size(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(self.color(0xeeeeee)))
                    .child("PortalGram"),
            )
            .child(
                row(174)
                    .text_size(px(16.))
                    .line_height(px(24.))
                    .text_center()
                    .text_color(rgb(self.color(0x72879b)))
                    .child("Welcome to the unofficial PortalGram app.\nIt's fast and secure."),
            )
            .child(
                row(266).child(
                    self.ripple_active(
                        "start".to_owned(),
                        div()
                            .id("start")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(300.))
                            .h(px(42.))
                            .rounded(px(6.))
                            .bg(rgb(self.color(0x2f6ea5)))
                            .text_color(rgb(self.color(0xffffff)))
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(self.color(0x3476ab)))),
                        cx,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.login.start();
                        cx.notify();
                    }))
                    .child("Start Messaging"),
                ),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        macro_rules! font {
            ($name:literal) => {
                std::borrow::Cow::Borrowed(
                    include_bytes!(concat!(env!("OUT_DIR"), "/", $name)).as_slice(),
                )
            };
        }
        cx.text_system()
            .add_fonts(vec![
                font!("OpenSans-Regular.ttf"),
                font!("OpenSans-SemiBold.ttf"),
                font!("OpenSans-Italic.ttf"),
                font!("OpenSans-SemiBoldItalic.ttf"),
            ])
            .expect("Telegram Desktop fonts");
        cx.text_system()
            .add_fonts(crate::emoji::slot_fonts())
            .expect("Emoji layout fonts");
        let bounds = Bounds::centered(None, size(px(800.), px(624.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_min_size: Some(size(px(380.), px(504.))),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("PortalGram");
                cx.new(|cx| Welcome::new(window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
