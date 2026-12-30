use gpui::{Div, div, prelude::*, px, rgb};

pub fn view(progress: f32, background: u32, off: u32, on: u32) -> Div {
    let blend = |shift: u32| {
        let a = ((off >> shift) & 255u32) as f32;
        let b = ((on >> shift) & 255u32) as f32;
        (a + (b - a) * progress).round() as u32
    };
    let foreground = blend(16) << 16 | blend(8) << 8 | blend(0);
    div()
        .w(px(34.))
        .h(px(20.))
        .relative()
        .child(
            div()
                .absolute()
                .left(px(3.))
                .top(px(3.))
                .w(px(28.))
                .h(px(14.))
                .rounded(px(7.))
                .bg(rgb(foreground)),
        )
        .child(
            div()
                .absolute()
                .left(px(1. + 14. * progress))
                .top(px(1.))
                .size(px(18.))
                .rounded_full()
                .border_2()
                .border_color(rgb(foreground))
                .bg(rgb(background)),
        )
}
