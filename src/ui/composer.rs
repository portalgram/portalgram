use super::metrics as st;
use crate::Welcome;
use gpui::{Context, Div, div, prelude::*, px, rgb};

impl Welcome {
    pub fn compose_width(&self, window: &gpui::Window) -> f32 {
        (f32::from(window.viewport_size().width)
            - self.content_left()
            - self.picker_reserved()
            - 2. * st::SEND_RIGHT
            - 3. * st::BUTTON_WIDTH)
            .max(40.)
    }

    pub fn compose_layout(&self, window: &gpui::Window) -> super::text::Layout {
        super::text::Layout::new(
            &self.login.compose,
            self.compose_width(window),
            st::FONT_SIZE,
            self.color(0xf5f5f8),
            super::text::LINE_HEIGHT,
            window,
        )
    }

    pub fn compose_field_height(&self, window: &gpui::Window) -> f32 {
        (self.compose_layout(window).height + 10.).clamp(st::FIELD_HEIGHT, st::FIELD_MAX_HEIGHT)
    }

    fn compose_button(
        &self,
        id: &'static str,
        icon: super::icons::Icon,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let button = div()
            .id(id)
            .relative()
            .cursor_pointer()
            .w(px(st::BUTTON_WIDTH))
            .h(px(st::BUTTON_HEIGHT))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center();
        self.ripple_icon(format!("composer:{id}"), button, (22., 23.), 40., cx)
            .child(if id == "emoji" {
                let (width, height) = icon.dimensions();
                let color = icon.foreground();
                div()
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .child(icon.render())
                    .child(
                        gpui::canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let skipx = (width / 4.).floor();
                                let skipy = (height / 4.).floor();
                                let line = st::COMPOSER_EMOJI_LINE;
                                let inner = gpui::Bounds::new(
                                    bounds.origin
                                        + gpui::point(px(skipx - line / 2.), px(skipy - line / 2.)),
                                    gpui::size(
                                        px(width - 2. * skipx + line),
                                        px(height - 2. * skipy + line),
                                    ),
                                );
                                window.paint_quad(gpui::quad(
                                    inner,
                                    px((width - 2. * skipx + line) / 2.),
                                    gpui::rgba(0),
                                    px(line),
                                    rgb(color),
                                    gpui::BorderStyle::default(),
                                ));
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
            } else {
                div().child(icon.render())
            })
    }

    pub fn composer(&self, window: &mut gpui::Window, cx: &mut Context<Self>) -> Div {
        let layout = self.compose_layout(window);
        let field_height = self.compose_field_height(window);
        let scroll = (layout.height + 10. - field_height).max(0.);
        let caret_x = layout.last_x;
        let caret_y = layout.last_y + 5. - scroll;
        let focused = self.focus.is_focused(window)
            && window.is_window_active()
            && !self.login.search_focused
            && !self.picker.focused;
        let field = div()
            .h(px(field_height + 2. * st::SEND_PADDING))
            .flex_shrink_0()
            .relative()
            .bg(rgb(self.color(0x17212c)))
            .child(
                div()
                    .absolute()
                    .left(px(st::SEND_RIGHT))
                    .top(px(field_height + 2. * st::SEND_PADDING - st::BUTTON_HEIGHT))
                    .child(self.compose_button("attach", self.icons.attach.clone(), cx)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(st::SEND_RIGHT + st::BUTTON_WIDTH))
                    .right(px(st::SEND_RIGHT + 2. * st::BUTTON_WIDTH))
                    .top(px(st::SEND_PADDING))
                    .h(px(field_height))
                    .id("compose-field")
                    .relative()
                    .overflow_hidden()
                    .cursor(gpui::CursorStyle::IBeam)
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.login.search_focused = false;
                        view.picker.focused = false;
                        window.focus(&view.focus, cx);
                        view.caret_since = std::time::Instant::now();
                        view.caret_lit = true;
                        cx.notify();
                    }))
                    .when(
                        focused && self.caret_lit && !self.waiting_field_text(),
                        |field| {
                            field.child(
                                div()
                                    .absolute()
                                    .left(px(caret_x))
                                    .top(px(caret_y))
                                    .w(px(1.))
                                    .h(px(18.))
                                    .bg(rgb(self.color(0xf5f5f5))),
                            )
                        },
                    )
                    .child(div().absolute().left_0().top(px(5. - scroll)).child(
                        if self.login.compose.is_empty() {
                            super::text::Layout::new(
                                if self.waiting_field_text() {
                                    ""
                                } else {
                                    "Write a message..."
                                },
                                self.compose_width(window),
                                st::FONT_SIZE,
                                self.color(0x6d7884),
                                super::text::LINE_HEIGHT,
                                window,
                            )
                            .render(super::text::LINE_HEIGHT)
                        } else {
                            layout.render(super::text::LINE_HEIGHT)
                        },
                    )),
            )
            .child(
                div()
                    .absolute()
                    .right(px(st::SEND_RIGHT + st::BUTTON_WIDTH))
                    .top(px(field_height + 2. * st::SEND_PADDING - st::BUTTON_HEIGHT))
                    .child(
                        self.compose_button("emoji", self.icons.emoji.clone(), cx)
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.toggle_picker();
                                window.focus(&view.focus, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .right(px(st::SEND_RIGHT))
                    .top(px(field_height + 2. * st::SEND_PADDING - st::BUTTON_HEIGHT))
                    .child(
                        self.compose_button(
                            "send",
                            if self.login.compose.is_empty() {
                                self.icons.record.clone()
                            } else {
                                self.icons.send.clone()
                            },
                            cx,
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.submit_message(window, cx);
                            cx.notify();
                        })),
                    ),
            );
        let mut root = div().flex().flex_col().flex_shrink_0();
        if let Some(reply) = &self.login.reply {
            root = root.child(
                div()
                    .h(px(crate::ui::metrics::REPLY_HEADER_HEIGHT))
                    .relative()
                    .bg(rgb(self.color(0x17212c)))
                    .child(
                        self.icons.kit["compose_reply"]
                            .render()
                            .absolute()
                            .left(px(7.))
                            .top(px(7.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(crate::ui::metrics::REPLY_HEADER_SKIP))
                            .right(px(60.))
                            .top(px(6.))
                            .overflow_hidden()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(self.color(0x6ab3f3)))
                                    .line_height(px(crate::ui::text::LINE_HEIGHT))
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(reply.sender.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(self.color(0xf5f5f5)))
                                    .line_height(px(crate::ui::text::LINE_HEIGHT))
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(reply.text.replace(['\r', '\n'], " ")),
                            ),
                    )
                    .child(
                        div()
                            .id("cancel-reply")
                            .absolute()
                            .right_0()
                            .top_0()
                            .size(px(crate::ui::metrics::REPLY_HEADER_HEIGHT))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.icons.kit["reply_cancel"].render())
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.login.reply = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        root.child(field)
    }
}
