use super::preferences::Options;
use crate::{Welcome, ui::metrics as st};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb, rgba};
use std::time::Instant;

pub struct Choice {
    id: String,
    options: Options,
    value: u16,
    previous: u16,
    selected: Instant,
    opened: Instant,
    closing: Option<Instant>,
}
impl Choice {
    pub fn new(id: String, value: u16, options: Options) -> Self {
        Self {
            id,
            value,
            previous: value,
            options,
            selected: Instant::now(),
            opened: Instant::now(),
            closing: None,
        }
    }
    pub fn visible(&self) -> bool {
        self.closing
            .is_none_or(|start| start.elapsed().as_secs_f32() < 0.2)
    }
    pub fn close(&mut self) {
        self.closing.get_or_insert_with(Instant::now);
    }
    fn select(&mut self, value: u16) {
        if self.value != value && self.options.items.iter().any(|(id, _)| *id == value) {
            self.previous = self.value;
            self.value = value;
            self.selected = Instant::now();
        }
    }
    fn step(&mut self, delta: isize) {
        let index = self
            .options
            .items
            .iter()
            .position(|(id, _)| *id == self.value)
            .unwrap_or(0);
        let next = (index as isize + delta).rem_euclid(self.options.items.len() as isize) as usize;
        self.select(self.options.items[next].0);
    }
    fn progress(&self, value: u16) -> f32 {
        let t = (self.selected.elapsed().as_secs_f32() / 0.18).min(1.);
        let from = if self.previous == value { 1. } else { 0. };
        let to = if self.value == value { 1. } else { 0. };
        from + (to - from) * t
    }
}
impl Welcome {
    fn accept_preference_choice(&mut self) {
        let Some(choice) = self
            .settings
            .choice
            .as_mut()
            .filter(|choice| choice.closing.is_none())
        else {
            return;
        };
        let id = choice.id.clone();
        let value = choice.value;
        choice.close();
        self.change_preference(&id, value);
    }
    pub(crate) fn preference_choice_key(&mut self, key: &str) -> bool {
        let Some(choice) = self
            .settings
            .choice
            .as_mut()
            .filter(|choice| choice.visible())
        else {
            return false;
        };
        if choice.closing.is_some() {
            return true;
        }
        match key {
            "escape" => choice.close(),
            "enter" => self.accept_preference_choice(),
            "up" | "left" => choice.step(-1),
            "down" | "right" => choice.step(1),
            _ => {}
        }
        true
    }
    pub(crate) fn preference_choice(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(choice) = self
            .settings
            .choice
            .as_ref()
            .filter(|choice| choice.visible())
        else {
            return div();
        };
        let opacity = choice
            .closing
            .map(|start| 1. - (start.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or((choice.opened.elapsed().as_secs_f32() / 0.2).min(1.));
        if opacity < 1. || choice.selected.elapsed().as_secs_f32() < 0.18 {
            window.request_animation_frame();
        }
        let mut options = div().flex().flex_col();
        for (index, (value, label)) in choice.options.items.iter().enumerate() {
            let value = *value;
            let amount = choice.progress(value);
            let off = self.color(0x6c7884);
            let on = self.color(0x5288c1);
            let channel = |shift: u32| {
                let a = ((off >> shift) & 255) as f32;
                let b = ((on >> shift) & 255) as f32;
                (a + (b - a) * amount).round() as u32
            };
            let color = channel(16) << 16 | channel(8) << 8 | channel(0);
            let dot = (st::RADIO_DIAMETER - 2. * st::RADIO_DOT_SKIP) * amount;
            let radio = div()
                .relative()
                .size(px(st::RADIO_DIAMETER))
                .child(
                    div()
                        .absolute()
                        .inset(px(st::RADIO_OUTER_SKIP))
                        .rounded_full()
                        .border(px(st::RADIO_THICKNESS))
                        .border_color(rgb(color)),
                )
                .when(dot > 0., |radio| {
                    radio.child(
                        div()
                            .absolute()
                            .left(px((st::RADIO_DIAMETER - dot) / 2.))
                            .top(px((st::RADIO_DIAMETER - dot) / 2.))
                            .size(px(dot))
                            .rounded_full()
                            .bg(rgb(color)),
                    )
                });
            let row = div()
                .id(("preference-option", index))
                .relative()
                .w_full()
                .h(px(st::RADIO_DIAMETER + st::CHOICE_ROW_SKIP))
                .px(px(st::CHOICE_BOX_SIDE))
                .pb(px(st::CHOICE_ROW_SKIP))
                .flex()
                .items_center()
                .gap(px(st::CHOICE_LABEL_SKIP))
                .cursor_pointer()
                .child(radio)
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(self.color(0xf5f5f5)))
                        .child(label.clone()),
                );
            options = options.child(
                self.ripple_toggle(
                    format!("preference-option-{index}"),
                    row,
                    (
                        st::CHOICE_BOX_SIDE + st::RADIO_DIAMETER / 2.,
                        st::RADIO_DIAMETER / 2.,
                    ),
                    st::RADIO_DIAMETER + 2. * st::RADIO_RIPPLE_PADDING,
                    cx,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(choice) = view.settings.choice.as_mut() {
                        choice.select(value);
                    }
                    cx.stop_propagation();
                    cx.notify();
                })),
            );
        }
        let button = |id: &'static str, text: String, cx: &mut Context<Self>| {
            let button = div()
                .id(id)
                .relative()
                .h(px(st::CHOICE_BUTTON_HEIGHT))
                .px(px(st::CHOICE_BUTTON_SIDE))
                .rounded(px(4.))
                .flex()
                .items_center()
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(self.color(0x6ab3f6)))
                .child(text);
            self.ripple_row(id.into(), button, cx)
        };
        let body = div()
            .id("preference-choice-box")
            .relative()
            .w(px(st::CHOICE_BOX_WIDTH))
            .rounded(px(st::CHOICE_RADIUS))
            .overflow_hidden()
            .bg(rgb(self.color(0x17212d)))
            .opacity(opacity)
            .occlude()
            .child(
                div()
                    .px(px(st::CHOICE_BOX_SIDE))
                    .h(px(st::CHOICE_TITLE_HEIGHT))
                    .pt(px(st::CHOICE_TITLE_TOP))
                    .text_size(px(st::CHOICE_TITLE_FONT))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(self.color(0xf5f5fd)))
                    .child(choice.options.title.clone()),
            )
            .child(options.pt(px(st::CHOICE_BOX_TOP)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .px(px(10.))
                    .pb(px(10.))
                    .gap(px(6.))
                    .child(
                        button(
                            "preference-choice-cancel",
                            choice.options.cancel.clone(),
                            cx,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            if let Some(choice) = view.settings.choice.as_mut() {
                                choice.close();
                            }
                            cx.stop_propagation();
                            cx.notify();
                        })),
                    )
                    .child(
                        button(
                            "preference-choice-accept",
                            choice.options.accept.clone(),
                            cx,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.accept_preference_choice();
                            cx.stop_propagation();
                            cx.notify();
                        })),
                    ),
            );
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("preference-choice-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x00000066))
                    .opacity(opacity)
                    .on_click(cx.listener(|view, _, _, cx| {
                        if let Some(choice) = view.settings.choice.as_mut() {
                            choice.close();
                        }
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choosing_wraps_only_among_offered_values_and_cancel_keeps_the_selection() {
        let options = Options {
            title: "From".into(),
            accept: "OK".into(),
            cancel: "Cancel".into(),
            items: vec![(2, "All".into()), (1, "Contacts".into())],
        };
        let mut choice = Choice::new("messages".into(), 2, options);
        choice.step(-1);
        assert_eq!(choice.value, 1);
        choice.step(1);
        assert_eq!(choice.value, 2);
        choice.select(0);
        assert_eq!(choice.value, 2);
        choice.close();
        let closed = choice.closing;
        choice.close();
        assert_eq!(choice.closing, closed);
    }
}
