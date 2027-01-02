use crate::{Welcome, platform};
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px, rgb};
use std::time::Instant;
mod choice;
mod notification_dialog;
mod notification_preview;
pub(crate) mod notification_type;
mod notifications;
pub mod preferences;

const ARTWORK: [&[u8]; 6] = [
    include_bytes!("../assets/icons/iconmain.ico"),
    include_bytes!("../assets/icons/1.ico"),
    include_bytes!("../assets/icons/2.ico"),
    include_bytes!("../assets/icons/3.ico"),
    include_bytes!("../assets/icons/4.ico"),
    include_bytes!("../assets/icons/5.ico"),
];

const ROUND_ARTWORK: [&[u8]; 6] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/artwork_0_round.ico")),
    include_bytes!(concat!(env!("OUT_DIR"), "/artwork_1_round.ico")),
    include_bytes!(concat!(env!("OUT_DIR"), "/artwork_2_round.ico")),
    include_bytes!(concat!(env!("OUT_DIR"), "/artwork_3_round.ico")),
    include_bytes!(concat!(env!("OUT_DIR"), "/artwork_4_round.ico")),
    include_bytes!(concat!(env!("OUT_DIR"), "/artwork_5_round.ico")),
];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    PortalGram,
    Appearance,
    Folders,
    Notifications,
    Reactions,
    NotificationType(u8),
}

pub struct State {
    pub notification_dialog: Option<notification_dialog::Dialog>,
    notification_dialog_epoch: u64,
    notification_dialog_closed: u64,
    pub notifications_scroll: gpui::ScrollHandle,
    pub notification_accounts_expanded: bool,
    notification_accounts_from: f32,
    notification_accounts_changed: Instant,
    pub choice: Option<choice::Choice>,
    pub preference_thumb_hover: Option<String>,
    pub preference_drag: Option<String>,
    pub shown: bool,
    pub changed: Instant,
    pub page: Page,
    previous: Option<Page>,
    page_changed: Instant,
    backwards: bool,
    pub searching: bool,
    pub popup: bool,
    pub popup_changed: Instant,
    pub query: String,
    artwork: Vec<crate::ui::raster::Raster>,
    round_artwork: Vec<crate::ui::raster::Raster>,
    pub circular: bool,
    pub theme_mode: crate::ui::theme_transition::Mode,
    shape_changed: Instant,
    pub icon: usize,
    window_icons: Option<platform::WindowIcons>,
    window_icon_scale: f32,
}

