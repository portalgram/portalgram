use super::{Page, preferences::Preference};
use crate::Welcome;
use gpui::{Context, Div, div, prelude::*, px, rgb};

pub(crate) fn scope_index(scope: &str) -> Option<u8> {
    match scope {
        "private" => Some(0),
        "groups" => Some(1),
        "channels" => Some(2),
        _ => None,
    }
}
pub(super) fn scope(index: u8) -> &'static str {
    match index {
        0 => "private",
        1 => "groups",
        _ => "channels",
    }
}
impl Welcome {
    pub(super) fn change_notification_type(&mut self, id: &str, value: u16) {
        let Page::NotificationType(index) = self.settings.page else {
            return;
        };
        if !matches!(id, "enabled" | "sound" | "volume") {
            return;
        }
        if matches!(id, "enabled" | "sound") {
            let group = if id == "enabled" {
                "sound_group"
            } else {
                "tone_group"
            };
            if let Some(row) = self.login.notification_preferences[index as usize]
                .iter_mut()
                .find(|r| r.id == group)
            {
                row.set(value);
            }
        }
        if let Some(row) = self.login.notification_preferences[index as usize]
            .iter_mut()
            .find(|r| r.id == id && r.enabled)
        {
            if row.value == value {
                return;
            }
            row.set(value);
            self.login.command(&format!(
                "notification:action:{}|{id}|{value}",
                scope(index)
            ));
        }
    }
    pub(super) fn open_notification_menu(&mut self, peer: u64, origin: gpui::Point<gpui::Pixels>) {
        if let Page::NotificationType(index) = self.settings.page {
            self.notification_context(scope(index), peer, origin);
        }
    }
    pub(super) fn notification_action(&mut self, id: &str, _cx: &mut Context<Self>) {
        let Page::NotificationType(index) = self.settings.page else {
            return;
        };
        if id == "clear" {
            let rows = &self.login.notification_preferences[index as usize];
            let Some(confirm) = rows.iter().find(|r| r.id == "clear_confirm") else {
                return;
            };
            let title = rows
                .iter()
                .find(|r| r.id == "clear")
                .map(|r| r.title.clone())
                .unwrap_or_default();
            let cancel = rows
                .iter()
                .find(|r| r.id == "cancel_label")
                .map(|r| r.title.clone())
                .unwrap_or_default();
            self.login.warning = Some(
                crate::ui::confirm::Confirm::action(
                    confirm.title.clone(),
                    confirm.details.clone(),
                    cancel,
                    format!("notification:action:{}|clear", scope(index)),
                )
                .with_title(title)
                .attention(),
            );
        } else if matches!(id, "tone" | "add") {
            self.login
                .command(&format!("notification:action:{}|{id}", scope(index)));
        }
    }
    pub(super) fn notification_exception(&self, row: &Preference, cx: &mut Context<Self>) -> Div {
        let Some(peer) = row
            .id
            .strip_prefix("exception:")
            .and_then(|v| v.parse::<u64>().ok())
        else {
            return div();
        };
        let Page::NotificationType(index) = self.settings.page else {
            return div();
        };
        let remove = self.login.notification_preferences[index as usize]
            .iter()
            .find(|r| r.id == "remove_label")
            .map(|r| r.title.clone())
            .unwrap_or_default();
        let mut photo = div()
            .size(px(40.))
            .rounded_full()
            .overflow_hidden()
            .flex_shrink_0();
        if let Some(avatar) = &row.avatar {
            photo = photo.child(avatar.render(40., 40., self.display_scale));
        }
        let remove_button = div()
            .id(("exception-remove", peer))
            .h(px(32.))
            .px(px(8.))
            .cursor_pointer()
            .text_color(rgb(self.color(0x6ab3f3)))
            .text_size(px(13.))
            .flex()
            .items_center()
            .child(remove);
        let body = div()
            .id(("notification-exception", peer))
            .h(px(58.))
            .w_full()
            .px(px(18.))
            .gap(px(12.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(photo)
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .text_size(px(13.))
                    .child(div().truncate().child(row.title.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(self.color(0x708499)))
                            .child(row.details.clone()),
                    ),
            )
            .child(
                self.ripple_row(format!("exception-remove-{peer}"), remove_button, cx)
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.stop_propagation()),
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.login.command(&format!(
                            "notification:action:{}|reset|{peer}",
                            scope(index)
                        ));
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        div().child(
            self.ripple_row(format!("notification-exception-{peer}"), body, cx)
                .on_click(cx.listener(move |v, event: &gpui::ClickEvent, _, cx| {
                    v.open_notification_menu(peer, event.position());
                    cx.notify();
                }))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |v, event: &gpui::MouseDownEvent, _, cx| {
                        v.open_notification_menu(peer, event.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn notification_scopes_are_closed_and_roundtrip() {
        for index in 0..3 {
            assert_eq!(super::scope_index(super::scope(index)), Some(index));
        }
        assert!(super::scope_index("private|other").is_none());
        assert!(super::scope_index("reactions").is_none());
    }
}
