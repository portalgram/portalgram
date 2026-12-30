use crate::{Welcome, login::Page};
use gpui::{Context, Div, FontWeight, IntoElement, div, img, prelude::*, px, rgb};

fn row(y: i32) -> Div {
    div()
        .absolute()
        .top(px(y as f32))
        .w_full()
        .flex()
        .justify_center()
}

fn label(value: impl Into<gpui::SharedString>, size: f32, fg: u32) -> Div {
    div()
        .font_family("Open Sans")
        .text_size(px(size))
        .text_color(rgb(fg))
        .child(value.into())
}

fn phone_field(value: String, width: f32, focused: bool, padding: f32) -> Div {
    div()
        .w(px(width))
        .h(px(61.))
        .border_b_1()
        .border_color(rgb(if focused { 0x6ab3f3 } else { 0x303f4b }))
        .pt(px(27.))
        .px(px(padding))
        .text_size(px(16.))
        .text_color(rgb(0xeeeeee))
        .child(value)
}

impl Welcome {
    pub fn screen(
        &self,
        _width: i32,
        height: i32,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.login.page == Page::Chats {
            return self.chat_list(window, cx);
        }
        let state = &self.login;
        let country = &state.countries[state.selected];
        let top = ((height - 406) / 2).max(76);
        let t = (state.changed.elapsed().as_secs_f32() / 0.2).min(1.0);
        let shift = (1.0 - t).powi(3) * if state.back { -60.0 } else { 60.0 };
        if t < 1.0 {
            window.request_animation_frame();
        }
        let mut body = div().absolute().size_full().left(px(shift)).opacity(t);
        let link = |id: &'static str, text: &'static str| {
            div()
                .id(id)
                .text_color(rgb(0x6ab3f3))
                .text_size(px(14.))
                .cursor_pointer()
                .hover(|style| style.underline())
                .child(text)
        };
        let field = |value: String| {
            div()
                .w(px(300.))
                .h(px(42.))
                .border_b_2()
                .border_color(rgb(0x2f6ea5))
                .flex()
                .items_center()
                .text_size(px(17.))
                .text_color(rgb(0xeeeeee))
                .child(value)
        };
        let heading = |title: String, subtitle: &'static str| {
            div()
                .child(
                    row(top + 1)
                        .child(label(title, 22., 0xeeeeee).font_weight(FontWeight::SEMIBOLD)),
                )
                .child(
                    row(top + 34).child(
                        label(subtitle, 15., 0x72879b)
                            .text_center()
                            .line_height(px(24.)),
                    ),
                )
        };
        if state.page != Page::Countries {
            body = body.child(
                div().absolute().left(px(0.)).top(px(0.)).child(
                    div()
                        .id("back")
                        .size(px(56.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .child(self.icons.back.render())
                        .on_click(cx.listener(|view, _, _, cx| {
                            match view.login.page {
                                Page::Qr => view.login.show(Page::Start, true),
                                Page::Phone => view.login.command("qr"),
                                Page::Code => view.login.command("native"),
                                _ => {}
                            }
                            cx.notify();
                        })),
                ),
            );
        }
        match state.page {
            Page::Qr => {
                let mut qr = div()
                    .size(px(204.))
                    .bg(rgb(0x17212b))
                    .flex()
                    .items_center()
                    .justify_center();
                if let Some(matrix) = state.qr.as_ref() {
                    qr = qr.child(img(matrix.clone()).size(px(204.)));
                } else {
                    qr = qr.child(
                        img(std::sync::Arc::new(gpui::Image::from_bytes(
                            gpui::ImageFormat::Png,
                            include_bytes!("../assets/icons/qr_waiting.png").to_vec(),
                        )))
                        .size(px(204.)),
                    );
                }
                body = body.child(row(top - 18).child(qr)).child(
                    row(top + 196).child(
                        label("Scan From Mobile Telegram", 20., 0xeeeeee)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
                );
                for (n, step) in [
                    "Open Telegram on your phone",
                    "Go to Settings > Devices > Link Desktop Device",
                    "Scan this image to Log In",
                ]
                .iter()
                .enumerate()
                {
                    body = body.child(
                        row(top + 240 + 26 * n as i32).child(
                            div()
                                .w(px(292.))
                                .flex()
                                .gap_2()
                                .child(
                                    label(format!("{}.", n + 1), 13., 0xe9e8e8)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .w(px(12.))
                                        .flex_shrink_0()
                                        .text_right(),
                                )
                                .child(label(*step, 13., 0xe9e8e8)),
                        ),
                    );
                }
                body = body.child(row(top + 360).child(
                    link("phone", "Log in using phone number").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.login.command("phone");
                            cx.notify();
                        },
                    )),
                ));
                body = body.child(row(top + 392).child(
                    link("file-session", "Log in using file session").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.toast = Some(std::time::Instant::now());
                            cx.notify();
                        },
                    )),
                ));
                if let Some(start) = self.toast {
                    let seconds = start.elapsed().as_secs_f32();
                    if seconds < 3.0 {
                        window.request_animation_frame();
                        let alpha = (seconds / 0.2).min(3. - seconds).min(1.);
                        body = body.child(
                            row(height / 2 - 22).child(
                                div()
                                    .rounded(px(8.))
                                    .opacity(alpha)
                                    .bg(gpui::rgba(0x000000bb))
                                    .px(px(19.))
                                    .py(px(13.))
                                    .child(label("In dev...", 13., 0xffffff)),
                            ),
                        );
                    }
                }
            }
            Page::Countries => {
                let mut list = div()
                    .id("country-scroll")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll();
                for (i, country) in state
                    .countries
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.matches(&state.search))
                {
                    list = list.child(
                        div()
                            .id(i)
                            .flex()
                            .justify_between()
                            .items_center()
                            .px_4()
                            .h(px(40.))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x232e3c)))
                            .child(label(country.name, 14., 0xeeeeee))
                            .child(label(format!("+{}", country.prefix), 14., 0x6ab3f3))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.login.select(i);
                                cx.notify();
                            })),
                    );
                }
                let dialog = div()
                    .w(px(360.))
                    .h(px((height - 60).clamp(200, 580) as f32))
                    .bg(rgb(0x17212b))
                    .rounded(px(8.))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .p_4()
                            .child(label("Select Country", 18., 0xeeeeee))
                            .child(
                                div()
                                    .id("cancel")
                                    .child(self.icons.close.render().w(px(36.)).h(px(24.)))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.login.show(Page::Phone, true);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(div().px_4().pb_2().child(field(if state.search.is_empty() {
                        "Search".into()
                    } else {
                        state.search.clone()
                    })))
                    .child(list);
                body = body
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::rgba(0x00000066))
                    .child(dialog);
            }
            Page::Phone => {
                body = body
                    .child(
                        row(top + 1).child(
                            label("Your Phone Number", 17., 0xeeeeee)
                                .font_weight(FontWeight::SEMIBOLD)
                                .w(px(300.)),
                        ),
                    )
                    .child(
                        row(top + 34).child(
                            label(
                                "Please confirm your country code\nand enter your phone number.",
                                13.,
                                0x72879b,
                            )
                            .line_height(px(20.))
                            .w(px(300.)),
                        ),
                    )
                    .child(
                        row(top + 96).child(
                            div()
                                .id("countries")
                                .cursor_pointer()
                                .child(
                                    phone_field(country.name.to_string(), 300., false, 3.)
                                        .flex()
                                        .justify_between()
                                        .child(self.icons.dropdown.render()),
                                )
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.login.show(Page::Countries, false);
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        row(top + 163).child(
                            div()
                                .w(px(300.))
                                .flex()
                                .gap(px(11.))
                                .child(phone_field(format!("+{}", country.prefix), 64., false, 3.))
                                .child(phone_field(state.phone.clone(), 225., true, 12.)),
                        ),
                    )
                    .child(row(top + 368).child(
                        link("qr", "Quick log in using QR code").on_click(cx.listener(
                            |view, _, _, cx| {
                                view.login.command("qr");
                                cx.notify();
                            },
                        )),
                    ));
            }
            Page::Code => {
                body = body.child(heading(
                    format!("+{} {}", country.prefix, state.phone),
                    "We've sent an activation code to your phone.\nPlease enter it below.",
                ));
                let mut digits = div().flex().gap_2();
                for i in 0..state.length {
                    let ch = state
                        .code
                        .chars()
                        .nth(i)
                        .map(|c| c.to_string())
                        .unwrap_or_default();
                    digits = digits.child(
                        label(ch, 24., 0xeeeeee)
                            .w(px(32.))
                            .h(px(46.))
                            .text_center()
                            .border_b_2()
                            .border_color(rgb(if i == state.code.len() {
                                0x2f6ea5
                            } else {
                                0x374858
                            })),
                    );
                }
                body = body.child(row(top + 110).child(digits));
            }
            Page::Chats | Page::Start => {}
        }
        if state.page == Page::Phone {
            body = body.child(
                row(top + 266).child(
                    self.ripple_active(
                        "login-next".to_owned(),
                        div()
                            .id("next")
                            .cursor_pointer()
                            .flex()
                            .justify_center()
                            .items_center()
                            .w(px(300.))
                            .h(px(42.))
                            .rounded(px(6.))
                            .bg(rgb(0x2f6ea5)),
                        cx,
                    )
                    .child(label(if state.busy { "…" } else { "Next" }, 14., 0xffffff))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.login.next();
                        cx.notify();
                    })),
                ),
            );
        }
        if let Some(error) = state.error {
            body = body.child(row(top + 335).child(label(error, 13., 0xc43c3c)));
        }

        body
    }
}
