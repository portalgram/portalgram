use crate::ui::icons::Icon;
use crate::ui::icons::Icons;
use gpui::{Div, Window, WindowControlArea, div, prelude::*, px, rgb};

pub const HEIGHT: i32 = 24;
impl Icons {
    pub fn bar(&self, window: &Window, palette: &std::collections::BTreeMap<u32, u32>) -> Div {
        let color = |value| palette.get(&value).copied().unwrap_or(value);
        use WindowControlArea::*;
        let button = |id: &'static str, area, mask: &Icon, hover| {
            div()
                .id(id)
                .w(px(36.))
                .h_full()
                .window_control_area(area)
                .hover(move |style| style.bg(rgb(hover)))
                .child(mask.render())
        };
        let zoom = if window.is_maximized() {
            &self.restore
        } else {
            &self.maximize
        };
        div()
            .w_full()
            .h(px(HEIGHT as f32))
            .flex_shrink_0()
            .flex()
            .bg(rgb(color(if window.is_window_active() {
                0x242f3e
            } else {
                0x242f3f
            })))
            .child(div().flex_1().h_full().window_control_area(Drag))
            .child(button("minimize", Min, &self.minimize, color(0x2b3948)))
            .child(button("zoom", Max, zoom, color(0x2b3948)))
            .child(button("close", Close, &self.close, 0xe81123))
    }
}
