use super::*;

impl Welcome {
    pub(crate) fn open_search_context(&mut self, epoch: u64, origin: Point<Pixels>) {
        self.open_context("context_search", epoch, origin);
    }

    pub(crate) fn open_music_context(
        &mut self,
        peer: u64,
        epoch: u64,
        document: u64,
        origin: Point<Pixels>,
    ) {
        self.open_context(
            "context_music",
            format!("{peer},{epoch},{document}"),
            origin,
        );
    }
    pub(crate) fn notification_context(&mut self, scope: &str, peer: u64, origin: Point<Pixels>) {
        self.open_context("notification:menu", format!("{scope}|{peer}"), origin);
        self.context.action_prefix = "notification:menu_action".into();
    }
    pub(crate) fn notification_tone_context(
        &mut self,
        epoch: u64,
        id: &str,
        origin: Point<Pixels>,
    ) {
        self.open_context("notification:tone_menu", format!("{epoch}|{id}"), origin);
        self.context.action_prefix = "notification:menu_action".into();
    }
    pub(crate) fn notification_duration_context(&mut self, epoch: u64, origin: Point<Pixels>) {
        self.open_context("notification:duration_menu", epoch, origin);
        self.context.action_prefix = "notification:menu_action".into();
    }
    pub fn open_chat_context(&mut self, peer: u64, origin: Point<Pixels>) {
        self.open_context("context_chat", peer, origin);
    }

    pub fn open_message_context(&mut self, message: i64, origin: Point<Pixels>) {
        if self.login.selected_messages.contains(&message) {
            self.open_selection_context(origin);
            return;
        }
        if message > 0 {
            self.open_context("context_message", message as u64, origin);
        }
    }

    pub fn open_selection_context(&mut self, origin: Point<Pixels>) {
        let ids = self
            .login
            .selected_messages
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        if !ids.is_empty() {
            self.open_context("context_selected", ids, origin);
        }
    }

    fn open_context(&mut self, kind: &str, target: impl std::fmt::Display, origin: Point<Pixels>) {
        self.context.action_prefix.clear();
        self.context.generation = self.context.generation.wrapping_add(1);
        self.context.origin = origin;
        self.context.clear_items();
        self.context.started = None;
        self.context.shown = true;
        self.context.closing = None;
        self.context.path.clear();
        self.context.panel_bounds.borrow_mut().clear();
        self.context.apex.clear();
        self.context.aim_epoch = self.context.aim_epoch.wrapping_add(1);
        self.context.selected = None;
        self.login
            .command(&format!("{kind}:{}|{target}", self.context.generation));
    }

