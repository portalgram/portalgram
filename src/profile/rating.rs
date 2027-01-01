use super::*;

pub(super) struct Rating {
    pub level: i32,
    stars: i64,
    minimum: i64,
    next: i64,
}
impl Rating {
    pub fn decode(text: &str) -> Option<Self> {
        let mut fields = text.split('|');
        Some(Self {
            level: fields.next()?.parse().ok()?,
            stars: fields.next()?.parse().ok()?,
            minimum: fields.next()?.parse().ok()?,
            next: fields.next()?.parse().ok()?,
        })
    }
    pub fn shape(&self) -> String {
        if self.level < 0 {
            return "rating_warning".into();
        }
        let level = if self.level < 10 {
            self.level.max(1)
        } else {
            (self.level / 10 * 10).min(90)
        };
        format!("level{level}")
    }
    fn adjusted(&self) -> (i64, i64, i64) {
        if self.next == 0 {
            (
                self.stars.max(self.minimum).max(1),
                0,
                self.stars.max(self.minimum).max(1),
            )
        } else {
            (
                self.stars.max(self.minimum),
                self.minimum,
                self.next.max(self.stars + 1),
            )
        }
    }
    fn ratio(&self, width: f32, left: f32, right: f32) -> f32 {
        if self.level < 0 {
            return 0.5;
        }
        let (stars, min, max) = self.adjusted();
        let count = max - min;
        let index = stars - min;
        if index <= 0 {
            return 0.;
        }
        if index == count {
            return 1.;
        }
        if count <= 2 {
            return 0.5;
        }
        let average = width / count as f32;
        let first = average.max(left);
        let last = average.max(right);
        ((first + (index - 1) as f32 * (width - first - last) / (count - 2) as f32) / width)
            .clamp(0., 1.)
    }
}
impl Welcome {
    pub(super) fn close_profile_rating(&mut self) {
        self.profile.rating_closing.get_or_insert_with(Instant::now);
    }
    pub(super) fn profile_rating(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(start) = self.profile.rating else {
            return div();
        };
        let Some(profile) = self
            .login
            .user_profile
            .as_ref()
            .filter(|profile| Some(profile.peer) == self.profile.peer)
        else {
            return div();
        };
        let Some(rating) = Rating::decode(&profile.text("rating")) else {
            return div();
        };
        let progress = (start.elapsed().as_secs_f32() / 0.4).min(1.);
        let opacity = self
            .profile
            .rating_closing
            .map(|time| 1. - (time.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or((progress * 2.).min(1.));
        if progress < 1. || self.profile.rating_closing.is_some() {
            window.request_animation_frame();
        }
        let width = (st::RATING_BOX_WIDTH - 48.).min(self.viewport_width - 80.);
        let measure = |text: &str| {
            crate::ui::text::Layout::new(text, width, 13., 0xffffff, 18., window).width + 16.
        };
        let ratio = rating.ratio(
            width,
            measure(&profile.text("rating_left")),
            measure(&profile.text("rating_right")),
        ) * (1. - (1. - progress).powi(3));
        let counter = profile
            .values
            .get("rating_counter")
            .cloned()
            .unwrap_or_else(|| rating.stars.to_string());
        let additional = profile
            .values
            .get("rating_additional")
            .cloned()
            .unwrap_or_else(|| {
                if rating.next > 0 {
                    format!("/{}", rating.next)
                } else {
                    String::new()
                }
            });
        let counter_width = |text: &str, size: f32| {
            let mut font = gpui::font("Open Sans");
            font.weight = FontWeight::SEMIBOLD;
            let run = gpui::TextRun {
                len: text.len(),
                font,
                color: rgb(0xffffff).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            f32::from(
                window
                    .text_system()
                    .shape_line(text.to_owned().into(), px(size), &[run], None)
                    .width,
            )
        };
        let bubble_width = (7.
            + 24.
            + 2.
            + counter_width(&counter, 16.)
            + 11.
            + if additional.is_empty() {
                0.
            } else {
                2. + counter_width(&additional, 14.)
            })
        .min(width);
        let bubble = div().h(px(42.)).w_full().relative().child(
            div()
                .absolute()
                .left(px(
                    (width * ratio - bubble_width / 2.).clamp(0., (width - bubble_width).max(0.))
                ))
                .w(px(bubble_width))
                .h(px(32.))
                .rounded_full()
                .bg(rgb(self.color(0x5288c1)))
                .flex()
                .items_center()
                .pl(px(7.))
                .pr(px(11.))
                .gap(px(2.))
                .text_color(rgb(0xffffff))
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(self.icons.kit["rating_crown"].render())
                .child(counter)
                .child(div().text_size(px(14.)).opacity(0.7).child(additional)),
        );
        let bar = div()
            .h(px(28.))
            .w_full()
            .rounded(px(4.))
            .overflow_hidden()
            .bg(rgb(self.color(0x202b36)))
            .relative()
            .child(
                div()
                    .absolute()
                    .h_full()
                    .w(gpui::relative(ratio))
                    .bg(rgb(self.color(0x5288c1))),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .justify_between()
                    .items_center()
                    .px(px(10.))
                    .text_size(px(12.))
                    .text_color(rgb(self.color(0xf5f5f5)))
                    .child(profile.text("rating_left"))
                    .child(profile.text("rating_right")),
            );
        let mut features = div().flex().flex_col();
        for field in profile
            .fields
            .iter()
            .filter(|field| field.id.starts_with("rating_"))
        {
            features = features.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(22.))
                    .py(px(8.))
                    .child(self.icons.kit[&*field.icon].render())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(field.title.clone()),
                            )
                            .child(
                                div()
                                    .text_color(rgb(self.color(0x708499)))
                                    .child(field.value.clone()),
                            ),
                    ),
            );
        }
        let ok = div()
            .id("rating-ok")
            .relative()
            .h(px(40.))
            .w_full()
            .rounded(px(4.))
            .bg(rgb(self.color(0x5288c1)))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(0xffffff))
            .font_weight(FontWeight::SEMIBOLD)
            .child(profile.text("rating_accept"));
        let panel = div()
            .w(px(width + 48.))
            .max_h(px(self.viewport_height - 48.))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(8.))
            .bg(rgb(self.color(0x17212b)))
            .text_color(rgb(self.color(0xf5f5f5)))
            .opacity(opacity)
            .occlude()
            .child(bubble)
            .child(bar)
            .child(
                div()
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(16.))
                    .child(profile.text("rating_title")),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_center()
                    .child(profile.text("rating_about").replace("**", "")),
            )
            .child(features)
            .child(
                self.ripple_row("rating-ok".into(), ok, cx)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.close_profile_rating();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("rating-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x00000066))
                    .opacity(opacity)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.close_profile_rating();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(panel)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rating_progress_handles_reached_negative_and_large_levels() {
        let rating = Rating::decode("1|745|0|5000").unwrap();
        assert_eq!(rating.shape(), "level1");
        assert!((0.1..0.9).contains(&rating.ratio(300., 80., 80.)));
        assert_eq!(
            Rating::decode("5|500|500|0").unwrap().ratio(300., 80., 80.),
            1.
        );
        assert_eq!(
            Rating::decode("-1|-20|0|0").unwrap().ratio(300., 80., 80.),
            0.5
        );
        assert_eq!(Rating::decode("150|100|0|1000").unwrap().shape(), "level90");
        assert!(Rating::decode("1|invalid").is_none());
    }
}