impl State {
    pub fn new() -> Self {
        let preference = std::fs::read_to_string(preferences()).unwrap_or_default();
        let mut parts = preference.split_whitespace();
        let icon = parts
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|i| *i < ARTWORK.len())
            .unwrap_or(0);
        let circular = parts.next() == Some("round");
        let theme_mode = if parts.next() == Some("wave") {
            crate::ui::theme_transition::Mode::Wave
        } else {
            crate::ui::theme_transition::Mode::Fade
        };
        Self {
            notification_dialog: None,
            notification_dialog_epoch: 0,
            notification_dialog_closed: 0,
            notification_accounts_expanded: false,
            notification_accounts_from: 0.,
            notification_accounts_changed: Instant::now() - std::time::Duration::from_secs(1),
            notifications_scroll: gpui::ScrollHandle::new(),
            choice: None,
            preference_thumb_hover: None,
            preference_drag: None,
            shown: false,
            changed: Instant::now(),
            page: Page::Main,
            previous: None,
            page_changed: Instant::now(),
            backwards: false,
            searching: false,
            popup: false,
            popup_changed: Instant::now(),
            query: String::new(),
            circular,
            theme_mode,
            shape_changed: Instant::now(),
            round_artwork: ROUND_ARTWORK
                .iter()
                .map(|ico| {
                    crate::ui::raster::Raster::decode(platform::icon_png(ico, 256).unwrap())
                        .unwrap()
                })
                .collect(),
            artwork: ARTWORK
                .iter()
                .map(|ico| {
                    crate::ui::raster::Raster::decode(platform::icon_png(ico, 256).unwrap())
                        .unwrap()
                })
                .collect(),
            icon,
            window_icons: None,
            window_icon_scale: 0.,
        }
    }

    pub(super) fn notification_accounts_progress(&self) -> f32 {
        let t = (self.notification_accounts_changed.elapsed().as_secs_f32() / 0.15).min(1.);
        self.notification_accounts_from
            + ((self.notification_accounts_expanded as u8 as f32) - self.notification_accounts_from)
                * t
    }
    pub(super) fn toggle_notification_accounts(&mut self) {
        self.notification_accounts_from = self.notification_accounts_progress();
        self.notification_accounts_expanded = !self.notification_accounts_expanded;
        self.notification_accounts_changed = Instant::now();
    }
    pub fn reset_notification_session(&mut self) {
        self.notification_dialog = None;
        self.notification_dialog_epoch = 0;
        self.notification_dialog_closed = 0;
        self.choice = None;
        self.preference_drag = None;
        self.preference_thumb_hover = None;
    }
    pub fn restore_icon(&mut self, scale: f32) {
        if self.window_icons.is_none() || self.window_icon_scale != scale {
            self.window_icon_scale = scale;
            self.window_icons = platform::WindowIcons::apply(if self.circular {
                ROUND_ARTWORK[self.icon]
            } else {
                ARTWORK[self.icon]
            });
        }
    }

    pub fn page_settled(&self) -> bool {
        self.page_changed.elapsed().as_secs_f32() >= 0.24
    }

    pub fn visible(&self) -> bool {
        self.shown || self.changed.elapsed().as_secs_f32() < 0.2
    }

    pub fn open(&mut self) {
        self.shown = true;
        self.changed = Instant::now();
        self.page = Page::Main;
        self.previous = None;
        self.popup = false;
        self.searching = false;
        self.query.clear();
    }

    pub fn close(&mut self) {
        self.choice = None;
        self.preference_thumb_hover = None;
        self.preference_drag = None;
        self.popup = false;
        self.shown = false;
        self.changed = Instant::now();
    }

    pub fn navigate(&mut self, page: Page, backwards: bool) {
        if self.page == page {
            return;
        }
        self.previous = Some(self.page);
        self.choice = None;
        self.preference_thumb_hover = None;
        self.preference_drag = None;
        self.page = page;
        self.page_changed = Instant::now();
        self.backwards = backwards;
        self.popup = false;
        self.searching = false;
        self.query.clear();
    }

    pub fn back(&mut self) {
        if let Some(choice) = self.choice.as_mut().filter(|choice| choice.visible()) {
            choice.close();
            return;
        }
        if self.popup {
            self.popup = false;
            return;
        }
        if self.searching {
            self.popup = false;
            self.searching = false;
            self.query.clear();
            return;
        }
        match self.page {
            Page::Main => self.close(),
            Page::PortalGram => self.navigate(Page::Main, true),
            Page::Appearance => self.navigate(Page::PortalGram, true),
            Page::Folders => self.navigate(Page::Main, true),
            Page::Notifications => self.navigate(Page::Main, true),
            Page::Reactions | Page::NotificationType(_) => self.navigate(Page::Notifications, true),
        }
    }

    pub fn set_theme_mode(&mut self, mode: crate::ui::theme_transition::Mode) {
        if std::fs::write(
            preferences(),
            format!(
                "{} {} {}",
                self.icon,
                if self.circular { "round" } else { "square" },
                mode.name()
            ),
        )
        .is_ok()
        {
            self.theme_mode = mode;
        }
    }

    pub fn apply_icon(&mut self, index: usize) -> bool {
        self.apply_appearance(index, self.circular)
    }

    pub fn apply_appearance(&mut self, index: usize, circular: bool) -> bool {
        if let Some(parent) = preferences().parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return false;
            }
        }
        if std::fs::write(
            preferences(),
            format!(
                "{index} {} {}",
                if circular { "round" } else { "square" },
                self.theme_mode.name()
            ),
        )
        .is_err()
        {
            return false;
        }
        let Some(icons) = platform::WindowIcons::apply(if circular {
            ROUND_ARTWORK[index]
        } else {
            ARTWORK[index]
        }) else {
            return false;
        };
        self.window_icons = Some(icons);
        self.icon = index;
        if self.circular != circular {
            self.shape_changed = Instant::now();
        }
        self.circular = circular;
        true
    }
}

