use crate::{Welcome, chats::unhex};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

#[derive(Clone)]
pub struct Folder {
    pub id: i32,
    pub title: String,
    pub icon: usize,
    pub unread: u32,
}

pub fn decode(data: &str) -> Option<Vec<Folder>> {
    let data = String::from_utf8(unhex(data)?).ok()?;
    data.lines()
        .map(|line| {
            let mut fields = line.split('\t');
            Some(Folder {
                id: fields.next()?.parse().ok()?,
                title: String::from_utf8(unhex(fields.next()?)?).ok()?,
                icon: fields.next()?.parse().ok()?,
                unread: fields.next()?.parse().ok()?,
            })
        })
        .collect()
}

impl Welcome {
    fn folder_text(&self, id: &str, fallback: &str) -> String {
        self.login
            .settings_rows
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| fallback.to_owned())
    }

    pub fn folder_settings(&self, cx: &mut Context<Self>) -> Div {
        let mut cover = div()
            .w_full()
            .pt(px(17.))
            .pb(px(22.))
            .flex()
            .flex_col()
            .items_center()
            .bg(rgb(self.color(0x101921)));
        cover = cover.child(div().size(px(74.)).when(self.login.illustration.is_some(), |root| {
            root.child(gpui::img(self.login.illustration.as_ref().unwrap().clone()).size_full())
        })).child(div().mt(px(21.)).px(px(30.)).text_size(px(13.)).line_height(px(18.)).text_center()
            .text_color(rgb(self.color(0x6d7883))).child(self.folder_text("filters_about", "Create folders for different groups of chats and quickly switch between them.")));
        let mut body = div().w_full().flex().flex_col().child(cover).child(
            div()
                .px(px(22.))
                .pt(px(22.))
                .pb(px(10.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(self.color(0x6ab3f3)))
                .child(self.folder_text("filters_subtitle", "My folders")),
        );
        for folder in self.login.filters.iter().filter(|folder| folder.id != 0) {
            let id = folder.id;
            let row = div()
                .id(("settings-folder", id as u64))
                .w_full()
                .h(px(64.))
                .relative()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(self.color(0x202b36))));
            let mut row = self.ripple_row(format!("settings-folder:{id}"), row, cx);
            if let Some(icons) = self.icons.folder_icons.get(folder.icon) {
                row = row.child(icons[0].render().absolute().left(px(18.)).top(px(16.)));
            }
            body = body.child(
                row.child(
                    div()
                        .absolute()
                        .left(px(64.))
                        .top(px(21.))
                        .text_size(px(13.))
                        .child(folder.title.clone()),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.settings.close();
                    view.login.command(&format!("filter_edit:{id}"));
                    cx.notify();
                })),
            );
        }
        let row = div()
            .id("create-folder")
            .w_full()
            .h(px(40.))
            .relative()
            .cursor_pointer()
            .hover(|style| style.bg(rgb(self.color(0x202b36))));
        body.child(
            self.ripple_row("create-folder".to_owned(), row, cx)
                .child(
                    div()
                        .absolute()
                        .left(px(20.))
                        .top(px(10.))
                        .size(px(20.))
                        .rounded_full()
                        .bg(rgb(self.color(0x5288ba)))
                        .child(self.icons.kit["settings_add"].render()),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(60.))
                        .top(px(10.))
                        .text_size(px(13.))
                        .text_color(rgb(self.color(0x6ab3f3)))
                        .child(self.folder_text("filters_create", "Create new folder")),
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.settings.close();
                    view.login.command("settings:folders");
                    cx.notify();
                })),
        )
    }

    pub fn rail_width(&self) -> f32 {
        if self.login.filters.len() > 1 {
            crate::ui::metrics::FILTERS_WIDTH - 4.
        } else {
            0.
        }
    }

    pub fn content_left(&self) -> f32 {
        self.rail_width() + crate::ui::metrics::DIALOGS_WIDTH
    }

    pub fn filter_rows(&self, window: &gpui::Window, cx: &mut Context<Self>) -> Div {
        let mut list = div().w_full().flex().flex_col();
        for folder in &self.login.filters {
            let id = folder.id;
            let active = id == self.login.active_filter;
            let mut font = gpui::font("Open Sans");
            font.weight = FontWeight::SEMIBOLD;
            let run = gpui::TextRun {
                len: folder.title.len(),
                font,
                color: rgb(0xffffff).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let lines = window
                .text_system()
                .shape_text(
                    folder.title.clone().into(),
                    px(11.),
                    &[run],
                    Some(px(self.rail_width() - 12.)),
                    Some(2),
                )
                .unwrap_or_default();
            let label_height = lines
                .iter()
                .map(|line| f32::from(line.size(px(16.)).height))
                .sum::<f32>()
                .clamp(16., 32.);
            let row = div()
                .id(("filter", id as u64))
                .w_full()
                .h(px(62. + label_height - 16.))
                .flex_shrink_0()
                .relative()
                .cursor_pointer()
                .when(active, |s| s.bg(rgb(self.color(0x17212e))));
            let mut row = self.ripple_sidebar(format!("filter:{id}"), row, cx);
            if let Some(icons) = self.icons.folder_icons.get(folder.icon) {
                row = row.child(
                    icons[usize::from(active)]
                        .render()
                        .absolute()
                        .left(px(18.))
                        .top(px(6.)),
                );
            }
            row = row.child(
                div()
                    .absolute()
                    .left(px(6.))
                    .right(px(6.))
                    .top(px(40.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .max_h(px(32.))
                    .overflow_hidden()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_center()
                    .text_color(rgb(self.color(if active { 0x6ab3f8 } else { 0x768c9e })))
                    .child(folder.title.clone()),
            );
            if folder.unread > 0 {
                row = row.child(
                    div()
                        .absolute()
                        .right(px(10.))
                        .top(px(7.))
                        .h(px(17.))
                        .px(px(4.))
                        .rounded_full()
                        .bg(rgb(self.color(0x4082bc)))
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(rgb(0xffffff))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if folder.unread > 999 {
                            "99+".to_owned()
                        } else {
                            folder.unread.to_string()
                        }),
                );
            }
            list = list.child(row.on_click(cx.listener(move |view, _, _, cx| {
                view.login.command(&format!("filter:{id}"));
                cx.notify();
            })));
        }
        list
    }
}
