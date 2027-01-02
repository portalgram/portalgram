use super::{Page, preferences::Kind};
use crate::Welcome;
use crate::ui::metrics as st;
use gpui::{Context, Div, div, prelude::*, px, rgb};

impl Welcome {
    pub(crate) fn notification_settings(&self, page: Page, cx: &mut Context<Self>) -> Div {
        let rows = match page {
            Page::Reactions => &self.login.reaction_preferences,
            Page::NotificationType(index) => &self.login.notification_preferences[index as usize],
            _ => &self.login.preferences,
        };
        self.notification_rows(rows, cx).pb(px(16.))
    }
    fn notification_rows(
        &self,
        rows: &[super::preferences::Preference],
        cx: &mut Context<Self>,
    ) -> Div {
        let mut body = div().flex().flex_col().w_full();
        let mut skip = 0;
        for (index, row) in rows.iter().enumerate() {
            if index < skip {
                continue;
            }
            if row.kind == Kind::End {
                continue;
            }
            if row.kind == Kind::Group {
                let mut depth = 1;
                let mut end = rows.len();
                for (n, other) in rows.iter().enumerate().skip(index + 1) {
                    if other.kind == Kind::Group {
                        depth += 1;
                    } else if other.kind == Kind::End {
                        depth -= 1;
                        if depth == 0 {
                            end = n;
                            break;
                        }
                    }
                }
                skip = end + 1;
                let inner = &rows[index + 1..end];
                let p = row.progress();
                let group = div()
                    .relative()
                    .flex_shrink_0()
                    .h(px(preference_group_height(inner) * p))
                    .overflow_hidden()
                    .when(p > 0., |d| d.child(self.notification_rows(inner, cx)))
                    .child(
                        gpui::canvas(
                            move |_, _, _| (),
                            move |_, _, window, _| {
                                if p > 0. && p < 1. {
                                    window.on_next_frame(|w, _| w.refresh());
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    );
                body = body.child(group);
                continue;
            }

            if matches!(row.kind, Kind::Meta | Kind::Check) {
                continue;
            }
            if row.kind == Kind::Peer {
                body = body.child(self.notification_exception(row, cx));
                continue;
            }
            if row.kind == Kind::Sample {
                body = body.child(self.notification_sample(cx));
                continue;
            }
            if row.kind == Kind::Position {
                body = body.child(self.notification_position(row, cx));
                continue;
            }
            if row.kind == Kind::Account {
                if index > 0 && rows[index - 1].kind == Kind::Account {
                    continue;
                }
                let p = self.settings.notification_accounts_progress();
                let accounts = rows
                    .iter()
                    .filter(|r| r.kind == Kind::Account)
                    .collect::<Vec<_>>();
                let mut group = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .h(px(st::NOTIFY_ACCOUNT_HEIGHT * accounts.len() as f32 * p))
                    .flex_shrink_0()
                    .overflow_hidden();
                if p > 0. {
                    for account in accounts {
                        group = group.child(self.notification_account(account, cx).flex_shrink_0());
                    }
                }
                body = body.child(
                    group.child(
                        gpui::canvas(
                            move |_, _, _| (),
                            move |_, _, window, _| {
                                if p > 0. && p < 1. {
                                    window.on_next_frame(|w, _| w.refresh());
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    ),
                );
                continue;
            }
            if row.kind == Kind::Radio {
                body = body.child(self.notification_radio(row, cx));
                continue;
            }
            if row.kind == Kind::Count {
                body = body.child(self.notification_count(row, cx));
                continue;
            }
            if row.kind == Kind::Heading {
                if rows[..index]
                    .iter()
                    .any(|r| !matches!(r.kind, Kind::Meta | Kind::End))
                {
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
                .id(format!("preference-row-{id}"))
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
            if matches!(row.id.as_str(), "clear" | "add") {
                item = item.text_color(rgb(self.color(if row.id == "clear" {
                    0xe85a5a
                } else {
                    0x6ab3f3
                })));
            }
            if let Some(icon) = self.icons.kit.get(row.icon.as_str()) {
                item = item.child(
                    if row.id == "clear" {
                        icon.render_tinted(self.color(0xe85a5a))
                    } else {
                        icon.render()
                    }
                    .flex_shrink_0(),
                );
            }
            if row.kind == Kind::Action && !row.details.is_empty() {
                item = item.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .child(div().min_w_0().flex_1().truncate().child(row.title.clone()))
                        .child(
                            div()
                                .text_color(rgb(self.color(0x6ab3f3)))
                                .child(row.details.clone()),
                        ),
                );
            } else if row.kind == Kind::Slider {
                item = item.child(
                    div()
                        .w_full()
                        .flex()
                        .justify_between()
                        .text_size(px(13.))
                        .child(row.title.clone())
                        .child(format!("{}%", row.value)),
                );
            } else {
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
            }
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
                let thumb_right_id = id.clone();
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
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |v, event: &gpui::MouseDownEvent, _, cx| {
                            if thumb_right_id == "enabled" {
                                v.open_notification_menu(0, event.position);
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }),
                    )
                    .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
                        if enabled {
                            if action == "enabled"
                                && value == 1
                                && matches!(view.settings.page, Page::NotificationType(_))
                            {
                                view.open_notification_menu(0, event.position());
                                cx.stop_propagation();
                                cx.notify();
                                return;
                            }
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
                                    .w(gpui::relative((value.max(1) - 1) as f32 / 99.))
                                    .h(px(2.))
                                    .bg(rgb(self.color(0x5288c1))),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(gpui::relative((value.max(1) - 1) as f32 / 99.))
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
            let right_id = id.clone();
            body = body.child(
                self.ripple_row(format!("preference-{id}"), item, cx)
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |v, event: &gpui::MouseDownEvent, _, cx| {
                            if right_id == "enabled" {
                                v.open_notification_menu(0, event.position);
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }),
                    )
                    .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
                        if enabled {
                            if kind == Kind::Toggle {
                                if id == "enabled"
                                    && value == 1
                                    && matches!(view.settings.page, Page::NotificationType(_))
                                {
                                    view.open_notification_menu(0, event.position());
                                } else {
                                    view.change_preference(&id, 1 - value);
                                }
                            } else if kind == Kind::Action {
                                view.notification_action(&id, cx);
                            } else if kind == Kind::Select {
                                if let Some(options) = options.clone() {
                                    view.settings.choice = Some(super::choice::Choice::new(
                                        id.clone(),
                                        value,
                                        options,
                                    ));
                                }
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
                                if id == "accounts" {
                                    view.settings.toggle_notification_accounts();
                                } else if id == "reactions" {
                                    view.settings.navigate(Page::Reactions, false);
                                } else {
                                    if let Some(index) = super::notification_type::scope_index(&id)
                                    {
                                        view.settings
                                            .navigate(Page::NotificationType(index), false);
                                    }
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
        if matches!(self.settings.page, Page::NotificationType(_)) {
            self.change_notification_type(id, value);
            return;
        }
        let rows = match self.settings.page {
            Page::Notifications => &mut self.login.preferences,
            Page::Reactions => &mut self.login.reaction_preferences,
            _ => return,
        };
        if id.starts_with("monitor:") {
            for row in rows.iter_mut().filter(|r| r.id.starts_with("monitor:")) {
                row.set(if row.id == id { 1 } else { 0 });
            }
            self.login.command(&format!("preferences:set:{id}|1"));
            return;
        }
        if id == "name" && value == 0 {
            if let Some(row) = rows.iter_mut().find(|r| r.id == "preview") {
                row.set(0);
            }
        }
        if id == "preview" && value == 1 {
            if let Some(row) = rows.iter_mut().find(|r| r.id == "name") {
                row.set(1);
            }
        }
        let wait_for_confirmation = super::preferences::requires_confirmation(rows, id);
        if let Some(row) = rows.iter_mut().find(|row| row.id == id && row.enabled) {
            if row.value == value {
                return;
            }
            if !wait_for_confirmation {
                row.set(value);
            }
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
        self.change_preference(id, ((fraction * 99.).round() as u16) + 1);
    }
}

fn preference_group_height(rows: &[super::preferences::Preference]) -> f32 {
    let mut height = 0.;
    let mut index = 0;
    while index < rows.len() {
        let row = &rows[index];
        if row.kind == Kind::Group {
            let mut depth = 1;
            let mut end = rows.len();
            for (n, other) in rows.iter().enumerate().skip(index + 1) {
                if other.kind == Kind::Group {
                    depth += 1;
                } else if other.kind == Kind::End {
                    depth -= 1;
                    if depth == 0 {
                        end = n;
                        break;
                    }
                }
            }
            height += preference_group_height(&rows[index + 1..end]) * row.progress();
            index = end + 1;
            continue;
        }
        height += match row.kind {
            Kind::Meta | Kind::End => 0.,
            Kind::Slider => 64.,
            _ => st::SETTINGS_ROW_HEIGHT,
        };
        index += 1;
    }
    height
}
