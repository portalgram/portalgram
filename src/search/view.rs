use super::*;

impl Welcome {
    pub(crate) fn archive_search_button(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let button = div()
            .id("archive-search")
            .size(px(40.))
            .flex_shrink_0()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(self.icons.kit["top_bar_search"].render());
        self.ripple_icon("archive-search".into(), button, (20., 20.), 40., cx)
            .on_click(cx.listener(|view, _, window, cx| {
                view.begin_archive_search();
                window.focus(&view.focus, cx);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    pub(crate) fn history_search_button(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let button = div()
            .id("history-search")
            .size(px(40.))
            .flex_shrink_0()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(self.icons.kit["top_bar_search"].render());
        self.ripple_icon("history-search".into(), button, (20., 20.), 40., cx)
            .on_click(cx.listener(|view, _, window, cx| {
                view.begin_chat_search();
                window.focus(&view.focus, cx);
                cx.stop_propagation();
                cx.notify();
            }))
    }

    pub(crate) fn dialog_search_field(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let value = &self.login.search;
        let cursor = if value.is_char_boundary(self.search.cursor) {
            self.search.cursor.min(value.len())
        } else {
            value.len()
        };
        let mut body = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .text_color(rgb(self.color(0xf5f5f5)));
        if self.search.select_all && !value.is_empty() {
            body = body.child(div().bg(rgb(self.color(0x2b5279))).child(value.clone()));
        } else if self.login.search_focused {
            body = body
                .child(div().flex_shrink_0().child(value[..cursor].to_owned()))
                .child(div().w(px(1.)).h(px(16.)).flex_shrink_0().bg(rgb(
                    self.color(if self.caret_lit { 0xf5f5f5 } else { 0x242f3d }),
                )))
                .child(div().truncate().child(value[cursor..].to_owned()));
            if value.is_empty() {
                body = body.child(
                    div()
                        .text_color(rgb(self.color(0x708499)))
                        .child(self.dialog_text("search", "Search")),
                );
            }
        } else {
            body = body.child(
                div()
                    .truncate()
                    .text_color(rgb(self.color(if value.is_empty() {
                        0x708499
                    } else {
                        0xf5f5f5
                    })))
                    .child(if value.is_empty() {
                        self.dialog_text("search", "Search")
                    } else {
                        value.clone()
                    }),
            );
        }
        let field = div()
            .flex_1()
            .min_w_0()
            .h(px(36.))
            .id("dialogs-search-field")
            .cursor(gpui::CursorStyle::IBeam)
            .on_click(cx.listener(|view, _, window, cx| {
                view.login.search_focused = true;
                view.picker.focused = false;
                view.search.cursor = view.login.search.len();
                window.focus(&view.focus, cx);
                cx.notify();
            }))
            .rounded(px(18.))
            .px(px(12.))
            .flex()
            .items_center()
            .bg(rgb(self.color(0x242f3d)))
            .text_size(px(13.))
            .child(body);
        if self.search.active(value) {
            field.child(
                div()
                    .id("search-clear")
                    .size(px(24.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.icons.kit["info_close"].render())
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.clear_dialog_search();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
        } else {
            field
        }
    }
    pub(crate) fn dialog_search_results(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().w_full().flex().flex_col();
        if self.search.scope == 0 && self.search.tab == 0 {
            let mut categories = div().flex().h(px(32.)).flex_shrink_0();
            for (id, fallback) in [
                (0, "Chats"),
                (1, "Channels"),
                (2, "Apps"),
                (3, "Posts"),
                (4, "Photos"),
                (5, "Videos"),
                (6, "Downloads"),
                (7, "Links"),
                (8, "Files"),
                (9, "Music"),
                (10, "Voice"),
            ] {
                let key = format!("search_category_{id}");
                if id == 6
                    && !self
                        .login
                        .settings_rows
                        .iter()
                        .any(|(name, _)| name == &key)
                {
                    continue;
                }
                let button = div()
                    .id(("search-category", id as usize))
                    .relative()
                    .flex_shrink_0()
                    .h_full()
                    .px(px(12.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(if id == self.search.category {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(self.color(if id == self.search.category {
                        0x6ab3f3
                    } else {
                        0x708499
                    })))
                    .child(self.dialog_text(&key, fallback))
                    .when(id == self.search.category, |d| {
                        d.child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left(px(10.))
                                .right(px(10.))
                                .h(px(2.))
                                .bg(rgb(self.color(0x6ab3f3))),
                        )
                    });
                categories = categories.child(
                    self.ripple_row(format!("search-category-{id}"), button, cx)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.search.category = id;
                            view.search.scope = 0;
                            view.search.tab = 0;
                            view.search.filter = 0;
                            view.search.exclude_archive = false;
                            cx.notify();
                        })),
                );
            }
            list = list.child(
                div()
                    .id("search-categories-scroll")
                    .flex()
                    .on_scroll(cx.listener(|view, event: &gpui::ScrollEvent, _, cx| {
                        let delta = event.delta.pixel_delta(px(32.));
                        let scroll = &view.search.tabs_scroll;
                        let distance = if delta.x != px(0.) { delta.x } else { delta.y };
                        scroll.set_offset(gpui::point(
                            (scroll.offset().x + distance).clamp(-scroll.max_offset().x, px(0.)),
                            px(0.),
                        ));
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .w_full()
                    .h(px(32.))
                    .overflow_x_scroll()
                    .track_scroll(&self.search.tabs_scroll)
                    .child(categories),
            );
        }
        let mut tabs = div()
            .h(px(40.))
            .flex()
            .w_full()
            .bg(rgb(self.color(0x17212b)));
        let tagged = self.login.search.trim_start().starts_with(['#', '$']);
        let mut choices = vec![(0, "search_my", "My Messages")];
        if self.search.scope != 0 {
            choices.insert(0, (2, "search_peer", "This Chat"));
        }
        if tagged {
            choices.push((3, "search_posts", "Public Posts"));
        }
        if self.login.folder || self.search.tab == 4 {
            choices.insert(0, (4, "search_archive", "Archive"));
        }
        for (tab, key, fallback) in choices {
            let button = div()
                .id(("search-tab", u64::from(tab)))
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(rgb(self.color(if tab == self.search.tab {
                    0x6ab3f3
                } else {
                    0x708499
                })))
                .child(div().truncate().child(self.dialog_text(key, fallback)))
                .when(tab == self.search.tab, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left(px(4.))
                            .right(px(4.))
                            .h(px(2.))
                            .bg(rgb(self.color(0x6ab3f3))),
                    )
                });
            tabs = tabs.child(
                self.ripple_row(format!("search-tab-{tab}"), button, cx)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if view.search.tab != tab {
                            view.search.filter = 0;
                            view.search.exclude_archive = false;
                        }
                        view.search.tab = tab;
                        view.search.selected = None;
                        cx.notify();
                    })),
            );
        }
        if self.search.scope != 0 || tagged || self.search.tab == 4 {
            list = list.child(tabs);
        }
        let keys = [
            ("search_all", "All chats"),
            ("search_private", "Private chats"),
            ("search_groups", "Group chats"),
            ("search_channels", "Channels"),
        ];
        let (key, fallback) = keys[self.search.filter.min(3) as usize];
        if let Some(snapshot) = &self.search.snapshot {
            for (index, row) in snapshot.rows.iter().enumerate() {
                if row.kind == 6 {
                    list = list.child(
                        div()
                            .px(px(24.))
                            .pt(px(36.))
                            .pb(px(20.))
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .text_center()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(self.color(0x708499)))
                                    .child(row.preview.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(self.color(0x708499)))
                                    .child(row.info.clone()),
                            ),
                    );
                    continue;
                }
                if row.kind == 7 {
                    let mut button = div()
                        .id("search-posts-action")
                        .relative()
                        .mx(px(20.))
                        .mb(px(24.))
                        .h(px(48.))
                        .rounded(px(st::CHOICE_RADIUS))
                        .bg(rgb(self.color(0x5288c1)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(13.))
                        .text_color(rgb(0xffffff))
                        .when(self.search.selected == Some(index), |d| {
                            d.border_1().border_color(rgb(0xffffff))
                        });
                    if let Some((before, after)) = row.name.split_once('\u{fffc}') {
                        let (width, height) = row
                            .date
                            .split_once(',')
                            .and_then(|(w, h)| {
                                Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
                            })
                            .filter(|(w, h)| *w > 0. && *h > 0. && *w <= 64. && *h <= 64.)
                            .unwrap_or((16., 16.));
                        button = button
                            .child(before.to_owned())
                            .when_some(row.avatar.as_ref(), |d, image| {
                                d.child(image.render(width, height, self.display_scale))
                            })
                            .child(after.to_owned());
                    } else {
                        button = button.child(div().truncate().child(row.name.clone()));
                    }
                    list = list.child(
                        self.ripple_rounded(
                            "search-posts-action".into(),
                            button,
                            st::CHOICE_RADIUS,
                            0xffffff,
                            st::PROFILE_ACTION_RIPPLE_ALPHA,
                            cx,
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.choose_search_row(index);
                            cx.notify();
                        })),
                    );
                    continue;
                }
                if row.kind == 9 {
                    let mut bar = div()
                        .h(px(st::SEARCH_SECTION_HEIGHT))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .bg(rgb(self.color(0x202b36)))
                        .text_size(px(12.))
                        .text_color(rgb(self.color(0x708499)))
                        .child(div().flex_1().min_w_0().truncate().child(row.name.clone()));
                    if snapshot
                        .rows
                        .get(index + 1)
                        .is_some_and(|row| row.kind == 2)
                        && self.search.tab == 0
                        && self.search.category == 0
                    {
                        let epoch = self.search.epoch;
                        let filter = div()
                            .id("search-options")
                            .relative()
                            .cursor_pointer()
                            .text_color(rgb(self.color(0x6ab3f3)))
                            .child(self.dialog_text(key, fallback));
                        bar = bar.child(
                            self.ripple_row("search-options".into(), filter, cx)
                                .on_click(cx.listener(
                                    move |view, event: &gpui::ClickEvent, _, cx| {
                                        view.open_search_context(epoch, event.position());
                                        cx.stop_propagation();
                                        cx.notify();
                                    },
                                )),
                        );
                    }
                    list = list.child(bar);
                    continue;
                }
                let active = self.search.selected == Some(index);
                let mut button = div()
                    .id(("search-result", index))
                    .relative()
                    .w_full()
                    .h(px(st::SEARCH_ROW_HEIGHT))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgb(self.color(0x2b5279))))
                    .when(!active, |d| d.hover(|d| d.bg(rgb(self.color(0x202b36)))));
                if let Some(avatar) = &row.avatar {
                    button = button.child(
                        avatar
                            .render(46., 46., self.display_scale)
                            .rounded_full()
                            .absolute()
                            .left(px(10.))
                            .top(px(8.)),
                    );
                }
                let title = div()
                    .absolute()
                    .left(px(if row.kind == 5 { 14. } else { 68. }))
                    .right(px(10.))
                    .top(px(9.))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(self.color(if active { 0xf5f5f9 } else { 0xf5f5fb })))
                            .child(row.name.clone()),
                    )
                    .when(!row.date.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .pl(px(5.))
                                .text_size(px(12.))
                                .text_color(rgb(self.color(if active {
                                    0xf5f5fc
                                } else {
                                    0x70849a
                                })))
                                .child(row.date.clone()),
                        )
                    });
                button = button.child(title).child(
                    div()
                        .absolute()
                        .left(px(68.))
                        .right(px(12.))
                        .top(px(32.))
                        .truncate()
                        .text_size(px(13.))
                        .text_color(rgb(self.color(if active { 0xf5f5fa } else { 0x708499 })))
                        .child(row.preview.clone()),
                );
                if row.kind == 4 {
                    let info = row.info.clone();
                    button = button.on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |view, _, _, cx| {
                            view.login.notice = Some((Instant::now(), info.clone()));
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    );
                    let token = row.sponsored.clone();
                    let seen = self.search.viewed.clone();
                    let epoch = self.search.epoch;
                    let sender = self.login.native.as_ref().map(|b| b.artwork_requests());
                    button = button
                        .child(
                            div()
                                .absolute()
                                .right(px(8.))
                                .bottom(px(3.))
                                .text_size(px(10.))
                                .text_color(rgb(self.color(0x6ab3f3)))
                                .id(("search-ad-info", index))
                                .cursor_pointer()
                                .child(self.dialog_text("search_ad", "Sponsored"))
                                .on_click(cx.listener({
                                    let info = row.info.clone();
                                    move |view, _, _, cx| {
                                        view.login.notice = Some((Instant::now(), info.clone()));
                                        cx.stop_propagation();
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            gpui::canvas(
                                move |bounds, window, _| {
                                    let visible = bounds.intersect(&window.content_mask().bounds);
                                    if visible.size.height >= bounds.size.height
                                        && !seen.borrow().contains(&token)
                                    {
                                        if sender.as_ref().is_some_and(|s| {
                                            s.try_send(
                                                format!("search_view:{epoch}|{token}\n")
                                                    .into_bytes(),
                                            )
                                            .is_ok()
                                        }) {
                                            seen.borrow_mut().insert(token.clone());
                                        }
                                    }
                                },
                                |_, _, _, _| (),
                            )
                            .absolute()
                            .inset_0(),
                        );
                }
                list = list.child(
                    self.ripple_dialog(format!("search-result-{index}"), button, cx)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.choose_search_row(index);
                            cx.notify();
                        })),
                );
            }
            if !snapshot.full {
                let epoch = self.search.epoch;
                let more = self.search.more.clone();
                let sender = self.login.native.as_ref().map(|b| b.artwork_requests());
                list = list.child(
                    div().h(px(32.)).relative().child(
                        gpui::canvas(
                            move |bounds, window, _| {
                                if bounds.intersect(&window.content_mask().bounds).size.height
                                    > px(0.)
                                    && more.get().is_none_or(|t| t.elapsed().as_secs_f32() > 1.)
                                {
                                    if sender.as_ref().is_some_and(|s| {
                                        s.try_send(format!("search_more:{epoch}\n").into_bytes())
                                            .is_ok()
                                    }) {
                                        more.set(Some(Instant::now()));
                                    }
                                }
                            },
                            |_, _, _, _| (),
                        )
                        .absolute()
                        .inset_0(),
                    ),
                );
            }
        }
        let loading = self.search.snapshot.as_ref().is_none_or(|s| s.loading);
        if loading
            || self
                .search
                .snapshot
                .as_ref()
                .is_some_and(|s| s.rows.is_empty())
        {
            list = list.child(
                div()
                    .w_full()
                    .py(px(36.))
                    .text_center()
                    .text_size(px(13.))
                    .text_color(rgb(self.color(0x708499)))
                    .child(self.dialog_text(
                        if loading {
                            "search_loading"
                        } else {
                            "search_empty"
                        },
                        if loading { "Loading..." } else { "No Results" },
                    )),
            );
        }
        list
    }
}
