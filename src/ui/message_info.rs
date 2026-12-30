use crate::{Welcome, history::Message};
use gpui::{Div, TextRun, Window, div, font, prelude::*, px, rgb};
impl Welcome {
    pub fn message_info(&self, message: &Message, inverted: bool, window: &Window) -> Div {
        let run = TextRun {
            len: message.time.len(),
            font: font("Open Sans"),
            color: rgb(self.color(0xffffff)).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let time_width = f32::from(
            window
                .text_system()
                .shape_line(message.time.clone().into(), px(13.), &[run], None)
                .width(),
        )
        .ceil();
        let width = time_width + if message.out { 24. } else { 0. };
        let mut info = div().relative().w(px(width)).h(px(18.)).child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .whitespace_nowrap()
                .text_color(rgb(if inverted {
                    0xffffff
                } else {
                    self.color(if message.out { 0x7da8d3 } else { 0x7da8d4 })
                }))
                .child(message.time.clone()),
        );
        if message.out {
            let sending = matches!(message.receipt, 1 | 4);
            let image = if inverted {
                self.icons.inverted_receipts[if sending {
                    0
                } else if message.receipt == 2 {
                    1
                } else {
                    2
                }]
                .clone()
            } else {
                self.icons.receipt(message.receipt)
            };
            info = info.child(
                image
                    .render()
                    .absolute()
                    .left(px(width - 17. + if sending { 5. } else { 2. }))
                    .top(px(18. - 19. + if sending { 5. } else { 4. })),
            );
        }
        info
    }
}
