use crate::{Welcome, chats::unhex};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};
use std::time::Instant;

pub struct Confirm {
    command: Option<String>,
    text: String,
    accept: String,
    cancel: String,
    shown: bool,
    changed: Instant,
}

impl Confirm {
    pub(crate) fn action(text: String, accept: String, cancel: String, command: String) -> Self {
        Self {
            command: Some(command),
            text,
            accept,
            cancel,
            shown: true,
            changed: Instant::now(),
        }
    }
    pub fn decode(data: &str) -> Option<Self> {
        let data = String::from_utf8(unhex(data)?).ok()?;
        let mut fields = data.split('\t');
        Some(Self {
            command: None,
            text: String::from_utf8(unhex(fields.next()?)?).ok()?,
            accept: String::from_utf8(unhex(fields.next()?)?).ok()?,
            cancel: String::from_utf8(unhex(fields.next()?)?).ok()?,
            shown: true,
            changed: Instant::now(),
        })
    }
    pub fn decode_action(data: &str) -> Option<Self> {
        let (token, data) = data.split_once('|')?;
        let token = token.parse::<u64>().ok()?;
        let mut state = Self::decode(data)?;
        state.command = Some(format!("context_confirm:{token}"));
        Some(state)
    }
    fn cancel_command(&self) -> Option<String> {
        self.command
            .as_ref()
            .filter(|command| command.starts_with("context_confirm:"))
            .map(|command| command.replace("context_confirm:", "context_cancel:"))
    }
    pub fn close(&mut self) {
        self.shown = false;
        self.changed = Instant::now();
    }
    pub fn visible(&self) -> bool {
        self.shown || self.changed.elapsed().as_secs_f32() < 0.2
    }
}

impl Welcome {
    pub fn accept_confirmation(
        &mut self,
        origin: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        let command = self
            .login
            .warning
            .as_ref()
            .and_then(|state| state.command.clone());
        if let Some(state) = self.login.warning.as_mut() {
            state.close();
        }
        if let Some(command) = command {
            self.login.command(&command);
        } else {
            self.change_theme("menu:night_confirm", origin, cx);
        }
    }

    pub fn cancel_confirmation(&mut self) {
        if let Some(state) = self.login.warning.as_mut() {
            let command = state.cancel_command();
            state.close();
            if let Some(command) = command {
                self.login.command(&command);
            }
        }
        self.cancel_theme_transition();
    }
    pub fn confirmation(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(state) = self.login.warning.as_ref().filter(|s| s.visible()) else {
            return div();
        };
        let elapsed = (state.changed.elapsed().as_secs_f32() / 0.2).min(1.);
        let opacity = if state.shown { elapsed } else { 1. - elapsed };
        if elapsed < 1. {
            window.request_animation_frame();
        }
        let button = |id: &'static str, text: String, cx: &mut Context<Self>| {
            let row = div()
                .id(id)
                .px(px(15.))
                .h(px(34.))
                .rounded(px(4.))
                .relative()
                .cursor_pointer()
                .flex()
                .items_center();
            self.ripple_row(id.to_owned(), row, cx).child(
                div()
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(self.color(0x6ab3f6)))
                    .child(text),
            )
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("confirm-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba(0x00000066))
                    .opacity(if state.shown {
                        (1. - (elapsed - 1.).powi(2)).max(0.).sqrt()
                    } else {
                        opacity
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.cancel_confirmation();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .w(px(320.))
                    .font_family("Open Sans")
                    .pt(px(8.))
                    .rounded(px(8.))
                    .occlude()
                    .bg(rgb(self.color(0x17212d)))
                    .opacity(opacity)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px(px(24.))
                            .pt(px(14.))
                            .pb(px(8.))
                            .text_size(px(14.))
                            .line_height(px(22.))
                            .text_color(rgb(self.color(0xf5f5fd)))
                            .child(state.text.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .px(px(10.))
                            .pt(px(10.))
                            .pb(px(10.))
                            .gap(px(6.))
                            .child(button("night-cancel", state.cancel.clone(), cx).on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.cancel_confirmation();
                                    cx.notify();
                                }),
                            ))
                            .child(button("night-accept", state.accept.clone(), cx).on_click(
                                cx.listener(|view, event: &gpui::ClickEvent, _, cx| {
                                    view.accept_confirmation(event.position(), cx);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
    }
}

#[cfg(test)]
mod action_tests {
    #[test]
    fn cancel_never_executes_a_pack_mutation() {
        let state = super::Confirm::action(
            "Remove?".into(),
            "Remove".into(),
            "Cancel".into(),
            "pack_action:7|remove".into(),
        );
        assert_eq!(state.cancel_command(), None);
        let state = super::Confirm::action(
            "Delete?".into(),
            "Delete".into(),
            "Cancel".into(),
            "context_confirm:42".into(),
        );
        assert_eq!(state.cancel_command().as_deref(), Some("context_cancel:42"));
    }
}
