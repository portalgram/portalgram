use super::{Page, preferences::Kind};
use crate::Welcome;
use crate::ui::metrics as st;
use gpui::{Context, Div, div, prelude::*, px, rgb};

impl Welcome {
    pub(crate) fn notification_settings(&self, page: Page, cx: &mut Context<Self>) -> Div {
        let mut body = div().flex().flex_col().w_full().pb(px(16.));
        let rows = if page == Page::Reactions {
            &self.login.reaction_preferences
        } else {
            &self.login.preferences
        };
        for (index, row) in rows.iter().enumerate() {
            if row.kind == Kind::Heading {
                if index > 0 {
                    body = body.child(super::divider(self.color(0x101921)));
                }
                body = body.child(self.settings_heading(row.title.clone()));
                continue;
            }
            let id = row.id.clone();
            let toggle = matches!(row.kind, Kind::Toggle | Kind::Split | Kind::Choice);
            let split = matches!(row.kind, Kind::Split | Kind::Choice);
            let choice = row.kind == Kind::Choice;
            let options = row.options.clone();
            let value = row.value;
            let enabled = row.enabled;
            let thumb_hover = self.settings.preference_thumb_hover.as_deref() == Some(id.as_str());
            let mut item = div()
                .id(("preference", index))
                .relative()
                .w_full()
                .h(px(if split {
                    st::SETTINGS_SPLIT_HEIGHT
                } else if row.kind == Kind::Slider {
                    64.
                } else {
                    st::SETTINGS_ROW_HEIGHT
                }))
                .flex_shrink_0()
                .flex()
                .items_center()
                .pr(px(st::SETTINGS_TEXT_RIGHT))
                .pl(px(if row.icon.is_empty() {
                    st::SETTINGS_PLAIN_LEFT
                } else {
                    st::SETTINGS_ICON_LEFT
                }))
                .gap(px(st::SETTINGS_TEXT_LEFT - st::SETTINGS_ICON_LEFT - 24.))
                .when(enabled, |item| {
                    item.cursor_pointer().when(!thumb_hover, |item| {
                        item.hover(|style| style.bg(rgb(self.color(0x202b36))))
                    })
                })
                .opacity(if enabled { 1. } else { 0.5 });
            if let Some(icon) = self.icons.kit.get(row.icon.as_str()) {
                item = item.child(icon.render().flex_shrink_0());
            }
            item = item.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .child(div().child(row.title.clone()))
                    .when(!row.details.is_empty(), |label| {
                        label.child(
                            div()
                                .text_color(rgb(self.color(0x708499)))
                                .child(row.details.clone()),
                        )
                    }),
            );
            if toggle {
                let action = id.clone();
                let hovered = id.clone();
                let thumb = div()
                    .id(("preference-toggle", index))
                    .on_hover(cx.listener(move |view, over: &bool, _, cx| {
                        if *over {
                            view.settings.preference_thumb_hover = Some(hovered.clone());
                        } else if view.settings.preference_thumb_hover.as_deref()
                            == Some(hovered.as_str())
                        {
                            view.settings.preference_thumb_hover = None;
                        }
                        cx.notify();
                    }))
                    .h_full()
                    .flex()
                    .items_center()
                    .pl(px(if split { 18. } else { 0. }))
                    .when(split, |thumb| {
                        thumb.border_l_1().border_color(rgb(self.color(0x202b36)))
                    })
                    .child(crate::ui::toggle::view(
                        row.progress(),
                        self.color(0x17212b),
                        self.color(0x6c7883),
                        self.color(0x5288c1),
                    ));
                let thumb = self
                    .ripple_toggle(
                        format!("preference-thumb-{id}"),
                        thumb,
                        (
                            if split { 35. } else { 17. },
                            if split {
                                st::SETTINGS_SPLIT_HEIGHT / 2.
                            } else {
                                st::SETTINGS_ROW_HEIGHT / 2.
                            },
                        ),
                        st::SETTINGS_ROW_HEIGHT,
                        cx,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if enabled {
                            view.change_preference(
                                &action,
                                if choice {
                                    if value == 0 { 2 } else { 0 }
                                } else {
                                    1 - value
                                },
                            );
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }));
                item = item.child(thumb);
            } else if row.kind == Kind::Slider {
                let action = id.clone();
                let bounds = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
                let measured = bounds.clone();
                let moved = bounds.clone();
                let released = bounds.clone();
                let outside = bounds.clone();
                let moving = id.clone();
                let releasing = id.clone();
                let leaving = id.clone();
                item = item
                    .flex_col()
                    .items_start()
                    .justify_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(16.))
                            .w_full()
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .top(px(7.))
                                    .w_full()
                                    .h(px(2.))
                                    .bg(rgb(self.color(0x708499))),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(7.))
                                    .w(gpui::relative(value as f32 / 100.))
                                    .h(px(2.))
                                    .bg(rgb(self.color(0x5288c1))),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(gpui::relative(value as f32 / 100.))
                                    .size(px(12.))
                                    .rounded_full()
                                    .bg(rgb(self.color(0x5288c1))),
                            )
                            .child(
                                gpui::canvas(move |area, _, _| measured.set(area), |_, _, _, _| ())
                                    .absolute()
                                    .inset_0(),
                            )
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                                    view.settings.preference_drag = Some(action.clone());
                                    let area = bounds.get();
                                    let fraction = (f32::from(event.position.x - area.origin.x)
                                        / f32::from(area.size.width).max(1.))
                                    .clamp(0., 1.);
                                    view.change_preference(
                                        &action,
                                        (fraction * 100.).round() as u16,
                                    );
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            )
                            .on_mouse_move(cx.listener(
                                move |view, event: &gpui::MouseMoveEvent, _, cx| {
                                    if view.settings.preference_drag.as_deref() == Some(&moving) {
                                        view.slider_preference(
                                            &moving,
                                            event.position,
                                            moved.get(),
                                        );
                                        cx.notify();
                                    }
                                },
                            ))
                            .on_mouse_up(
                                gpui::MouseButton::Left,
                                cx.listener(move |view, event: &gpui::MouseUpEvent, _, cx| {
                                    if view.settings.preference_drag.as_deref() == Some(&releasing)
                                    {
                                        view.slider_preference(
                                            &releasing,
                                            event.position,
                                            released.get(),
                                        );
                                        view.settings.preference_drag = None;
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                }),
                            )
                            .on_mouse_up_out(
                                gpui::MouseButton::Left,
                                cx.listener(move |view, event: &gpui::MouseUpEvent, _, cx| {
                                    if view.settings.preference_drag.as_deref() == Some(&leaving) {
                                        view.slider_preference(
                                            &leaving,
                                            event.position,
                                            outside.get(),
                                        );
                                        view.settings.preference_drag = None;
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                }),
                            ),
                    );
            }
            let kind = row.kind;
            body = body.child(
                self.ripple_row(format!("preference-{id}"), item, cx)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if enabled {
                            if kind == Kind::Toggle {
                                view.change_preference(&id, 1 - value);
                            } else if kind == Kind::Choice {
                                if value == 0 {
                                    view.change_preference(&id, 2);
                                } else if let Some(options) = options.clone() {
                                    view.settings.choice = Some(super::choice::Choice::new(
                                        id.clone(),
                                        value,
                                        options,
                                    ));
                                }
                            } else if kind == Kind::Split {
                                if id == "reactions" {
                                    view.settings.navigate(Page::Reactions, false);
                                } else {
                                    view.login.command(&format!("preferences:open:{id}"));
                                }
                            }
                        }
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        body
    }

    pub(super) fn change_preference(&mut self, id: &str, value: u16) {
        let rows = match self.settings.page {
            Page::Notifications => &mut self.login.preferences,
            Page::Reactions => &mut self.login.reaction_preferences,
            _ => return,
        };
        if let Some(row) = rows.iter_mut().find(|row| row.id == id && row.enabled) {
            if row.value == value {
                return;
            }
            row.set(value);
            self.login.command(&format!("preferences:set:{id}|{value}"));
        }
    }
    fn slider_preference(
        &mut self,
        id: &str,
        position: gpui::Point<gpui::Pixels>,
        area: gpui::Bounds<gpui::Pixels>,
    ) {
        let fraction = (f32::from(position.x - area.origin.x) / f32::from(area.size.width).max(1.))
            .clamp(0., 1.);
        self.change_preference(id, (fraction * 100.).round() as u16);
    }
}
