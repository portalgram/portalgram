use crate::{Welcome, chats::unhex};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};
use std::sync::Arc;
pub struct Profile {
    pub peer: Option<u64>,
    pub name: String,
    pub status: String,
    pub phone: String,
    pub username: String,
    pub photo: Arc<crate::ui::raster::Raster>,
}
pub fn decode_rows(data: &str) -> Option<Vec<(String, String)>> {
    String::from_utf8(unhex(data)?)
        .ok()?
        .lines()
        .map(|line| {
            let (id, text) = line.split_once('\t')?;
            Some((id.to_string(), String::from_utf8(unhex(text)?).ok()?))
        })
        .collect()
}
pub fn decode_profile(data: &str) -> Option<Profile> {
    let payload = String::from_utf8(unhex(data)?).ok()?;
    let mut fields = payload.split('\t');
    let name = String::from_utf8(unhex(fields.next()?)?).ok()?;
    let photo = Arc::new(crate::ui::raster::Raster::decode(&unhex(fields.next()?)?)?);
    let status = String::from_utf8(unhex(fields.next()?)?).ok()?;
    let phone = fields
        .next()
        .and_then(unhex)
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    let username = fields
        .next()
        .and_then(unhex)
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    Some(Profile {
        peer: fields
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value != 0),
        phone,
        username,
        name,
        status,
        photo,
    })
}
impl Welcome {
    pub fn drawer(&self, cx: &mut Context<Self>) -> Div {
        if !self.login.menu && self.login.menu_changed.elapsed().as_secs_f32() >= 0.2 {
            return div();
        }
        let elapsed = (self.login.menu_changed.elapsed().as_secs_f32() / 0.2).min(1.);
        let eased = (1. - (elapsed - 1.).powi(2)).max(0.).sqrt();
        let t = if self.login.menu { eased } else { 1. - eased };
        let mut cover = div()
            .h(px(134.))
            .flex_shrink_0()
            .relative()
            .bg(rgb(self.color(0x17212b)));
        if let Some(profile) = &self.login.profile {
            cover = cover
                .child(
                    profile
                        .photo
                        .render(48., 48., self.display_scale)
                        .absolute()
                        .left(px(24.))
                        .top(px(20.))
                        .size(px(48.)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(26.))
                        .top(px(84.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(profile.name.clone()),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(26.))
                        .top(px(103.))
                        .text_size(px(13.))
                        .text_color(rgb(self.color(0x6ab3f3)))
                        .child(profile.status.clone()),
                );
        }
        let mut rows = div().flex().flex_col().pt(px(6.));
        for (index, (action, title)) in self.login.menu_rows.iter().enumerate() {
            if index == 1 {
                rows = rows.child(div().h(px(1.)).bg(rgb(self.color(0x101921))).my(px(6.)));
            }
            let action = action.clone();
            let row = div()
                .id(index)
                .h(px(38.))
                .w_full()
                .relative()
                .flex()
                .items_center()
                .pl(px(21.))
                .pr(px(20.))
                .gap(px(16.))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(self.color(0x202b36))));
            let mut row = self.ripple_row(format!("menu:{action}"), row.flex_shrink_0(), cx);
            if let Some(icon) = self.icons.kit.get(match action.as_str() {
                "group" => "groups",
                "contacts" => "name_show",
                "calls" => "phone",
                "saved" => "saved_messages",
                "night" => "night_mode",
                "wallet" => "wallet-24x24",
                "news" => "news-24x24",
                key => key,
            }) {
                row = row.child(icon.render().flex_shrink_0());
            } else {
                row = row.child(div().size(px(24.)).flex_shrink_0());
            }
            row = row.child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title.clone()),
            );
            if action == "night" {
                let progress = (self.login.night_changed.elapsed().as_secs_f32() / 0.12).min(1.);
                row = row.child(div().absolute().right(px(19.)).top(px(9.)).child(
                    crate::ui::toggle::view(
                        if self.login.night {
                            progress
                        } else {
                            1. - progress
                        },
                        self.color(0x17212b),
                        self.color(0x6c7883),
                        self.color(0x6ab3f3),
                    ),
                ));
            }
            rows = rows.child(row.on_click(cx.listener(
                move |view, event: &gpui::ClickEvent, _, cx| {
                    if action != "night" {
                        view.login.menu = false;
                        view.login.menu_changed = std::time::Instant::now();
                    }
                    match action.as_str() {
                        "night" => {
                            view.change_theme("menu:night", event.position(), cx);
                        }
                        "saved" => {
                            if let Some(chat) = view
                                .login
                                .known_chats
                                .values()
                                .find(|chat| chat.saved)
                                .cloned()
                            {
                                view.login.open_chat(chat);
                            }
                        }
                        "settings" => view.settings.open(),
                        "profile" => {
                            view.open_my_profile();
                        }
                        _ => view.login.command(&format!("menu:{action}")),
                    }
                    cx.notify();
                },
            )));
        }
        let panel = div()
            .absolute()
            .left(px(-274. * (1. - t)))
            .top_0()
            .bottom_0()
            .w(px(274.))
            .occlude()
            .bg(rgb(self.color(0x17212b)))
            .flex()
            .flex_col()
            .child(cover)
            .child(
                div()
                    .id("main-menu-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .min_h_full()
                            .flex()
                            .flex_col()
                            .child(rows)
                            .child(div().flex_1())
                            .child(
                                div()
                                    .h(px(80.))
                                    .flex_shrink_0()
                                    .relative()
                                    .text_color(rgb(self.color(0x6d7883)))
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(25.))
                                            .bottom(px(38.))
                                            .text_size(px(13.))
                                            .child("PortalGram"),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(25.))
                                            .bottom(px(17.))
                                            .text_size(px(13.))
                                            .child(env!("CARGO_PKG_VERSION")),
                                    ),
                            ),
                    ),
            );
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("menu-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba(0x00000066))
                    .opacity(t)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.login.menu = false;
                        view.login.menu_changed = std::time::Instant::now();
                        cx.notify();
                    })),
            )
            .child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_profile_id_does_not_depend_on_saved_messages_being_loaded() {
        let hex = |bytes: &[u8]| {
            bytes
                .iter()
                .map(|value| format!("{value:02x}"))
                .collect::<String>()
        };
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let old = format!(
            "{}\t{}\t{}\t\t",
            hex(b"Test"),
            hex(png.get_ref()),
            hex(b"Status")
        );
        assert_eq!(decode_profile(&hex(old.as_bytes())).unwrap().peer, None);
        let current = format!("{old}\t9007199254740993");
        assert_eq!(
            decode_profile(&hex(current.as_bytes())).unwrap().peer,
            Some(9007199254740993)
        );
    }
}
