use crate::Welcome;
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

#[derive(Clone)]
pub struct Chat {
    pub id: u64,
    pub saved: bool,
    pub date: String,
    pub date_width: f32,
    pub receipt: u8,
    pub name: String,
    pub preview: String,
    pub unread: u32,
    pub avatar: std::sync::Arc<crate::ui::raster::Raster>,
    pub avatar_data: String,
}

pub(crate) fn unhex(data: &str) -> Option<Vec<u8>> {
    unhex_limited(data, 4_000_000)
}

pub(crate) fn unhex_limited(data: &str, limit: usize) -> Option<Vec<u8>> {
    crate::codec::unhex_limited(data, limit)
}

pub fn decode(data: &str, previous: &[Chat]) -> Option<Vec<Chat>> {
    let payload = String::from_utf8(unhex(data)?).ok()?;
    payload
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let id = fields.next()?.parse().ok()?;
            let name = String::from_utf8(unhex(fields.next()?)?).ok()?;
            let preview = String::from_utf8(unhex(fields.next()?)?).ok()?;
            let unread = fields.next()?.parse().ok()?;
            let avatar_data = fields.next()?.to_owned();
            let avatar = if let Some(old) = previous
                .iter()
                .find(|old| old.id == id && old.avatar_data == avatar_data)
            {
                old.avatar.clone()
            } else {
                std::sync::Arc::new(crate::ui::raster::Raster::decode(&unhex(&avatar_data)?)?)
            };
            let saved = fields.next() == Some("1");
            let date = fields
                .next()
                .and_then(unhex)
                .and_then(|b| String::from_utf8(b).ok())
                .unwrap_or_default();
            let date_width = fields.next().and_then(|s| s.parse().ok()).unwrap_or(0.);
            let receipt = fields.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            Some(Chat {
                date,
                date_width,
                receipt,
                id,
                name,
                preview,
                unread,
                avatar,
                avatar_data,
                saved,
            })
        })
        .collect()
}

pub struct FolderTransition {
    pub chats: Vec<Chat>,
    pub folder: bool,
    pub ready: bool,
    pub started: std::time::Instant,
}

