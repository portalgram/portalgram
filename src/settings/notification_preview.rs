use super::preferences::Preference;
use crate::{Welcome, ui::metrics as st};
use gpui::{Context, Div, div, prelude::*, px, rgb, rgba};
thread_local! {
    static SERVICE_CHECK:Vec<crate::ui::raster::Monochrome>={
        let atlas=image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"),"/notify_service_check.png"))).unwrap().into_rgba8();
        let edge=atlas.height();
        (0..atlas.width()/edge).map(|i|crate::ui::raster::Monochrome::from_pixels(image::imageops::crop_imm(&atlas,i*edge,0,edge,edge).to_image())).collect()
    };
    static DINO:crate::ui::raster::Raster=crate::ui::raster::Raster::decode(include_bytes!(concat!(env!("OUT_DIR"),"/notify_dino.png"))).unwrap();
}
impl Welcome {
    fn notification_argb(&self, name: &str, fallback: u32) -> u32 {
        let id = format!("color:{name}");
        self.login
            .preferences
            .iter()
            .find(|row| row.id == id)
            .and_then(|row| u32::from_str_radix(&row.title, 16).ok())
            .unwrap_or(fallback.rotate_right(8))
    }
    fn notification_color(&self, name: &str, fallback: u32) -> gpui::Rgba {
        rgba(self.notification_argb(name, fallback).rotate_left(8))
    }
    pub(super) fn notification_sample(&self, cx: &mut Context<Self>) -> Div {
        let rows = &self.login.preferences;
        let Some(sample) = rows.iter().find(|r| r.id == "sample") else {
            return div();
        };
        let Some(hidden) = rows.iter().find(|r| r.id == "sample_hidden") else {
            return div();
        };
        let name = rows.iter().find(|r| r.id == "name");
        let text = rows.iter().find(|r| r.id == "preview");
        let show_name = name.is_some_and(|r| r.value == 1);
        let show_text = text.is_some_and(|r| r.value == 1);
        let picture = if show_name {
            DINO.with(|d| d.render(36., 36., self.display_scale))
        } else {
            self.settings.round_artwork[self.settings.icon].render(36., 36., self.display_scale)
        };
        let bubble = div()
            .relative()
            .mx(px(40.))
            .mt(px(20.))
            .mb(px(58.))
            .min_h(px(58.))
            .text_color(self.notification_color("historyTextInFg", 0xffffffff))
            .rounded(px(st::CHOICE_RADIUS))
            .bg(self.notification_color("msgInBg", 0x182533ff))
            .flex()
            .gap(px(14.))
            .pl(px(14.))
            .pr(px(14.))
            .pt(px(9.))
            .pb(px(10.))
            .child(
                div()
                    .mt(px(2.))
                    .size(px(36.))
                    .flex_shrink_0()
                    .rounded_full()
                    .overflow_hidden()
                    .child(picture),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(17.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .truncate()
                            .child(if show_name {
                                sample.title.clone()
                            } else {
                                hidden.details.clone()
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .max_h(px(36.))
                            .overflow_hidden()
                            .child(if show_text {
                                sample.details.clone()
                            } else {
                                hidden.title.clone()
                            }),
                    ),
            );
        let mut checks = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(14.))
            .flex()
            .justify_center()
            .gap(px(12.));
        for row in [name, text].into_iter().flatten() {
            let id = row.id.clone();
            let value = row.value;
            let p = row.progress();
            let mark = div()
                .size(px(st::NOTIFY_CHECK_DIAMETER))
                .child(SERVICE_CHECK.with(|frames| {
                    frames[(p * (frames.len() - 1) as f32).round() as usize].render(
                        18.,
                        18.,
                        self.display_scale,
                        self.notification_argb("msgServiceFg", 0xffffffff) & 0xffffff,
                    )
                }))
                .child(
                    gpui::canvas(
                        move |_, _, _| (),
                        move |_, _, window, _| {
                            if row_animating(p) {
                                window.on_next_frame(|w, _| w.refresh());
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .relative();
            let button = div()
                .id(format!("notify-sample-{id}"))
                .h(px(30.))
                .px(px(10.))
                .gap(px(8.))
                .rounded(px(15.))
                .bg(self.notification_color("msgServiceBg", 0x1e2c3aff))
                .flex()
                .items_center()
                .text_color(self.notification_color("msgServiceFg", 0xffffffff))
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .child(mark)
                .child(row.title.clone());
            checks = checks.child(
                self.ripple_rounded(
                    format!("notify-sample-{id}"),
                    button,
                    15.,
                    0xffffff,
                    0.2,
                    cx,
                )
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.change_preference(&id, 1 - value);
                    cx.stop_propagation();
                    cx.notify();
                })),
            );
        }
        div()
            .relative()
            .w_full()
            .min_h(px(136.))
            .overflow_hidden()
            .bg(rgb(self.color(0x223447)))
            .when_some(self.login.background.clone(), |d, b| {
                d.child(
                    gpui::img(b)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover),
                )
            })
            .child(bubble)
            .child(checks)
    }
    pub(super) fn notification_position(&self, row: &Preference, cx: &mut Context<Self>) -> Div {
        let monitor = &self.icons.kit["notify_monitor"];
        let (width, height) = monitor.dimensions();
        let chosen = row.value;
        let count_row = self
            .login
            .preferences
            .iter()
            .find(|r| r.id == "notify_count");
        let count = count_row.map(|r| r.value).unwrap_or(3);
        let previous_count = count_row.map(|r| r.previous_value).unwrap_or(count);
        let phase = count_row
            .map(|r| (r.changed.elapsed().as_secs_f32() / 0.15).min(1.))
            .unwrap_or(1.);
        let visible_count = if phase < 1. {
            count.max(previous_count)
        } else {
            count
        };
        let mut screen = div()
            .relative()
            .w(px(st::NOTIFY_SCREEN_WIDTH))
            .h(px(st::NOTIFY_SCREEN_HEIGHT))
            .bg(self.notification_color("notificationsBoxScreenBg", 0x101921ff));
        for corner in 0..4u16 {
            let left = corner == 0 || corner == 3;
            let top = corner < 2;
            let mut previews = div()
                .absolute()
                .when(left, |d| d.left(px(st::NOTIFY_SAMPLE_SKIP)))
                .when(!left, |d| d.right(px(st::NOTIFY_SAMPLE_SKIP)))
                .when(top, |d| d.top(px(st::NOTIFY_SAMPLE_TOP)))
                .when(!top, |d| d.bottom(px(st::NOTIFY_SAMPLE_BOTTOM)))
                .flex()
                .flex_col()
                .when(!top, |d| d.flex_col_reverse())
                .gap(px(st::NOTIFY_SAMPLE_GAP))
                .opacity(if chosen == corner { 1. } else { 0.5 });
            for index in 0..if chosen == corner { visible_count } else { 1 } {
                let from = if index < previous_count { 1. } else { 0. };
                let to = if index < count { 1. } else { 0. };
                let opacity = if chosen == corner {
                    from + (to - from) * phase
                } else {
                    1.
                };
                previews =
                    previews.child(
                        div()
                            .relative()
                            .w(px(st::NOTIFY_SAMPLE_WIDTH))
                            .h(px(st::NOTIFY_SAMPLE_HEIGHT))
                            .opacity(opacity)
                            .bg(self.notification_color("notificationBg", 0x17212bff))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(2.))
                                    .top(px(2.))
                                    .size(px(12.))
                                    .rounded_full()
                                    .bg(self.notification_color(
                                        "notificationSampleUserpicFg",
                                        0x708499ff,
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(16.))
                                    .top(px(3.))
                                    .w(px(16.))
                                    .h(px(2.))
                                    .rounded(px(1.))
                                    .bg(self.notification_color(
                                        "notificationSampleNameFg",
                                        0x6ab3f3ff,
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(16.))
                                    .top(px(7.))
                                    .w(px(42.))
                                    .h(px(2.))
                                    .rounded(px(1.))
                                    .bg(self.notification_color(
                                        "notificationSampleTextFg",
                                        0x708499ff,
                                    )),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(16.))
                                    .top(px(11.))
                                    .w(px(42.))
                                    .h(px(2.))
                                    .rounded(px(1.))
                                    .bg(self.notification_color(
                                        "notificationSampleTextFg",
                                        0x708499ff,
                                    )),
                            )
                            .child(div().absolute().right(px(2.)).top(px(2.)).size(px(2.)).bg(
                                self.notification_color("notificationSampleCloseFg", 0x708499ff),
                            )),
                    );
            }
            screen = screen.child(previews).child(
                div()
                    .id(("notify-corner", corner as usize))
                    .absolute()
                    .w(px(st::NOTIFY_SCREEN_WIDTH / 3.))
                    .h(px(st::NOTIFY_SCREEN_HEIGHT / 3.))
                    .when(left, |d| d.left_0())
                    .when(!left, |d| d.right_0())
                    .when(top, |d| d.top_0())
                    .when(!top, |d| d.bottom_0())
                    .cursor_pointer()
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.change_preference("corner", corner);
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        div()
            .w_full()
            .h(px(height))
            .relative()
            .child(
                gpui::canvas(
                    move |_, _, _| (),
                    move |_, _, window, _| {
                        if phase < 1. {
                            window.on_next_frame(|w, _| w.refresh());
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .left(gpui::relative(0.5))
                    .ml(px(-st::NOTIFY_SCREEN_WIDTH / 2.))
                    .top(px(st::NOTIFY_SCREEN_TOP))
                    .child(screen),
            )
            .child(
                monitor
                    .render_tinted(
                        self.notification_argb("notificationsBoxMonitorFg", 0x708499ff) & 0xffffff,
                    )
                    .absolute()
                    .left(gpui::relative(0.5))
                    .ml(px(-width / 2.))
                    .top_0(),
            )
    }
    pub(super) fn notification_account(&self, row: &Preference, cx: &mut Context<Self>) -> Div {
        let id = row.id.clone();
        let value = row.value;
        let p = row.progress();
        let mut photo = div()
            .size(px(32.))
            .rounded_full()
            .overflow_hidden()
            .flex_shrink_0();
        if let Some(avatar) = &row.avatar {
            photo = photo.child(avatar.render(32., 32., self.display_scale));
        }
        let check = div()
            .relative()
            .size(px(22.))
            .flex_shrink_0()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(self.color(0x708499))),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .bg(rgb(self.color(0x5288c1)))
                    .opacity(p)
                    .child(
                        self.icons.kit["notify_check"]
                            .render()
                            .absolute()
                            .left(px(4.))
                            .top(px(7.)),
                    ),
            );
        let row = div()
            .id(format!("notification-account-{id}"))
            .h(px(st::NOTIFY_ACCOUNT_HEIGHT))
            .w_full()
            .pl(px(60.))
            .pr(px(38.))
            .gap(px(14.))
            .flex()
            .items_center()
            .text_size(px(13.))
            .cursor_pointer()
            .child(photo)
            .child(div().flex_1().min_w_0().truncate().child(row.title.clone()))
            .child(check);
        div().child(
            self.ripple_row(format!("notification-account-{id}"), row, cx)
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.change_preference(&id, 1 - value);
                    cx.notify();
                })),
        )
    }
    pub(super) fn notification_radio(&self, row: &Preference, cx: &mut Context<Self>) -> Div {
        let id = row.id.clone();
        let p = row.progress();
        let radio = div()
            .relative()
            .size(px(st::RADIO_DIAMETER))
            .rounded_full()
            .border_2()
            .border_color(rgb(self.color(if row.value == 1 {
                0x6ab3f3
            } else {
                0x708499
            })))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(10. * p))
                    .rounded_full()
                    .bg(rgb(self.color(0x6ab3f3))),
            );
        let body = div()
            .id(format!("notification-radio-{id}"))
            .w_full()
            .h(px(38.))
            .pl(px(22.))
            .gap(px(16.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(13.))
            .child(radio)
            .child(row.title.clone());
        div().child(
            self.ripple_row(format!("notification-radio-{id}"), body, cx)
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.change_preference(&id, 1);
                    cx.notify();
                })),
        )
    }
    pub(super) fn notification_count(&self, row: &Preference, cx: &mut Context<Self>) -> Div {
        let bounds = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
        let measured = bounds.clone();
        let pressed = bounds.clone();
        let moved = bounds.clone();
        let released = bounds.clone();
        let mut labels = div()
            .absolute()
            .left_0()
            .right_0()
            .top_0()
            .flex()
            .justify_between()
            .text_size(px(13.));
        for value in 1..=5u16 {
            labels = labels.child(div().child(value.to_string()).text_color(rgb(self.color(
                if value == row.value {
                    0x6ab3f3
                } else {
                    0x708499
                },
            ))));
        }
        div().w_full().h(px(54.)).px(px(24.)).child(
            div()
                .id("notification-count-slider")
                .relative()
                .w_full()
                .h(px(40.))
                .cursor_pointer()
                .child(labels)
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(29.))
                        .h(px(2.))
                        .bg(rgb(self.color(0x708499))),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(29.))
                        .w(gpui::relative((row.value - 1) as f32 / 4.))
                        .h(px(2.))
                        .bg(rgb(self.color(0x6ab3f3))),
                )
                .child(
                    div()
                        .absolute()
                        .left(gpui::relative((row.value - 1) as f32 / 4.))
                        .ml(px(-6.))
                        .top(px(24.))
                        .size(px(12.))
                        .rounded_full()
                        .bg(rgb(self.color(0x6ab3f3))),
                )
                .child(
                    gpui::canvas(move |area, _, _| measured.set(area), |_, _, _, _| ())
                        .absolute()
                        .inset_0(),
                )
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |v, event: &gpui::MouseDownEvent, _, cx| {
                        v.settings.preference_drag = Some("notify_count".into());
                        v.notification_count_at(event.position, pressed.get());
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(move |v, event: &gpui::MouseMoveEvent, _, cx| {
                    if v.settings.preference_drag.as_deref() == Some("notify_count") {
                        v.notification_count_at(event.position, moved.get());
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(move |v, event: &gpui::MouseUpEvent, _, cx| {
                        if v.settings.preference_drag.as_deref() == Some("notify_count") {
                            v.notification_count_at(event.position, released.get());
                            v.settings.preference_drag = None;
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }),
                ),
        )
    }
    fn notification_count_at(
        &mut self,
        point: gpui::Point<gpui::Pixels>,
        bounds: gpui::Bounds<gpui::Pixels>,
    ) {
        let value = count_at_fraction(
            f32::from(point.x - bounds.origin.x) / f32::from(bounds.size.width).max(1.),
        );
        self.change_preference("notify_count", value);
    }
}
fn row_animating(p: f32) -> bool {
    p > 0. && p < 1.
}
fn count_at_fraction(fraction: f32) -> u16 {
    ((fraction.clamp(0., 1.) * 4.).round() as u16) + 1
}
#[cfg(test)]
mod tests {
    #[test]
    fn service_check_preserves_transparent_center_and_check_cutout() {
        let atlas = image::load_from_memory(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/notify_service_check.png"
        )))
        .unwrap()
        .into_rgba8();
        let edge = atlas.height();
        assert_eq!(atlas.width(), 14 * edge);
        assert_eq!(atlas.get_pixel(edge / 2, edge / 2)[3], 0);
        assert!(atlas.get_pixel(6 * edge + edge / 2, 5 * 3)[3] > 240);
        assert_eq!(atlas.get_pixel(13 * edge + 7 * 3, 13 * 3)[3], 0);
    }
    #[test]
    fn notification_count_snaps_to_source_five_sections() {
        assert_eq!(super::count_at_fraction(-1.), 1);
        assert_eq!(super::count_at_fraction(0.5), 3);
        assert_eq!(super::count_at_fraction(2.), 5);
    }
}