    pub fn context_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.context.visible() {
            return div();
        }
        let mut layer = div().absolute().inset_0().child(
            div()
                .id("context-dismiss")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_move(cx.listener(|view, _, _, cx| {
                    let selected = view.context.path.last().copied();
                    if view.context.selected != selected {
                        view.context.selected = selected;
                        view.context.aim_epoch = view.context.aim_epoch.wrapping_add(1);
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|view, _, _, cx| {
                        view.context.close();
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(|view, _, _, cx| {
                        view.context.close();
                        cx.stop_propagation();
                        cx.notify();
                    }),
                ),
        );
        let mut parent = -1;
        let mut origin = self.context.origin;
        let mut force_left = false;
        for level in 0..=self.context.path.len() {
            let (panel, next, next_left) =
                self.context_panel(parent, origin, level, force_left, window, cx);
            layer = layer.child(panel);
            let Some(id) = self.context.path.get(level) else {
                break;
            };
            parent = *id as i32;
            origin = next;
            force_left = next_left;
        }
        layer
    }

    fn context_panel(
        &self,
        parent: i32,
        origin: Point<Pixels>,
        level: usize,
        force_left: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, Point<Pixels>, bool) {
        let width = self
            .context
            .items
            .iter()
            .filter(|item| item.parent == parent)
            .map(|item| {
                if item.width > 0. {
                    return item.width;
                }
                crate::ui::text::Layout::new(
                    &item.text,
                    1000.,
                    13.,
                    self.color(0xf5f5f5),
                    18.,
                    window,
                )
                .width
                    + 71.
            })
            .fold(0., f32::max)
            .max(1.);
        let first = self.context.items.iter().find(|item| item.parent == parent);
        let padding_top = first.map(|item| item.padding_top).unwrap_or(5.);
        let padding_bottom = first.map(|item| item.padding_bottom).unwrap_or(5.);
        let height = padding_top
            + padding_bottom
            + self
                .context
                .items
                .iter()
                .filter(|item| item.parent == parent)
                .map(|item| item.height)
                .sum::<f32>();
        let right = force_left || f32::from(origin.x) + width > self.viewport_width;
        let above = parent < 0 && f32::from(origin.y) + height > self.viewport_height;
        let elapsed = (if parent < 0 {
            self.context.started
        } else {
            self.context.sub_started.get(&(parent as usize)).copied()
        })
        .map(|time| time.elapsed().as_secs_f32())
        .unwrap_or(0.);
        let progress = (elapsed / (crate::ui::panel::SHOW_MS / 1000.)).min(1.);
        let (width_factor, height_factor, mut opacity, fade) = crate::ui::panel::frame(elapsed);
        if let Some(closing) = self.context.closing {
            opacity *= 1.
                - (closing.elapsed().as_secs_f32() / (crate::ui::panel::HIDE_MS / 1000.)).min(1.);
        }
        if progress < 1. || self.context.closing.is_some() {
            window.request_animation_frame();
        }
        let scale = window.scale_factor();
        let frame_width = (width * width_factor * scale).round() / scale;
        let frame_height = (height * height_factor * scale).round() / scale;
        let final_x = (f32::from(origin.x) - if right { width } else { 0. })
            .clamp(0., (self.viewport_width - width).max(0.));
        let final_y = (f32::from(origin.y) - if above { height } else { 0. })
            .clamp(0., (self.viewport_height - height).max(0.));
        let x = final_x + if right { width - frame_width } else { 0. };
        let y = final_y + if above { height - frame_height } else { 0. };
        let mut body = div()
            .absolute()
            .left(px(if right { frame_width - width } else { 0. }))
            .top(px(if above { frame_height - height } else { 0. }))
            .w(px(width))
            .pt(px(padding_top))
            .pb(px(padding_bottom))
            .font_family("Open Sans")
            .font_weight(gpui::FontWeight::NORMAL);
        let mut row_top = padding_top;
        let mut next_origin = origin;
        let next_width = self
            .context
            .path
            .get(level)
            .map(|id| {
                self.context
                    .items
                    .iter()
                    .filter(|item| item.parent == *id as i32)
                    .map(|item| item.width)
                    .fold(0., f32::max)
            })
            .unwrap_or(0.);
        let next_left = final_x + width + next_width > self.viewport_width;
        for item in self
            .context
            .items
            .iter()
            .filter(|item| item.parent == parent)
        {
            if self.context.path.get(level) == Some(&item.id) {
                next_origin = gpui::point(
                    px(if next_left {
                        final_x + 1.
                    } else {
                        final_x + width - 1.
                    }),
                    px(final_y + row_top
                        - self
                            .context
                            .items
                            .iter()
                            .find(|child| child.parent == item.id as i32)
                            .map(|child| child.padding_top)
                            .unwrap_or(5.)),
                );
            }
            let row_offset = row_top;
            row_top += item.height;
            if item.separator {
                body = body.child(
                    div()
                        .h(px(item.height))
                        .py(px(((item.height - 2.) / 2.).max(0.)))
                        .child(div().h(px(2.)).bg(rgb(self.color(0x101921)))),
                );
                continue;
            }
            let id = item.id;
            let generation = self.context.generation;
            let selected = self.context.selected == Some(id) || self.context.path.contains(&id);
            let colors = item.colors.unwrap_or([
                self.color(if item.attention { 0xe85a5a } else { 0xf5f5f5 }),
                self.color(if item.attention { 0xe85a5a } else { 0xf5f5f5 }),
                self.color(0x6d7883),
                self.color(0x17212b),
                self.color(0x202b36),
            ]);
            let mut row = div()
                .id(("context-action", id))
                .w_full()
                .h(px(item.height))
                .relative()
                .text_size(px(item.font))
                .text_color(rgb(if !item.enabled {
                    colors[2]
                } else if selected {
                    colors[1]
                } else {
                    colors[0]
                }))
                .when(item.enabled, |row| row.cursor_pointer());
            if selected {
                row = row.child(
                    gpui::canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let frame = gpui::Bounds::new(
                                bounds.origin
                                    - gpui::point(
                                        px(if right { frame_width - width } else { 0. }),
                                        px(row_offset
                                            + if above { frame_height - height } else { 0. }),
                                    ),
                                gpui::size(px(frame_width), px(frame_height)),
                            );
                            window.with_content_mask(
                                Some(gpui::ContentMask { bounds }),
                                |window| {
                                    window.paint_quad(gpui::quad(
                                        frame,
                                        px(crate::ui::panel::RADIUS),
                                        rgb(colors[4]),
                                        px(0.),
                                        gpui::transparent_black(),
                                        gpui::BorderStyle::default(),
                                    ));
                                },
                            );
                        },
                    )
                    .absolute()
                    .inset_0(),
                );
            }
            if item.enabled {
                row = self.ripple_row(format!("context:{generation}:{id}"), row, cx);
            }
            if let Some(icon) = if selected {
                item.hover_icon.as_ref().or(item.icon.as_ref())
            } else {
                item.icon.as_ref()
            } {
                row = row.child(
                    img(icon.clone())
                        .absolute()
                        .left(px(item.icon_left))
                        .top(px(item.icon_top))
                        .w(px(item.icon_width))
                        .h(px(item.icon_height)),
                );
            }
            row = row.child(
                div()
                    .absolute()
                    .left(px(item.text_left))
                    .top(px(item.text_top))
                    .line_height(px(item.line_height))
                    .max_w(px((width
                        - item.text_left
                        - 17.
                        - if item.submenu { item.arrow_width } else { 0. })
                    .max(1.)))
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(item.text.clone()),
            );
            let submenu = item.submenu;
            let enabled = item.enabled;
            if submenu {
                row = row.child(
                    self.icons.kit["submenu_arrow"]
                        .render()
                        .absolute()
                        .right(px(item.arrow_skip))
                        .top(px((item.height - item.arrow_height) / 2.))
                        .w(px(item.arrow_width))
                        .h(px(item.arrow_height)),
                );
            }
            row = row.on_mouse_move(cx.listener(
                move |view, event: &gpui::MouseMoveEvent, _, cx| {
                    if !enabled {
                        return;
                    }
                    if let Some(epoch) =
                        view.context
                            .pointer_hover(id, parent, submenu, event.position)
                    {
                        cx.spawn(async move |entity, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(300))
                                .await;
                            let _ = entity.update(cx, |view, cx| {
                                if view.context.shown && view.context.aim_epoch == epoch {
                                    view.context.hover(id, parent, submenu);
                                    cx.notify();
                                }
                            });
                        })
                        .detach();
                    }
                    cx.notify();
                },
            ));
            if item.enabled {
                row = row.on_click(cx.listener(move |view, _, _, cx| {
                    if submenu {
                        view.context.hover(id, parent, true);
                        cx.notify();
                        return;
                    }
                    view.context.close();
                    let command = view.context.action_command(id);
                    view.login.command(&command);
                    cx.stop_propagation();
                    cx.notify();
                }));
            }
            body = body.child(row);
        }
        let fade_top = (height * fade).min(frame_height);
        let fade_height =
            (height * crate::ui::panel::FADE_HEIGHT).min((frame_height - fade_top).max(0.));
        let fade_start = if above {
            frame_height - fade_top - fade_height
        } else {
            fade_top
        } / frame_height.max(1.);
        let fade_end = fade_start + fade_height / frame_height.max(1.);
        let overlay = div()
            .absolute()
            .inset_0()
            .rounded(px(crate::ui::panel::RADIUS))
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(
                    gpui::rgba((self.color(0x17212b) << 8) | if above { 255 } else { 0 }),
                    fade_start,
                ),
                gpui::linear_color_stop(
                    gpui::rgba((self.color(0x17212b) << 8) | if above { 0 } else { 255 }),
                    fade_end,
                ),
            ));
        let panel_bounds = self.context.panel_bounds.clone();
        let panel = div()
            .id(("context-popup", level))
            .absolute()
            .left(px(x.max(0.)))
            .top(px(y.max(0.)))
            .w(px(frame_width))
            .h(px(frame_height))
            .rounded(px(crate::ui::panel::RADIUS))
            .bg(rgb(first
                .and_then(|item| item.colors)
                .map(|colors| colors[3])
                .unwrap_or(self.color(0x17212b))))
            .shadow(vec![gpui::BoxShadow {
                color: gpui::rgba((255. * crate::ui::panel::SHADOW_ALPHA).round() as u32).into(),
                offset: gpui::point(px(0.), px(1.)),
                blur_radius: px(crate::ui::panel::SHADOW_BLUR),
                spread_radius: px(0.),
                inset: false,
            }])
            .overflow_hidden()
            .occlude()
            .opacity(opacity)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(body)
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, _, _| {
                        panel_bounds.borrow_mut().insert(parent, bounds);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when(fade_height > 0., |panel| panel.child(overlay));
        (panel.into_any_element(), next_origin, next_left)
    }
}
