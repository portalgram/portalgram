use crate::{Welcome, history::ReplyPreview};
use gpui::{Div, div, prelude::*, px, rgb, rgba};

impl Welcome {
    pub fn reply_preview(&self, reply: &ReplyPreview, width: f32) -> gpui::Stateful<Div> {
        let height = reply.height - super::metrics::REPLY_TOP - super::metrics::REPLY_BOTTOM;
        div()
            .id(("reply-preview", reply.id as u64))
            .relative()
            .w(px(width))
            .h(px(height))
            .mt(px(super::metrics::REPLY_TOP))
            .flex_shrink_0()
            .rounded(px(5.))
            .bg(rgba(reply.background))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .bg(rgb(reply.foreground)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(11.))
                    .right(px(6.))
                    .top(px(2.))
                    .text_size(px(13.))
                    .line_height(px(super::text::LINE_HEIGHT))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(reply.foreground))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(reply.sender.clone()),
                    )
                    .child(
                        div()
                            .text_color(rgb(self.color(0xf5f5f6)))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(reply.text.replace(['\r', '\n'], " ")),
                    ),
            )
    }
}
