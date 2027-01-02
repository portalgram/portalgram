use super::{Dialog, Kind};
use crate::{Welcome, ui::metrics as st};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb, rgba};
use std::time::Instant;

impl Welcome {
    pub(crate) fn notification_dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(dialog) = self
            .settings
            .notification_dialog
            .as_ref()
            .filter(|d| d.visible())
        else {
            return div();
        };
        let opacity = dialog
            .closing
            .map(|t| 1. - (t.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or((dialog.opened.elapsed().as_secs_f32() / 0.2).min(1.));
        let phase = (dialog.selected_at.elapsed().as_secs_f32() / 0.18).min(1.);
        if opacity < 1. || phase < 1. {
            window.request_animation_frame();
        }
        let epoch = dialog.epoch;
        let mut list = div().flex().flex_col();
        if dialog.mode == "mute" {
            list = list.child(self.notification_drum(dialog, cx));
        }
        if dialog.mode == "custom_mute" {
            let mut fields = div().h(px(95.)).w_full().flex().items_center();
            for (index, id) in ["days", "hours", "minutes"].iter().enumerate() {
                let row = dialog.rows.iter().find(|r| r.id == *id);
                let title = row.map(|r| r.title.clone()).unwrap_or_default();
                let mut title = title;
                let start = title.find(|c: char| c.is_numeric()).unwrap_or(0);
                let length = title[start..]
                    .chars()
                    .take_while(|c| c.is_numeric())
                    .map(char::len_utf8)
                    .sum::<usize>();
                let number = if dialog.fields[index].is_empty() {
                    "0"
                } else {
                    &dialog.fields[index]
                };
                title.replace_range(start..start + length, number);
                if index == dialog.field {
                    title.insert_str(start + number.len(), "▏");
                }
                let end = start
                    + number.len()
                    + if index == dialog.field {
                        "▏".len()
                    } else {
                        0
                    };
                let styled = gpui::StyledText::new(title).with_highlights([(
                    start..end,
                    gpui::HighlightStyle {
                        color: Some(rgb(self.color(0xf5f5fd)).into()),
                        ..Default::default()
                    },
                )]);

                let input = div()
                    .id(("mute-duration-field", index))
                    .mx(px(5.))
                    .h(px(30.))
                    .min_w_0()
                    .flex_1()
                    .border_b_2()
                    .border_color(rgb(self.color(if index == dialog.field {
                        0x6ab3f3
                    } else {
                        0x708499
                    })))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14.))
                    .cursor_text()
                    .text_color(rgb(self.color(0x708499)))
                    .child(styled);
                fields = fields.child(input.on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(d) = v.settings.notification_dialog.as_mut() {
                        d.field = index;
                        d.field_replace = true;
                    }
                    cx.notify();
                })));
            }
            list = list.child(fields);
        }

        for (index, row) in dialog.rows.iter().enumerate() {
            let id = row.id.clone();
            if row.kind == Kind::Heading {
                list = list.child(self.settings_heading(row.title.clone()));
                continue;
            }
            if row.kind == Kind::Peer {
                let Ok(peer) = id.parse::<u64>() else {
                    continue;
                };
                let mut photo = div()
                    .size(px(40.))
                    .rounded_full()
                    .overflow_hidden()
                    .flex_shrink_0();
                if let Some(avatar) = &row.avatar {
                    photo = photo.child(avatar.render(40., 40., self.display_scale));
                }
                let button = div()
                    .id(("notification-candidate", peer))
                    .h(px(58.))
                    .w_full()
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .child(photo)
                    .child(div().min_w_0().truncate().child(row.title.clone()));
                list = list.child(
                    self.ripple_row(format!("notification-candidate-{peer}"), button, cx)
                        .on_click(cx.listener(move |v, event: &gpui::ClickEvent, _, cx| {
                            v.open_notification_menu(peer, event.position());
                            cx.notify();
                        })),
                );
                continue;
            }
            if row.kind == Kind::Radio {
                if dialog.mode == "mute" {
                    continue;
                }
                let from = if dialog.previous == id { 1. } else { 0. };
                let to = if dialog.selected == id { 1. } else { 0. };
                let p = from + (to - from) * phase;
                let radio = div()
                    .size(px(st::RADIO_DIAMETER))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(self.color(if dialog.selected == id {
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
                let button = div()
                    .id(("notification-dialog-radio", index))
                    .min_h(px(38.))
                    .w_full()
                    .px(px(st::CHOICE_BOX_SIDE))
                    .gap(px(16.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .child(radio)
                    .child(div().min_w_0().flex_1().child(row.title.clone()));
                let right = id.clone();
                list = list.child(
                    self.ripple_row(format!("notification-dialog-radio-{id}"), button, cx)
                        .on_click(cx.listener(move |v, _, _, cx| {
                            if let Some(d) = v
                                .settings
                                .notification_dialog
                                .as_mut()
                                .filter(|d| d.epoch == epoch)
                            {
                                d.select(&id);
                                if d.mode == "tone" {
                                    v.login.command(&d.command("preview", &id));
                                }
                            }
                            cx.notify();
                        }))
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |v, e: &gpui::MouseDownEvent, _, cx| {
                                if right.starts_with("doc:") {
                                    v.notification_tone_context(epoch, &right, e.position);
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }),
                        ),
                );
                continue;
            }
            if row.kind == Kind::Action {
                let command = dialog.command(&id, "");
                let button = div()
                    .id(("notification-dialog-action", index))
                    .h(px(48.))
                    .w_full()
                    .px(px(24.))
                    .text_size(px(13.))
                    .text_color(rgb(self.color(0x6ab3f3)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .child(row.title.clone());
                list = list.child(
                    self.ripple_row(format!("notification-dialog-{id}"), button, cx)
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.login.command(&command);
                            cx.notify();
                        })),
                );
                continue;
            }
            if row.kind == Kind::Slider {
                let bounds = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
                let measured = bounds.clone();
                let pressed = bounds.clone();
                let moved = bounds.clone();
                let slider = div()
                    .id("notification-dialog-volume")
                    .relative()
                    .h(px(28.))
                    .w_full()
                    .cursor_pointer()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(13.))
                            .h(px(2.))
                            .bg(rgb(self.color(0x708499))),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(13.))
                            .w(gpui::relative((row.value.max(1) - 1) as f32 / 99.))
                            .h(px(2.))
                            .bg(rgb(self.color(0x6ab3f3))),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(gpui::relative((row.value.max(1) - 1) as f32 / 99.))
                            .ml(px(-6.))
                            .top(px(8.))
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
                        cx.listener(move |v, e: &gpui::MouseDownEvent, _, cx| {
                            v.settings.preference_drag = Some("notification-dialog-volume".into());
                            v.notification_dialog_volume(e.position, pressed.get());
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |v, e: &gpui::MouseMoveEvent, _, cx| {
                        if v.settings.preference_drag.as_deref()
                            == Some("notification-dialog-volume")
                        {
                            v.notification_dialog_volume(e.position, moved.get());
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.settings.preference_drag = None;
                            cx.notify();
                        }),
                    )
                    .on_mouse_up_out(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.settings.preference_drag = None;
                            cx.notify();
                        }),
                    );
                list = list.child(
                    div()
                        .px(px(24.))
                        .pt(px(12.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .flex()
                                .justify_between()
                                .child(row.title.clone())
                                .child(format!("{}%", row.value)),
                        )
                        .child(slider),
                );
            }
        }
        let button = |id: &'static str, label: String, cx: &mut Context<Self>| {
            self.ripple_row(
                id.into(),
                div()
                    .id(id)
                    .h(px(st::CHOICE_BUTTON_HEIGHT))
                    .px(px(st::CHOICE_BUTTON_SIDE))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(self.color(0x6ab3f3)))
                    .child(label),
                cx,
            )
        };
        let mut footer = div()
            .flex()
            .justify_end()
            .px(px(10.))
            .py(px(10.))
            .gap(px(6.))
            .child(
                button("notification-dialog-cancel", dialog.label("cancel"), cx).on_click(
                    cx.listener(|v, _, _, cx| {
                        v.close_notification_dialog(false);
                        cx.notify();
                    }),
                ),
            );
        if dialog.mode != "candidates" {
            footer = footer.child(
                button("notification-dialog-save", dialog.label("accept"), cx).on_click(
                    cx.listener(|v, _, _, cx| {
                        v.close_notification_dialog(true);
                        cx.notify();
                    }),
                ),
            );
        }
        let body = div()
            .id("notification-dialog-box")
            .w(px(
                if matches!(dialog.mode.as_str(), "mute" | "custom_mute") {
                    st::CHOICE_BOX_WIDTH
                } else {
                    st::PACK_WIDTH
                },
            ))
            .max_h(px((self.viewport_height - 64.).max(200.)))
            .flex()
            .flex_col()
            .rounded(px(st::CHOICE_RADIUS))
            .overflow_hidden()
            .bg(rgb(self.color(0x17212b)))
            .opacity(opacity)
            .occlude()
            .child(
                div()
                    .flex_shrink_0()
                    .h(px(st::CHOICE_TITLE_HEIGHT))
                    .px(px(st::CHOICE_BOX_SIDE))
                    .pt(px(st::CHOICE_TITLE_TOP))
                    .text_size(px(st::CHOICE_TITLE_FONT))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .flex()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .child(dialog.label("title")),
                    )
                    .when(dialog.mode == "mute", |d| {
                        d.child(
                            div()
                                .id("notification-mute-custom-menu")
                                .size(px(24.))
                                .cursor_pointer()
                                .child(self.icons.kit["title_menu_dots"].render())
                                .on_click(cx.listener(move |v, e: &gpui::ClickEvent, _, cx| {
                                    v.notification_duration_context(epoch, e.position());
                                    cx.stop_propagation();
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(dialog.mode == "candidates", |d| {
                d.child(div().h(px(42.)).px(px(24.)).text_size(px(13.)).child(
                    if dialog.query.is_empty() {
                        dialog.label("search_placeholder")
                    } else {
                        format!("{}▏", dialog.query)
                    },
                ))
            })
            .child(
                div()
                    .id("notification-dialog-scroll")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&dialog.scroll)
                    .child(list),
            )
            .when(!dialog.label("about").is_empty(), |d| {
                d.child(
                    div()
                        .px(px(24.))
                        .py(px(12.))
                        .text_size(px(13.))
                        .text_color(rgb(self.color(0x708499)))
                        .child(dialog.label("about")),
                )
            })
            .child(footer.flex_shrink_0());
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("notification-dialog-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x00000066))
                    .opacity(opacity)
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.close_notification_dialog(false);
                        cx.notify();
                    })),
            )
            .child(body)
    }
    fn notification_drum(&self, dialog: &Dialog, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let position = dialog.drum_position();
        let item = st::NOTIFY_MUTE_ITEM;
        let height = st::NOTIFY_MUTE_HEIGHT;
        let mut content = div().relative().h(px(height)).w_full().overflow_hidden();
        for (index, row) in dialog
            .rows
            .iter()
            .filter(|r| r.kind == Kind::Radio)
            .enumerate()
        {
            let y = height / 2. + (index as f32 - position) * item;
            let distance = ((y - height / 2.) / (height / 2.)).abs().min(1.);
            let scale = 1. - 0.8 * distance.powi(3);
            content = content.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(y - item / 2.))
                    .h(px(item))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(14. * scale))
                    .opacity(1. - distance)
                    .child(row.title.clone()),
            );
        }
        for top in [(height - item) / 2., (height + item) / 2.] {
            content = content.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(top))
                    .h(px(1.))
                    .bg(rgb(self.color(0x6ab3f3))),
            );
        }
        let bounds = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
        let measured = bounds.clone();
        let pressed = bounds.clone();
        content
            .child(
                gpui::canvas(
                    move |area, _, _| measured.set(area),
                    move |_, _, window, _| {
                        if (position - position.round()).abs() > 0.001 {
                            window.on_next_frame(|w, _| w.refresh());
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .id("notification-mute-drum")
            .cursor_pointer()
            .on_scroll(cx.listener(|v, e: &gpui::ScrollEvent, _, cx| {
                if let Some(d) = v.settings.notification_dialog.as_mut() {
                    let count = d.rows.iter().filter(|r| r.kind == Kind::Radio).count();
                    if count > 0 {
                        let direction = if e.delta.pixel_delta(px(32.)).y > px(0.) {
                            -1
                        } else {
                            1
                        };
                        let index = (d.selected.parse::<i32>().unwrap_or(0) + direction)
                            .clamp(0, count as i32 - 1);
                        d.select(&index.to_string());
                    }
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |v, e: &gpui::MouseDownEvent, _, cx| {
                    if let Some(d) = v.settings.notification_dialog.as_mut() {
                        let count = d.rows.iter().filter(|r| r.kind == Kind::Radio).count();
                        if count > 0 {
                            let target = (d.drum_position()
                                + (f32::from(e.position.y - pressed.get().origin.y) - height / 2.)
                                    / item)
                                .round()
                                .clamp(0., count as f32 - 1.);
                            d.select(&(target as usize).to_string());
                            d.drum_drag = Some((f32::from(e.position.y), d.drum_position()));
                        }
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |v, e: &gpui::MouseMoveEvent, _, cx| {
                if let Some(d) = v.settings.notification_dialog.as_mut() {
                    if let Some((origin, from)) = d.drum_drag {
                        let count = d.rows.iter().filter(|r| r.kind == Kind::Radio).count();
                        d.drum_from = (from + (origin - f32::from(e.position.y)) / item)
                            .clamp(0., count.saturating_sub(1) as f32);
                        d.selected = (d.drum_from.round() as usize).to_string();
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    v.finish_notification_drum();
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    v.finish_notification_drum();
                    cx.notify();
                }),
            )
    }
    fn finish_notification_drum(&mut self) {
        if let Some(d) = self.settings.notification_dialog.as_mut() {
            if d.drum_drag.take().is_some() {
                d.selected_at = Instant::now();
            }
        }
    }
    fn notification_dialog_volume(
        &mut self,
        point: gpui::Point<gpui::Pixels>,
        bounds: gpui::Bounds<gpui::Pixels>,
    ) {
        if let Some(dialog) = self.settings.notification_dialog.as_mut() {
            let value = ((f32::from(point.x - bounds.origin.x)
                / f32::from(bounds.size.width).max(1.))
            .clamp(0., 1.)
                * 99.)
                .round() as u16
                + 1;
            if let Some(row) = dialog.rows.iter_mut().find(|r| r.id == "volume") {
                if row.value == value {
                    return;
                }
                row.set(value);
            }
            self.login
                .command(&dialog.command("volume", &value.to_string()));
        }
    }
}