fn preferences() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("PortalGramProfile")
        .join("appearance")
}

fn divider(color: u32) -> Div {
    div().w_full().h(px(8.)).flex_shrink_0().bg(rgb(color))
}

impl Welcome {
    fn settings_popup(&self, panel_width: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.settings.popup {
            return div();
        }
        let rows: Vec<_> = [
            ("add_account", "add_account"),
            ("edit_profile", "edit"),
            ("logout", "leave"),
        ]
        .into_iter()
        .filter_map(|(id, icon)| {
            self.login
                .settings_rows
                .iter()
                .find(|(key, _)| key == id)
                .map(|(_, label)| (id, icon, label.clone()))
        })
        .collect();
        let mut width = 156f32;
        for (_, _, label) in &rows {
            let run = gpui::TextRun {
                len: label.len(),
                font: gpui::font("Open Sans"),
                color: rgb(self.color(0xf5f5f5)).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            width = width.max(
                f32::from(
                    window
                        .text_system()
                        .shape_line(label.clone().into(), px(13.), &[run], None)
                        .width,
                ) + 71.,
            );
        }
        width = width.min(300.);
        let height = rows.len() as f32 * 34. + 10.;
        let elapsed = self.settings.popup_changed.elapsed().as_secs_f32();
        let ease = |duration: f32| {
            let t = (elapsed / duration).min(1.);
            (1. - (t - 1.).powi(2)).max(0.).sqrt()
        };
        if elapsed < 0.2 {
            window.request_animation_frame();
        }
        let shown_width = (width * (0.5 + 0.5 * ease(0.12))).round();
        let shown_height = (height * (0.3 + 0.7 * ease(0.18))).round();
        let mut menu = div().absolute().top_0().right_0().w(px(width)).py(px(5.));
        for (id, icon, label) in rows {
            let row = div()
                .id(gpui::SharedString::from(format!("settings-popup:{id}")))
                .w_full()
                .h(px(34.))
                .relative()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(self.color(0x202b36))));
            menu = menu.child(
                self.ripple_row(format!("settings-popup:{id}"), row, cx)
                    .child(
                        self.icons.kit[icon]
                            .render()
                            .absolute()
                            .left(px(15.))
                            .top(px(5.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(54.))
                            .top(px(8.))
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(rgb(self.color(if id == "logout" {
                                0xe85a5a
                            } else {
                                0xf5f5f5
                            })))
                            .child(label),
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.settings.close();
                        view.login.command(&format!("settings:{id}"));
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("settings-popup-dismiss")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings.popup = false;
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .absolute()
                    .left(px((f32::from(window.viewport_size().width) + panel_width)
                        / 2.
                        - 48.
                        - shown_width))
                    .top(px(60.))
                    .w(px(shown_width))
                    .h(px(shown_height))
                    .occlude()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .opacity(ease(0.06))
                    .bg(rgb(self.color(0x17212b)))
                    .child(menu),
            )
    }
}

impl Welcome {
    fn settings_text(&self, id: &str, fallback: &str) -> String {
        self.login
            .settings_rows
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| fallback.to_owned())
    }

    pub(crate) fn custom_text(&self, ru: &str, en: &str) -> String {
        if self.settings_text("title", "Settings") == "Настройки" {
            ru.to_owned()
        } else {
            en.to_owned()
        }
    }

    fn activate_settings_item(&mut self, id: &str) {
        match id {
            "profile" => {
                self.settings.close();
                self.open_my_profile();
            }
            "portalgram" => self.settings.navigate(Page::PortalGram, false),
            "appearance" => self.settings.navigate(Page::Appearance, false),
            "folders" => self.settings.navigate(Page::Folders, false),
            "notifications" => self.settings.navigate(Page::Notifications, false),
            "channel_link" | "chat_link" | "translation_link" | "docs_link" => {}
            _ => {
                self.settings.close();
                self.login.command(&format!("settings:{id}"));
            }
        }
    }

    fn settings_row(
        &self,
        id: &'static str,
        text: String,
        icon: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let row = div()
            .id(id)
            .h(px(40.))
            .w_full()
            .flex_shrink_0()
            .relative()
            .flex()
            .items_center()
            .pl(px(20.))
            .pr(px(22.))
            .gap(px(16.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(self.color(0x202b36))));
        let mut row = self.ripple_row(format!("settings:{id}"), row, cx);
        if let Some(mask) = self.icons.kit.get(icon) {
            row = row.child(mask.render().flex_shrink_0());
        } else {
            row = row.child(div().size(px(24.)).flex_shrink_0());
        }
        row = row.child(div().text_size(px(13.)).line_height(px(20.)).child(text));
        row.on_click(cx.listener(move |view, _, _, cx| {
            cx.stop_propagation();
            view.activate_settings_item(id);
            cx.notify();
        }))
    }

    fn settings_page(&self, page: Page, cx: &mut Context<Self>) -> Div {
        let mut body = div().w_full().flex().flex_col();
        match page {
            Page::Notifications | Page::Reactions | Page::NotificationType(_) => {
                return self.notification_settings(page, cx);
            }
            Page::Folders => {
                body = self.folder_settings(cx);
            }
            Page::Main => {
                if self.settings.query.is_empty() {
                    let mut cover = div().h(px(96.)).relative().flex_shrink_0();
                    if let Some(profile) = &self.login.profile {
                        cover = cover
                            .child(
                                profile
                                    .photo
                                    .render(72., 72., self.display_scale)
                                    .size(px(72.))
                                    .absolute()
                                    .left(px(22.))
                                    .top(px(8.)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(112.))
                                    .top(px(12.))
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(profile.name.clone()),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(112.))
                                    .top(px(37.))
                                    .text_size(px(13.))
                                    .child(profile.phone.clone()),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(112.))
                                    .top(px(58.))
                                    .text_size(px(13.))
                                    .text_color(rgb(self.color(0x6ab3f3)))
                                    .child(profile.username.clone()),
                            );
                    }
                    body = body.child(cover).child(divider(self.color(0x101921)));
                }
                body = body.child(self.settings_row(
                    "portalgram",
                    self.custom_text("Настройки PortalGram", "PortalGram Settings"),
                    "settings",
                    cx,
                ));
                if self.settings.query.is_empty() {
                    body = body
                        .child(divider(self.color(0x101921)))
                        .child(div().h(px(8.)));
                }
                for (id, fallback, icon) in [
                    ("profile", "My Account", "profile"),
                    (
                        "notifications",
                        "Notifications and Sounds",
                        "info_notifications",
                    ),
                    ("privacy", "Privacy and Security", "lock"),
                    ("chat", "Chat Settings", "chat_bubble"),
                    ("folders", "Chat Folders", "show_in_folder"),
                    ("advanced", "Advanced", "manage"),
                    ("calls", "Calls", "unmute"),
                    ("power", "Power Saving", "power_usage"),
                    ("language", "Language", "translate"),
                    ("premium", "Telegram Premium", "premium"),
                    ("credits", "My Stars", "star"),
                    ("business", "Telegram Business", "shop"),
                    ("gift", "Send a Gift", "gift_premium"),
                    ("faq", "Telegram FAQ", "faq"),
                    ("features", "Telegram Features", "emoji_objects"),
                    ("support", "Ask a Question", "chat_bubble"),
                ] {
                    let title = self.settings_text(id, fallback);
                    if !self.settings.query.is_empty()
                        && !title
                            .to_lowercase()
                            .contains(&self.settings.query.to_lowercase())
                    {
                        continue;
                    }
                    if self.settings.query.is_empty() && matches!(id, "premium" | "faq") {
                        body = body
                            .child(div().h(px(8.)))
                            .child(divider(self.color(0x101921)))
                            .child(div().h(px(8.)));
                    }
                    body = body.child(self.settings_row(id, title, icon, cx));
                }
                body = body.child(div().h(px(16.)));
            }
            Page::PortalGram => {
                body = body
                    .child(
                        div()
                            .h(px(174.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .pt(px(18.))
                            .gap(px(10.))
                            .child(div().size(px(86.)).rounded_full().overflow_hidden().child(
                                self.settings.round_artwork[self.settings.icon].render(
                                    86.,
                                    86.,
                                    self.display_scale,
                                ),
                            ))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!(
                                        "PortalGram Desktop v{}",
                                        env!("CARGO_PKG_VERSION")
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_center()
                                    .child(self.custom_text(
                                        "Неофициальный клиент на Telegram API.",
                                        "Unofficial client using the Telegram API.",
                                    )),
                            ),
                    )
                    .child(divider(self.color(0x101921)))
                    .child(self.settings_heading(self.custom_text("Категории", "Categories")))
                    .child(self.settings_row(
                        "appearance",
                        self.custom_text("Оформление", "Appearance"),
                        "colors",
                        cx,
                    ))
                    .child(div().h(px(16.)))
                    .child(divider(self.color(0x101921)))
                    .child(self.settings_heading(self.custom_text("Ссылки", "Links")));
                for (id, ru, en, icon) in [
                    ("channel_link", "Канал", "Channel", "channel"),
                    ("chat_link", "Чаты", "Chats", "groups"),
                    ("translation_link", "Перевод", "Translation", "translate"),
                    ("docs_link", "Документация", "Documentation", "signed"),
                ] {
                    body = body.child(self.settings_row(id, self.custom_text(ru, en), icon, cx));
                }
            }
            Page::Appearance => {
                body =
                    body.child(self.settings_heading(
                        self.custom_text("Иконка приложения", "Application Icon"),
                    ));
                let images = if self.settings.circular {
                    &self.settings.round_artwork
                } else {
                    &self.settings.artwork
                };
                let mut grid = div().flex().flex_col();
                for row_index in 0..2 {
                    let mut row = div().w_full().h(px(82.)).flex();
                    for column in 0..4 {
                        let index = row_index * 4 + column;
                        let mut cell = div().flex_1().min_w_0().flex().justify_center();
                        if let Some(image) = images.get(index) {
                            let tile = div()
                                .id(("app-icon", index))
                                .size(px(66.))
                                .rounded(px(12.))
                                .relative()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .when(index == self.settings.icon, |s| {
                                    s.bg(rgb(self.color(0x242f3d)))
                                })
                                .hover(|s| s.bg(rgb(self.color(0x202b36))));
                            cell = cell.child(
                                self.ripple_row(format!("app-icon:{index}"), tile, cx)
                                    .child(image.render(54., 54., self.display_scale))
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.settings.apply_icon(index);
                                        cx.notify();
                                    })),
                            );
                        }
                        row = row.child(cell);
                    }
                    grid = grid.child(row);
                }
                let progress = (self.settings.shape_changed.elapsed().as_secs_f32() / 0.12).min(1.);
                let row = div()
                    .id("round-icons")
                    .h(px(40.))
                    .w_full()
                    .relative()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(self.color(0x202b36))));
                grid = grid.child(
                    self.ripple_row("round-icons".to_owned(), row, cx)
                        .child(
                            div()
                                .absolute()
                                .left(px(22.))
                                .top(px(10.))
                                .text_size(px(13.))
                                .child(self.custom_text("Круглые иконки", "Round icons")),
                        )
                        .child(div().absolute().right(px(22.)).top(px(10.)).child(
                            crate::ui::toggle::view(
                                if self.settings.circular {
                                    progress
                                } else {
                                    1. - progress
                                },
                                self.color(0x17212b),
                                self.color(0x6c7883),
                                self.color(0x6ab3f3),
                            ),
                        ))
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.settings
                                .apply_appearance(view.settings.icon, !view.settings.circular);
                            cx.notify();
                        })),
                );
                let row = div()
                    .id("theme-mode")
                    .h(px(40.))
                    .w_full()
                    .relative()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(self.color(0x202b36))));
                let mode = self.settings.theme_mode;
                grid = grid.child(
                    self.ripple_row("theme-mode".to_owned(), row, cx)
                        .child(
                            div()
                                .absolute()
                                .left(px(22.))
                                .top(px(10.))
                                .text_size(px(13.))
                                .child(self.custom_text("Переход темы", "Theme transition")),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(22.))
                                .top(px(10.))
                                .text_size(px(13.))
                                .text_color(rgb(self.color(0x6ab3f3)))
                                .child(if mode == crate::ui::theme_transition::Mode::Fade {
                                    self.custom_text("Затухание", "Fade")
                                } else {
                                    self.custom_text("Волна", "Wave")
                                }),
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            let next = if view.settings.theme_mode
                                == crate::ui::theme_transition::Mode::Fade
                            {
                                crate::ui::theme_transition::Mode::Wave
                            } else {
                                crate::ui::theme_transition::Mode::Fade
                            };
                            view.settings.set_theme_mode(next);
                            cx.notify();
                        })),
                );
                body = body.child(grid).child(div().h(px(24.)));
            }
        }
        body
    }

    fn settings_icon(
        &self,
        id: &'static str,
        name: &str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let button = div()
            .id(id)
            .w(px(width))
            .h(px(56.))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer();
        self.ripple_icon(
            id.to_owned(),
            button,
            (if id == "settings-back" { 26. } else { 20. }, 28.),
            40.,
            cx,
        )
        .child(self.icons.kit[name].render())
    }

    fn settings_heading(&self, text: String) -> Div {
        div()
            .px(px(22.))
            .pt(px(22.))
            .pb(px(10.))
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(self.color(0x6ab3f3)))
            .child(text)
    }

    pub fn settings_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.settings.visible() {
            return div();
        }
        let state = &self.settings;
        let progress = (state.changed.elapsed().as_secs_f32() / 0.2).min(1.);
        let alpha = if state.shown { progress } else { 1. - progress };
        let slide = (state.page_changed.elapsed().as_secs_f32() / 0.24).min(1.);
        if state.shown
            && self
                .login
                .preferences
                .iter()
                .chain(self.login.reaction_preferences.iter())
                .any(|row| row.changed.elapsed().as_secs_f32() < 0.18)
        {
            window.request_animation_frame();
        }
        if progress < 1. || slide < 1. || state.shape_changed.elapsed().as_secs_f32() < 0.12 {
            window.request_animation_frame();
        }
        let width = 392f32.min(f32::from(window.viewport_size().width) - 32.);
        let height = (f32::from(window.viewport_size().height) - 24. - 40.).max(200.);
        let title = match state.page {
            Page::Main => self.settings_text("title", "Settings"),
            Page::PortalGram => self.custom_text("Настройки PortalGram", "PortalGram Settings"),
            Page::Appearance => self.custom_text("Оформление", "Appearance"),
            Page::Folders => self.settings_text("folders_title", "Folders"),
            Page::Notifications => self.settings_text("notifications", "Notifications and Sounds"),
            Page::NotificationType(index) => self.login.notification_preferences[index as usize]
                .iter()
                .find(|r| r.id == "title")
                .map(|r| r.title.clone())
                .unwrap_or_default(),
            Page::Reactions => self
                .login
                .preferences
                .iter()
                .find(|row| row.id == "reactions")
                .map(|row| row.title.clone())
                .unwrap_or_else(|| "Reactions".into()),
        };
        let mut header = div().h(px(56.)).flex_shrink_0().flex().items_center();
        if state.page != Page::Main {
            header = header.child(
                self.settings_icon("settings-back", "info_back", 60., cx)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings.back();
                        cx.notify();
                    })),
            );
        } else {
            header = header.child(div().w(px(22.)));
        }
        header = header.child(
            div()
                .flex_1()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(if state.searching {
                    format!("{}▏", state.query)
                } else {
                    title
                }),
        );
        if state.page == Page::Main {
            header = header.child(
                self.settings_icon("settings-search", "top_bar_search", 48., cx)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings.popup = false;
                        view.settings.searching = !view.settings.searching;
                        view.settings.query.clear();
                        cx.notify();
                    })),
            );
        }
        if state.page == Page::Main {
            header = header.child(
                self.settings_icon("settings-menu", "title_menu_dots", 40., cx)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings.popup = !view.settings.popup;
                        view.settings.popup_changed = Instant::now();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        header = header.child(
            self.settings_icon("settings-close", "info_close", 48., cx)
                .on_click(cx.listener(|view, _, _, cx| {
                    view.settings.close();
                    cx.notify();
                })),
        );
        let mut viewport = div().flex_1().min_h_0().relative().overflow_hidden();
        let ease_out = (1. - (slide - 1.).powi(2)).max(0.).sqrt();
        let ease_in = 1. - (1. - slide * slide).max(0.).sqrt();
        let page = |page, offset: f32, opacity: f32, cx: &mut Context<Self>| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(offset))
                .w(px(width))
                .opacity(opacity)
                .bg(rgb(self.color(0x17212b)))
                .child(
                    div()
                        .id(match page {
                            Page::Main => "settings-main-scroll",
                            Page::PortalGram => "settings-portalgram-scroll",
                            Page::Appearance => "settings-appearance-scroll",
                            Page::Folders => "settings-folders-scroll",
                            Page::Notifications => "settings-notifications-scroll",
                            Page::Reactions => "settings-reactions-scroll",
                            Page::NotificationType(0) => "settings-private-scroll",
                            Page::NotificationType(1) => "settings-groups-scroll",
                            Page::NotificationType(_) => "settings-channels-scroll",
                        })
                        .size_full()
                        .overflow_y_scroll()
                        .when(page == Page::Notifications, |d| {
                            d.track_scroll(&state.notifications_scroll)
                        })
                        .child(self.settings_page(page, cx)),
                )
        };
        if slide < 1. {
            if let Some(previous) = state.previous {
                viewport = viewport.child(page(
                    previous,
                    if state.backwards {
                        width * ease_in
                    } else {
                        -width * ease_in
                    },
                    1. - ease_out,
                    cx,
                ));
            }
        }
        viewport = viewport.child(page(
            state.page,
            if state.backwards {
                -width * (1. - ease_out)
            } else {
                width * (1. - ease_out)
            },
            if slide < 1. && state.previous.is_some() {
                ease_in
            } else {
                1.
            },
            cx,
        ));
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("settings-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba(0x00000066))
                    .opacity(if state.shown {
                        (1. - (progress - 1.).powi(2)).sqrt()
                    } else {
                        alpha
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.settings.close();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .absolute()
                    .left(px((f32::from(window.viewport_size().width) - width) / 2.))
                    .top(px(20.))
                    .w(px(width))
                    .h(px(height))
                    .occlude()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .opacity(alpha)
                    .bg(rgb(self.color(0x17212b)))
                    .text_color(rgb(self.color(0xf5f5f5)))
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(viewport),
            )
            .child(self.settings_popup(width, window, cx))
    }
}
