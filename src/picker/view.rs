use super::*;
use gpui::{FontWeight, MouseButton, rgb};
impl Welcome {
    pub(crate) fn picker_dock(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.picker.visible() || !self.picker_docked() {
            return div();
        }
        if self.picker.phase() < 1. {
            window.on_next_frame(|window, _| window.refresh());
        }
        div()
            .relative()
            .w(px(self.picker_reserved()))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .child(
                self.picker_body(
                    st::SELECTOR_WIDTH,
                    self.viewport_height - crate::caption::HEIGHT as f32,
                    window,
                    cx,
                )
                .absolute()
                .right_0()
                .top_0(),
            )
    }
    pub(crate) fn picker_popup(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.picker.visible() || self.picker_docked() {
            return div();
        }
        let width = st::SELECTOR_WIDTH.min(self.viewport_width - 16.);
        let height = ((self.viewport_height - 70.) * 0.75)
            .clamp(st::SELECTOR_MIN_HEIGHT, st::SELECTOR_MAX_HEIGHT);
        let (width_phase, height_phase, alpha) = self.picker.popup_frame();
        if self.picker.phase() < 1. {
            window.on_next_frame(|window, _| window.refresh());
        }
        let panel = div()
            .id("selector-popup")
            .on_mouse_down_out(cx.listener(|v, event: &gpui::MouseDownEvent, _, cx| {
                let x = f32::from(event.position.x);
                let y = f32::from(event.position.y);
                let button = x >= v.viewport_width - st::SEND_RIGHT - 2. * st::BUTTON_WIDTH
                    && x < v.viewport_width - st::SEND_RIGHT - st::BUTTON_WIDTH
                    && y >= v.viewport_height - st::FIELD_HEIGHT;
                if v.picker.shown && !button {
                    v.picker.close();
                    cx.notify();
                }
            }))
            .absolute()
            .right(px(8.))
            .bottom(px(54.))
            .w(px(width * width_phase))
            .h(px(height * height_phase))
            .overflow_hidden()
            .rounded(px(8.))
            .bg(rgb(self.color(0x17212b)))
            .border_1()
            .border_color(rgb(self.color(0x202b36)))
            .opacity(alpha)
            .child(
                self.picker_body(width, height, window, cx)
                    .absolute()
                    .right_0()
                    .bottom_0(),
            )
            .when(self.picker.phase() < 1., |panel| {
                panel.child(div().absolute().inset_0().occlude())
            });
        div().child(panel)
    }
    fn picker_body(
        &self,
        width: f32,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut tabs = div()
            .relative()
            .h(px(st::SELECTOR_TABS))
            .w_full()
            .flex()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(self.color(0x101921)));
        for (tab, key, fallback) in [
            (0, "emoji", "Emoji"),
            (1, "stickers", "Stickers"),
            (2, "gifs", "GIF"),
        ] {
            let active = self.picker.tab == tab;
            let button = div()
                .id(("selector-tab", tab as u64))
                .relative()
                .flex_1()
                .h_full()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(self.color(if active { 0x6ab3f3 } else { 0x708499 })))
                .child(
                    div()
                        .relative()
                        .h_full()
                        .flex()
                        .items_center()
                        .px(px(4.))
                        .child(self.picker_label(key, fallback)),
                );
            tabs = tabs.child(
                self.ripple_row(format!("selector-tab-{tab}"), button, cx)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.switch_picker_tab(tab);
                        cx.notify();
                    })),
            );
        }
        let labels = [
            self.picker_label("emoji", "Emoji"),
            self.picker_label("stickers", "Stickers"),
            self.picker_label("gifs", "GIF"),
        ];
        let target = self.picker.tab as usize;
        let (from, phase) = self
            .picker
            .transition
            .as_ref()
            .map(|t| {
                (
                    t.old.tab as usize,
                    crate::ui::panel::ease_out_circ(t.started.elapsed().as_secs_f32() / 0.15),
                )
            })
            .unwrap_or((target, 1.));
        let color = self.color(0x6ab3f3);
        tabs = tabs.child(
            gpui::canvas(
                move |_, window, _| {
                    labels.map(|text| {
                        let mut font = gpui::font("Open Sans");
                        font.weight = FontWeight::SEMIBOLD;
                        let run = gpui::TextRun {
                            len: text.len(),
                            font,
                            color: rgb(color).into(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        f32::from(
                            window
                                .text_system()
                                .shape_line(text.into(), px(13.), &[run], None)
                                .width(),
                        ) + 8.
                    })
                },
                move |bounds, widths, window, _| {
                    let from_width = widths[from];
                    let to_width = widths[target];
                    let bar_width = from_width + (to_width - from_width) * phase;
                    let center =
                        (from as f32 + 0.5 + (target as f32 - from as f32) * phase) * width / 3.;
                    window.paint_quad(gpui::quad(
                        gpui::Bounds::new(
                            bounds.origin + point(px(center - bar_width / 2.), px(0.)),
                            gpui::size(px(bar_width), px(6.)),
                        ),
                        px(2.),
                        rgb(color),
                        px(0.),
                        gpui::rgba(0),
                        gpui::BorderStyle::default(),
                    ));
                },
            )
            .absolute()
            .left_0()
            .bottom_0()
            .w_full()
            .h(px(3.)),
        );
        let page_height = height - st::SELECTOR_TABS;
        let mut pages = div()
            .relative()
            .w_full()
            .h(px(page_height))
            .overflow_hidden();
        if let Some(transition) = self
            .picker
            .transition
            .as_ref()
            .filter(|t| t.started.elapsed().as_secs_f32() < 0.2)
        {
            window.on_next_frame(|window, _| window.refresh());
            let phase =
                crate::ui::panel::ease_out_circ(transition.started.elapsed().as_secs_f32() / 0.2);
            let old = self
                .picker_page(width, page_height, &transition.old, cx)
                .absolute()
                .top_0()
                .left(px(-transition.direction * width * phase));
            let new = self
                .picker_page(width, page_height, &self.picker, cx)
                .absolute()
                .top_0()
                .left(px(transition.direction * width * (1. - phase)));
            pages = pages
                .child(old)
                .child(new)
                .child(div().absolute().inset_0().occlude());
        } else {
            pages = pages.child(self.picker_page(width, page_height, &self.picker, cx));
        }
        let mut panel = div()
            .relative()
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(self.color(0x17212b)))
            .text_color(rgb(self.color(0xf5f5f5)))
            .font_family("Open Sans")
            .child(tabs)
            .child(pages);
        if let Some(index) = self.picker.variants {
            let choices = emoji::catalog().variants(index);
            let (left, top) = self
                .picker
                .variant_origin
                .unwrap_or((width - 232., height - 90.));
            let popup_width = choices.len() as f32 * 36. + 8.;
            let mut row = div()
                .absolute()
                .top(px(if top > 88. { top - 44. } else { top + 36. }.clamp(
                    st::SELECTOR_TABS,
                    height - 44. - st::SELECTOR_FOOTER,
                )))
                .left(px(left.clamp(7., (width - popup_width - 7.).max(7.))))
                .h(px(44.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(self.color(0x101921)))
                .bg(rgb(self.color(0x202b36)))
                .flex()
                .items_center()
                .px(px(4.));
            for id in choices {
                row = row.child(
                    div()
                        .id(("selector-skin", usize::from(id)))
                        .size(px(36.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(emoji::element(id, 24.))
                        .on_click(cx.listener(move |v, _, window, cx| {
                            v.picker_choose_emoji(id);
                            window.focus(&v.focus, cx);
                            cx.notify();
                        })),
                );
            }
            panel = panel.child(row);
        }
        panel
    }
    fn picker_page(&self, width: f32, height: f32, state: &State, cx: &mut Context<Self>) -> Div {
        let body_height = (height - st::SELECTOR_FOOTER - 44.).max(40.);
        let mut body = div()
            .id("selector-scroll")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&state.scroll);
        let mut headers = Vec::new();
        if state.tab == 0 {
            let (grid, positions) = self.picker_emoji_grid(width, body_height, state, cx);
            headers = positions;
            body = body.child(grid);
        } else {
            body = body.child(self.picker_media_grid(width, body_height, state, cx));
        }
        let mut footer = div()
            .h(px(st::SELECTOR_FOOTER))
            .w_full()
            .flex()
            .items_center()
            .flex_shrink_0()
            .bg(rgb(self.color(0x17212b)));
        if state.tab == 0 {
            let at = -f32::from(state.scroll.offset().y);
            let active = headers
                .iter()
                .rev()
                .find(|(_, y)| *y <= at + 1.)
                .map(|(i, _)| *i)
                .unwrap_or(1);
            for (index, name) in [
                "picker_recent",
                "picker_people",
                "picker_nature",
                "picker_food",
                "picker_activity",
                "picker_travel",
                "picker_objects",
                "picker_symbols",
            ]
            .into_iter()
            .enumerate()
            {
                let y = headers
                    .iter()
                    .find(|(i, _)| *i == index)
                    .map(|(_, y)| *y)
                    .unwrap_or(0.);
                let button =
                    div()
                        .id(("selector-category", index))
                        .relative()
                        .flex_1()
                        .h_full()
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.icons.kit[name].render_tinted(
                            self.color(if active == index { 0x6ab3f3 } else { 0x708499 }),
                        ));
                footer = footer.child(
                    self.ripple_row(format!("selector-category-{index}"), button, cx)
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.picker.query.clear();
                            v.picker.scroll.set_offset(point(
                                px(0.),
                                px(-y.min(f32::from(v.picker.scroll.max_offset().y))),
                            ));
                            cx.notify();
                        })),
                );
            }
        } else if state.tab == 1 {
            if let Some(snapshot) = &state.snapshot {
                let mut packs = div()
                    .id("selector-packs")
                    .w_full()
                    .h_full()
                    .flex()
                    .overflow_x_scroll();
                let mut y = 0.;
                let (_, edge, columns) = sticker_cells(width);
                for section in &snapshot.sections {
                    let top = y;
                    y += st::SELECTOR_HEADER
                        + (section.items.len() as f32 / columns as f32).ceil() * edge;
                    let icon = if let Some(item) = section.items.first() {
                        self.picker_asset_view(item, 28., 28., state, cx)
                    } else {
                        div().child(self.icons.kit["picker_stickers"].render())
                    };
                    packs = packs.child(
                        div()
                            .id(("selector-set", section.id))
                            .w(px(42.))
                            .h_full()
                            .flex_shrink_0()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon)
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.picker.scroll.set_offset(point(
                                    px(0.),
                                    px(-top.min(f32::from(v.picker.scroll.max_offset().y))),
                                ));
                                cx.notify();
                            })),
                    );
                }
                footer = footer.child(packs);
            }
        }
        let page = div()
            .id(("selector-page", state.tab as u64))
            .relative()
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(self.color(0x17212b)))
            .child(self.picker_search_field(state, cx))
            .child(body)
            .child(footer);
        div().w(px(width)).h(px(height)).child(page)
    }
    fn picker_search_field(&self, state: &State, cx: &mut Context<Self>) -> Div {
        let text = if state.query.is_empty() {
            state.label("search", "Search")
        } else {
            state.query.clone()
        };
        let cursor = state.cursor.min(state.query.len());
        let cursor = if state.query.is_char_boundary(cursor) {
            cursor
        } else {
            state.query.len()
        };
        let prefix = state.query[..cursor].to_owned();
        let focused = state.focused;
        let selected = state.select_all && focused;
        let color = self.color(if state.query.is_empty() {
            0x708499
        } else {
            0xf5f5f5
        });
        let highlight = self.color(0x2f6ea5);
        let caret = self.color(0x6ab3f3);
        let editor = gpui::canvas(
            move |_, window, _| {
                let layout = crate::ui::text::Layout::new(&text, 100000., 13., color, 18., window);
                let at =
                    crate::ui::text::Layout::new(&prefix, 100000., 13., color, 18., window).width;
                (layout, at)
            },
            move |bounds, (layout, at), window, cx| {
                let offset = (at - f32::from(bounds.size.width) + 2.).max(0.);
                let origin = bounds.origin
                    + point(px(-offset), px((f32::from(bounds.size.height) - 18.) / 2.));
                if selected {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(origin, gpui::size(px(layout.width), px(18.))),
                        rgb(highlight),
                    ));
                }
                layout.paint(origin, 18., window, cx);
                if focused {
                    window.paint_quad(gpui::fill(
                        gpui::Bounds::new(
                            origin + point(px(at), px(2.)),
                            gpui::size(px(1.), px(14.)),
                        ),
                        rgb(caret),
                    ));
                }
            },
        )
        .size_full();
        div()
            .h(px(44.))
            .w_full()
            .px(px(9.))
            .pt(px(10.))
            .pb(px(1.))
            .flex_shrink_0()
            .child(
                div()
                    .id("selector-search")
                    .size_full()
                    .rounded_full()
                    .bg(rgb(self.color(0x202b36)))
                    .cursor(gpui::CursorStyle::IBeam)
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .gap(px(7.))
                    .child(self.icons.kit["picker_search"].render())
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(editor),
                    )
                    .when(!state.query.is_empty(), |d| {
                        d.child(
                            div()
                                .id("selector-search-clear")
                                .size(px(24.))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(self.icons.kit["profile_close"].render())
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.picker.query.clear();
                                    v.picker.cursor = 0;
                                    v.picker.select_all = false;
                                    cx.stop_propagation();
                                    cx.notify();
                                })),
                        )
                    })
                    .on_click(cx.listener(|v, _, window, cx| {
                        v.picker.focused = true;
                        v.picker.cursor = v.picker.query.len();
                        v.picker.select_all = false;
                        v.login.search_focused = false;
                        window.focus(&v.focus, cx);
                        cx.notify();
                    })),
            )
    }
    fn picker_emoji_grid(
        &self,
        width: f32,
        height: f32,
        state: &State,
        cx: &mut Context<Self>,
    ) -> (Div, Vec<(usize, f32)>) {
        let catalog = emoji::catalog();
        let columns = ((width - 11.) / st::SELECTOR_CELL).floor().max(1.) as usize;
        let cell = ((width - 11.) / columns as f32).floor();
        let row = cell - 2. * st::SELECTOR_ROW_SUB;
        let visible = -f32::from(state.scroll.offset().y);
        let mut groups = Vec::new();
        if state.query.is_empty() {
            if !state.recent.is_empty() {
                groups.push((0, state.recent.clone()));
            }
            groups.extend(
                catalog
                    .sections
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (i + 1, s.clone())),
            );
        } else {
            let mut found = state
                .snapshot
                .as_ref()
                .map(|s| {
                    s.matches
                        .iter()
                        .filter_map(|s| catalog.find(s).map(|(i, _)| i))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if let Some((id, _)) = catalog.find(&state.query) {
                if !found.contains(&id) {
                    found.insert(0, id);
                }
            }
            groups.push((8, found));
        }
        let titles = [
            ("recent", "Recent"),
            ("people", "Smileys and People"),
            ("nature", "Animals and Nature"),
            ("food", "Food and Drink"),
            ("activity", "Activity"),
            ("travel", "Travel and Places"),
            ("objects", "Objects"),
            ("symbols", "Symbols and Flags"),
            ("results", "Search Results"),
        ];
        let mut y = 0.;
        let mut children = Vec::new();
        let mut headers = Vec::new();
        for (section, ids) in groups {
            headers.push((section, y));
            if y + st::SELECTOR_HEADER >= visible && y <= visible + height {
                children.push(
                    div()
                        .absolute()
                        .left(px(14.))
                        .top(px(y))
                        .h(px(st::SELECTOR_HEADER))
                        .flex()
                        .items_center()
                        .text_size(px(13.))
                        .text_color(rgb(self.color(0x708499)))
                        .child(state.label(titles[section].0, titles[section].1)),
                );
            }
            y += st::SELECTOR_HEADER;
            for (index, id) in ids.iter().copied().enumerate() {
                let id = if section > 0 && section < 8 {
                    state.preferred.get(&id).copied().unwrap_or(id)
                } else {
                    id
                };
                let cy = y + (index / columns) as f32 * row;
                if cy + row < visible || cy > visible + height {
                    continue;
                }
                let x = 7. + (index % columns) as f32 * cell;
                let button = div()
                    .id(("selector-emoji", section * 10000 + index))
                    .relative()
                    .absolute()
                    .left(px(x))
                    .top(px(cy))
                    .w(px(cell))
                    .h(px(row))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(self.color(0x202b36))))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(emoji::element(id, st::SELECTOR_EMOJI));
                let button = self
                    .ripple_rounded(
                        format!("selector-emoji-{section}-{index}"),
                        button,
                        8.,
                        self.color(0x6ab3f3),
                        0.15,
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |v, _, _, cx| {
                            if emoji::catalog().variants(id).len() > 1 {
                                v.picker.variants = Some(id);
                                v.picker.variant_origin =
                                    Some((x, st::SELECTOR_TABS + 44. + cy - visible));
                                cx.stop_propagation();
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |v, _, _, cx| {
                            if emoji::catalog().entries[id as usize].variants {
                                let started = Instant::now();
                                v.picker.pending_variant = Some((id, started));
                                cx.spawn(async move |entity, cx| {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(500))
                                        .await;
                                    let _ = entity.update(cx, |v, cx| {
                                        if v.picker.pending_variant == Some((id, started)) {
                                            v.picker.variants = Some(id);
                                            v.picker.variant_origin =
                                                Some((x, st::SELECTOR_TABS + 44. + cy - visible));
                                            cx.notify();
                                        }
                                    });
                                })
                                .detach();
                            }
                        }),
                    )
                    .on_click(cx.listener(move |v, _, window, cx| {
                        v.picker.pending_variant = None;
                        if v.picker.variants.is_none() {
                            v.picker_choose_emoji(id);
                            window.focus(&v.focus, cx);
                        }
                        cx.notify();
                    }));
                children.push(div().child(button));
            }
            y += (ids.len() as f32 / columns as f32).ceil() * row;
        }
        if y < height {
            y = height;
        }
        (
            div().relative().w_full().h(px(y)).children(children),
            headers,
        )
    }
    fn picker_media_grid(
        &self,
        width: f32,
        height: f32,
        state: &State,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(snapshot) = &state.snapshot else {
            return self.picker_empty(true, state);
        };
        let visible = -f32::from(state.scroll.offset().y);
        let mut y = 0.;
        let mut children = Vec::new();
        let mut count = 0;
        for section in &snapshot.sections {
            if state.tab == 1 {
                let id = section.id;
                let header = div()
                    .absolute()
                    .left(px(14.))
                    .top(px(y))
                    .w(px(width - 28.))
                    .h(px(st::SELECTOR_HEADER))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(13.))
                    .text_color(rgb(self.color(0x708499)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(section.title.clone())
                            .id(("selector-pack-title", id))
                            .cursor_pointer()
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.open_sticker_set(id);
                                cx.notify();
                            })),
                    );
                let header = if !section.installed {
                    header.child(
                        div()
                            .id(("selector-install", id))
                            .px(px(12.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .bg(rgb(self.color(0x2f6ea5)))
                            .text_color(rgb(0xffffff))
                            .child(state.label("add", "ADD"))
                            .on_click(cx.listener(move |v, _, _, cx| {
                                v.login
                                    .command(&format!("picker_install:{}|{id}", v.picker.epoch));
                                cx.notify();
                            })),
                    )
                } else {
                    header
                };
                children.push(header);
                y += st::SELECTOR_HEADER;
            }
            let (cells, total) = if state.tab == 2 {
                super::layout::gifs(&section.items, width)
            } else {
                let (left, edge, columns) = sticker_cells(width);
                (
                    (0..section.items.len())
                        .map(|index| super::layout::Cell {
                            index,
                            x: left + (index % columns) as f32 * edge,
                            y: (index / columns) as f32 * edge,
                            width: edge,
                            height: edge,
                        })
                        .collect(),
                    (section.items.len() as f32 / columns as f32).ceil() * edge,
                )
            };
            for cell in cells {
                count += 1;
                let top = y + cell.y;
                if top + cell.height < visible || top > visible + height {
                    continue;
                }
                let item = &section.items[cell.index];
                let id = item.id;
                let art = self.picker_asset_view(item, cell.width, cell.height, state, cx);
                let button = div()
                    .id(gpui::SharedString::from(format!(
                        "selector-document-{}-{id}",
                        section.id
                    )))
                    .absolute()
                    .left(px(cell.x))
                    .top(px(top))
                    .w(px(cell.width))
                    .h(px(cell.height))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(self.color(0x202b36))))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(art)
                    .when(item.locked, |d| {
                        d.child(
                            self.icons.kit["picker_lock"]
                                .render()
                                .absolute()
                                .right(px(4.))
                                .bottom(px(4.)),
                        )
                    })
                    .on_click(cx.listener(move |v, _, _, cx| {
                        let reply = v.login.reply.as_ref().map(|r| r.id).unwrap_or(0);
                        v.login.command(&format!(
                            "picker_send:{}|{}|{id}|{reply}",
                            v.picker.epoch,
                            v.login.selected_chat.unwrap_or(0)
                        ));
                        cx.notify();
                    }));
                children.push(div().child(button));
            }
            y += total;
        }
        if state.tab == 2 && snapshot.more && !snapshot.loading && visible + height * 2. >= y {
            let mut requested = state.more_requested.borrow_mut();
            if requested.is_none_or(|(last, at)| last != count || at.elapsed().as_secs_f32() > 5.) {
                if let Some(sender) = self.login.native.as_ref().map(|b| b.artwork_requests()) {
                    if sender
                        .try_send(format!("picker_more:{}\n", state.epoch).into_bytes())
                        .is_ok()
                    {
                        *requested = Some((count, Instant::now()));
                    }
                }
            }
        }
        if count == 0 {
            return self.picker_empty(snapshot.loading, state);
        }
        div()
            .relative()
            .w_full()
            .h(px(y.max(height)))
            .children(children)
    }
    fn picker_empty(&self, loading: bool, state: &State) -> Div {
        div()
            .w_full()
            .py(px(60.))
            .text_center()
            .text_size(px(13.))
            .text_color(rgb(self.color(0x708499)))
            .child(state.label(
                if loading { "loading" } else { "empty" },
                if loading {
                    "Loading…"
                } else {
                    "Nothing found"
                },
            ))
    }
    pub(super) fn picker_asset_view(
        &self,
        item: &model::Item,
        width: f32,
        height: f32,
        state: &State,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = item.id;
        if let Some((kind, bytes)) = state.assets.get(&id) {
            if *kind == 'e' {
                return div()
                    .size(px(32.))
                    .text_color(rgb(self.color(0x708499)))
                    .child("!");
            }
            if matches!(*kind, 'f' | 'v') {
                let source = if *kind == 'v' {
                    portalgram::media::Source::Bytes(bytes.clone())
                } else {
                    let Some(path) = std::str::from_utf8(bytes)
                        .ok()
                        .filter(|s| !s.contains('\0'))
                        .map(std::path::PathBuf::from)
                    else {
                        return div();
                    };
                    portalgram::media::Source::File(path)
                };
                let mut players = state.players.borrow_mut();
                while players.len() >= 24
                    && !players.contains_key(&(id, width as u16, height as u16))
                {
                    players.pop_first();
                }
                let player = players
                    .entry((id, width as u16, height as u16))
                    .or_insert_with(|| {
                        let icons = [
                            self.icons.kit["viewer_play"].clone(),
                            self.icons.kit["viewer_pause"].clone(),
                            self.icons.kit["viewer_volume_off"].clone(),
                            self.icons.kit["viewer_volume_on"].clone(),
                        ];
                        cx.new(|cx| {
                            crate::ui::player::PlayerView::preview(source, width, height, icons, cx)
                        })
                    });
                return div().w(px(width)).h(px(height)).child(player.clone());
            }
            let edge = if state.tab == 1 {
                width.min(height) - 8.
            } else {
                width.max(height)
            };
            let mut animations = state.animations.borrow_mut();
            while animations.len() >= 64 && !animations.contains_key(&(id, edge as u16)) {
                animations.pop_first();
            }
            let view = animations.entry((id, edge as u16)).or_insert_with(|| {
                let bytes = bytes.clone();
                let kind = *kind;
                cx.new(|cx| {
                    crate::profile::animation::Animation::new(
                        kind,
                        bytes,
                        edge,
                        "Could not load preview".into(),
                        cx,
                    )
                })
            });
            return div().size(px(edge)).child(view.clone());
        }
        let sender = self.login.native.as_ref().map(|b| b.artwork_requests());
        let pending = state.asset_requests.clone();
        let epoch = state.epoch;
        let prefix = if state.pack {
            "pack_asset"
        } else {
            "picker_asset"
        };
        let placeholder = emoji::catalog()
            .find(&item.emoji)
            .map(|(id, _)| emoji::element(id, 24.));
        div()
            .w(px(width))
            .h(px(height))
            .relative()
            .when_some(placeholder, |d, p| {
                d.child(
                    p.absolute()
                        .left(px((width - 24.) / 2.))
                        .top(px((height - 24.) / 2.)),
                )
            })
            .child(
                gpui::canvas(
                    move |_, _, _| {
                        let mut requests = pending.borrow_mut();
                        requests.retain(|_, time| time.elapsed().as_secs_f32() < 3.);
                        if requests.len() < 12
                            && requests
                                .get(&id)
                                .is_none_or(|t| t.elapsed().as_secs_f32() > 3.)
                            && sender.as_ref().is_some_and(|s| {
                                s.try_send(format!("{prefix}:{epoch}|{id}\n").into_bytes())
                                    .is_ok()
                            })
                        {
                            requests.insert(id, Instant::now());
                        }
                    },
                    |_, _, _, _| (),
                )
                .size_full(),
            )
    }
}

fn sticker_cells(width: f32) -> (f32, f32, usize) {
    let available = (width - (st::SELECTOR_STICKER_PADDING - 7.)).floor();
    let columns = (available / st::SELECTOR_STICKER_MIN).floor().max(1.) as usize;
    let edge = (available / columns as f32).floor();
    ((width - edge * columns as f32) / 2., edge, columns)
}