impl Welcome {
    pub(crate) fn dialog_text(&self, id: &str, fallback: &str) -> String {
        self.login
            .settings_rows
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| fallback.to_owned())
    }

    fn dialogs_panel(&self, chats: &[Chat], folder: bool, cx: &mut Context<Self>) -> Div {
        let mut list = div().w_full().flex_shrink_0().flex().flex_col();
        for chat in chats.iter().filter(|_| !self.search_active()) {
            let id = chat.id;
            let active = self.login.selected_chat == Some(id);
            let right =
                10. + if chat.date.is_empty() {
                    0.
                } else {
                    chat.date_width + 5.
                } + if chat.receipt > 0 { 20. } else { 0. };
            let row = div()
                .id(("dialog-row", id))
                .w_full()
                .h(px(62.))
                .flex_shrink_0()
                .relative()
                .overflow_hidden()
                .cursor_pointer()
                .when(active, |s| s.bg(rgb(self.color(0x2b5279))))
                .when(!active, |s| s.hover(|s| s.bg(rgb(self.color(0x202b36)))));
            let mut row = self
                .ripple_dialog(format!("dialog:{id}"), row, cx)
                .child(
                    chat.avatar
                        .render(46., 46., self.display_scale)
                        .absolute()
                        .left(px(10.))
                        .top(px(8.))
                        .size(px(46.)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(68.))
                        .right(px(right))
                        .top(px(10.))
                        .h(px(20.))
                        .overflow_hidden()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(self.color(if active { 0xf5f5f9 } else { 0xf5f5fb })))
                        .truncate()
                        .child(if crate::emoji::contains(&chat.name) {
                            crate::ui::text::single_line(
                                chat.name.replace(['\r', '\n'], " "),
                                13.,
                                self.color(if active { 0xf5f5f9 } else { 0xf5f5fb }),
                                true,
                            )
                        } else {
                            div().child(chat.name.replace(['\r', '\n'], " "))
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(68.))
                        .right(px(if chat.unread > 0 { 60. } else { 10. }))
                        .top(px(34.))
                        .h(px(18.))
                        .overflow_hidden()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(rgb(if active {
                            self.color(0xf5f5fa)
                        } else {
                            self.color(0x708499)
                        }))
                        .truncate()
                        .child(if crate::emoji::contains(&chat.preview) {
                            crate::ui::text::single_line(
                                chat.preview.replace(['\r', '\n'], " "),
                                13.,
                                self.color(if active { 0xf5f5fa } else { 0x708499 }),
                                false,
                            )
                        } else {
                            div().child(chat.preview.replace(['\r', '\n'], " "))
                        }),
                );
            if !chat.date.is_empty() {
                row = row.child(
                    div()
                        .absolute()
                        .right(px(10.))
                        .top(px(10.))
                        .w(px(chat.date_width))
                        .h(px(18.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(rgb(if active {
                            self.color(0xf5f5fc)
                        } else {
                            self.color(0x70849a)
                        }))
                        .child(chat.date.clone()),
                );
            }
            if chat.receipt > 0 {
                let state = match chat.receipt {
                    1 => "dialog_sending",
                    2 => "dialog_sent",
                    _ => "dialog_received",
                };
                let key = if active {
                    format!("{state}_active")
                } else {
                    state.to_owned()
                };
                let offset = match chat.receipt {
                    1 => 8.,
                    2 => 10.,
                    _ => 5.,
                };
                row = row.child(
                    self.icons.kit[key.as_str()]
                        .render()
                        .absolute()
                        .left(px(320. - 10. - chat.date_width - 5. - 20. + offset))
                        .top(px(14.)),
                );
            }
            if chat.unread > 0 {
                row = row.child(
                    div()
                        .absolute()
                        .right(px(10.))
                        .top(px(34.))
                        .h(px(19.))
                        .rounded_full()
                        .px(px(5.))
                        .bg(rgb(self.color(if active { 0x4082bd } else { 0x4082bc })))
                        .text_size(px(12.))
                        .line_height(px(19.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(self.color(if active { 0xfffff2 } else { 0xfffff1 })))
                        .child(chat.unread.to_string()),
                );
            }
            list = list.child(
                row.on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                        if id != 0 {
                            view.open_chat_context(id, event.position);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    if view.login.folder_animating() {
                        return;
                    }
                    if id == 0 {
                        view.login.command("folder:1");
                    } else {
                        if let Some(chat) =
                            view.login.chats.iter().find(|chat| chat.id == id).cloned()
                        {
                            view.picker.focused = false;
                            view.login.open_chat(chat);
                        }
                    }
                    cx.notify();
                })),
            );
        }
        let button = div()
            .id(if folder { "archive-back" } else { "main-menu" })
            .size(px(40.))
            .flex_shrink_0()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer();
        let header_button = self
            .ripple_icon(
                if folder { "archive-back" } else { "main-menu" }.to_owned(),
                button,
                (20., 20.),
                40.,
                cx,
            )
            .child(if folder || self.search_active() {
                self.icons.back.render()
            } else {
                self.icons.menu.render()
            })
            .on_click(cx.listener(move |view, _, _, cx| {
                if view.login.folder_animating() {
                    return;
                }
                if view.search_active() || (folder && view.login.search_focused) {
                    view.clear_dialog_search();
                    view.login.search_focused = false;
                } else if folder {
                    view.login.command("folder:0");
                } else {
                    view.login.menu = true;
                    view.login.menu_changed = std::time::Instant::now();
                }
                cx.notify();
            }));
        let mut header = div()
            .h(px(56.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .px(px(if folder || self.rail_width() == 0. {
                8.
            } else {
                12.
            }))
            .when(folder || self.rail_width() == 0., |header| {
                header.child(header_button)
            });
        if folder && !self.login.search_focused && !self.search_active() {
            header = header.child(
                div()
                    .flex_1()
                    .pl(px(12.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        self.login
                            .settings_rows
                            .iter()
                            .find(|(id, _)| id == "archive")
                            .map(|(_, text)| text.clone())
                            .unwrap_or_else(|| "Archived chats".to_owned()),
                    ),
            );
            header = header.child(self.archive_search_button(cx));
        } else {
            header = header.child(self.dialog_search_field(cx));
        }
        div()
            .w(px(320.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(self.color(0x17212b)))
            .child(header)
            .child(
                div()
                    .id(if folder {
                        "dialogs-archive-scroll"
                    } else {
                        "dialogs-main-scroll"
                    })
                    .when(self.search_active(), |d| {
                        d.track_scroll(&self.dialog_search_scroll())
                    })
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(if self.search_active() {
                        self.dialog_search_results(cx)
                    } else if self.login.loading_dialogs
                        || (self.login.folder_pending
                            && folder == self.login.folder
                            && chats.is_empty())
                    {
                        div()
                            .h(px(160.))
                            .w_full()
                            .flex()
                            .justify_center()
                            .items_center()
                            .text_size(px(13.))
                            .text_color(rgb(self.color(0x708499)))
                            .child(self.dialog_text("loading", "Loading..."))
                    } else {
                        let elapsed =
                            (self.login.dialogs_shown.elapsed().as_secs_f32() / 0.2).min(1.);
                        list.opacity((1. - (elapsed - 1.).powi(2)).max(0.).sqrt())
                    }),
            )
    }

    pub fn chat_list(&self, window: &mut gpui::Window, cx: &mut Context<Self>) -> Div {
        let mut sidebar = div()
            .w(px(320.))
            .h_full()
            .flex_shrink_0()
            .relative()
            .overflow_hidden();
        if let Some(transition) = self
            .login
            .folder_transition
            .as_ref()
            .filter(|s| !s.ready || s.started.elapsed().as_secs_f32() < 0.24)
        {
            if !transition.ready {
                sidebar =
                    sidebar.child(self.dialogs_panel(&transition.chats, transition.folder, cx));
            } else {
                window.request_animation_frame();
                let elapsed = (transition.started.elapsed().as_secs_f32() / 0.24).min(1.);
                let eased = (1. - (elapsed - 1.).powi(2)).max(0.).sqrt();
                let progress = if self.login.folder { eased } else { 1. - eased };
                let (under, under_folder, over, over_folder) = if self.login.folder {
                    (
                        &transition.chats,
                        transition.folder,
                        &self.login.chats,
                        self.login.folder,
                    )
                } else {
                    (
                        &self.login.chats,
                        self.login.folder,
                        &transition.chats,
                        transition.folder,
                    )
                };
                sidebar = sidebar
                    .child(
                        div()
                            .absolute()
                            .left(px(-100. * progress))
                            .top_0()
                            .bottom_0()
                            .w(px(320.))
                            .child(self.dialogs_panel(under, under_folder, cx)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(320. * (1. - progress)))
                            .bg(gpui::rgba(0x0000003c))
                            .opacity(progress),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(320. * (1. - progress)))
                            .top_0()
                            .bottom_0()
                            .w(px(320.))
                            .child(self.dialogs_panel(over, over_folder, cx)),
                    )
                    .child(
                        self.icons
                            .shadow
                            .render()
                            .absolute()
                            .left(px(320. * (1. - progress) - 48.))
                            .top_0()
                            .h_full()
                            .opacity(progress),
                    );
            }
        } else {
            sidebar = sidebar.child(self.dialogs_panel(&self.login.chats, self.login.folder, cx));
        }
        if !self.login.loading_dialogs && self.login.dialogs_shown.elapsed().as_secs_f32() < 0.2 {
            window.request_animation_frame();
        }
        let menu = div()
            .id("rail-main-menu")
            .w_full()
            .h(px(54.))
            .relative()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center();
        let menu = self
            .ripple_sidebar("rail-main-menu".to_owned(), menu, cx)
            .child(self.icons.kit["sidebar_menu"].render())
            .on_click(cx.listener(|view, _, _, cx| {
                view.login.menu = true;
                view.login.menu_changed = std::time::Instant::now();
                cx.notify();
            }));
        div()
            .size_full()
            .flex()
            .bg(rgb(self.color(0x0e1621)))
            .text_color(rgb(self.color(0xf5f5f5)))
            .font_family("Open Sans")
            .when(self.rail_width() > 0., |root| {
                root.child(
                    div()
                        .w(px(self.rail_width()))
                        .flex()
                        .flex_col()
                        .h_full()
                        .flex_shrink_0()
                        .bg(rgb(self.color(0x0e1622)))
                        .child(menu)
                        .child(
                            div()
                                .id("filters-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .child(self.filter_rows(window, cx)),
                        ),
                )
            })
            .child(sidebar)
            .child(if self.login.selected_chat.is_some() {
                self.history(window, cx)
            } else {
                div()
                    .flex_1()
                    .h_full()
                    .relative()
                    .when(self.login.background.is_some(), |root| {
                        root.child(
                            gpui::img(self.login.background.as_ref().unwrap().clone())
                                .object_fit(gpui::ObjectFit::Fill)
                                .absolute()
                                .inset_0()
                                .size_full(),
                        )
                    })
                    .flex()
                    .pt(px(8.))
                    .pb(px(crate::ui::metrics::BUTTON_HEIGHT))
                    .justify_center()
                    .items_center()
                    .child(
                        div()
                            .rounded_full()
                            .px(px(12.))
                            .pt(px(3.))
                            .pb(px(4.))
                            .bg(gpui::rgba(
                                self.login
                                    .palette
                                    .get(&0x1e2c3b)
                                    .copied()
                                    .unwrap_or(0x1e2c3aff),
                            ))
                            .text_size(px(13.))
                            .child(
                                self.dialog_text(
                                    "empty_history",
                                    "Select a chat to start messaging",
                                ),
                            ),
                    )
            })
            .child(self.picker_dock(window, cx))
            .child(self.picker_popup(window, cx))
            .child(self.sending_overlay(window))
            .child(self.drawer(cx))
            .child(self.settings_layer(window, cx))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn snapshot_preserves_unicode_and_embedded_newlines() {
        let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let name = "Тест\tназвания";
        let preview = "First line\nSecond line";
        let image = hex(include_bytes!("../assets/icons/qr_logo.png"));
        let row = format!(
            "42\t{}\t{}\t3\t{image}\n",
            hex(name.as_bytes()),
            hex(preview.as_bytes())
        );
        let chats = super::decode(&hex(row.as_bytes()), &[]).unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].name, name);
        assert_eq!(chats[0].preview, preview);
        assert_eq!(chats[0].unread, 3);
        let updated = super::decode(&hex(row.as_bytes()), &chats).unwrap();
        assert!(std::sync::Arc::ptr_eq(&chats[0].avatar, &updated[0].avatar));
        assert!(super::decode("gg", &[]).is_none());
    }
}
