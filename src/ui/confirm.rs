use crate::{Welcome, chats::unhex};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};
use std::time::Instant;

pub struct Confirm {
    text: String,
    accept: String,
    cancel: String,
    shown: bool,
    changed: Instant,
}

impl Confirm {
    pub fn decode(data: &str) -> Option<Self> {
        let data = String::from_utf8(unhex(data)?).ok()?;
        let mut fields = data.split('\t');
        Some(Self {
            text: String::from_utf8(unhex(fields.next()?)?).ok()?,
            accept: String::from_utf8(unhex(fields.next()?)?).ok()?,
            cancel: String::from_utf8(unhex(fields.next()?)?).ok()?,
            shown: true,
            changed: Instant::now(),
        })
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
                        if let Some(state) = &mut view.login.warning {
                            state.close();
                        }
                        view.cancel_theme_transition();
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
                                    if let Some(state) = &mut view.login.warning {
                                        state.close();
                                    }
                                    view.cancel_theme_transition();
                                    cx.notify();
                                }),
                            ))
                            .child(button("night-accept", state.accept.clone(), cx).on_click(
                                cx.listener(|view, event: &gpui::ClickEvent, _, cx| {
                                    if let Some(state) = &mut view.login.warning {
                                        state.close();
                                    }
                                    view.change_theme("menu:night_confirm", event.position(), cx);
                                    cx.notify();
                                }),
                            )),
                    ),
            )
    }
}
