use super::animation::Animation;
use super::*;
use std::{cell::RefCell, collections::BTreeMap};

pub struct Gift {
    pub index: u32,
    pub name: String,
    pub unique: bool,
    pub pinned: bool,
    pub number: u32,
    pub center: u32,
    pub edge: u32,
    pub from: String,
    pub date: String,
    pub stars: u64,
    pub message: String,
    pub model: String,
    pub backdrop: String,
    pub pattern: String,
}
pub struct Gifts {
    pub peer: u64,
    pub generation: u64,
    pub loading: bool,
    pub done: bool,
    pub entries: Vec<Gift>,
}
impl Gifts {
    pub fn decode(data: &str) -> Option<Self> {
        let mut fields = data.splitn(5, '|');
        let (peer, generation, loading, done) = (
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()? == "1",
            fields.next()? == "1",
        );
        let text = String::from_utf8(crate::codec::unhex_limited(
            fields.next()?,
            8 * 1024 * 1024,
        )?)
        .ok()?;
        let decode =
            |field: &str| String::from_utf8(crate::codec::unhex_limited(field, 65536)?).ok();
        let entries = text
            .lines()
            .map(|line| {
                let mut f = line.split('\t');
                Some(Gift {
                    index: f.next()?.parse().ok()?,
                    name: decode(f.next()?)?,
                    unique: f.next()? == "1",
                    pinned: f.next()? == "1",
                    number: f.next()?.parse().ok()?,
                    center: u32::from_str_radix(f.next()?, 16).ok()?,
                    edge: u32::from_str_radix(f.next()?, 16).ok()?,
                    from: decode(f.next()?)?,
                    date: decode(f.next()?)?,
                    stars: f.next()?.parse().ok()?,
                    message: decode(f.next()?)?,
                    model: decode(f.next()?)?,
                    backdrop: decode(f.next()?)?,
                    pattern: decode(f.next()?)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            peer,
            generation,
            loading,
            done,
            entries,
        })
    }
}
#[derive(Default)]
pub(super) struct GiftViews {
    pub shown: bool,
    pub nft: bool,
    pub selected: Option<u32>,
    pub epoch: Option<(u64, u64)>,
    opened: Option<Instant>,
    closing: Option<Instant>,
    detail_opened: Option<Instant>,
    detail_closing: Option<Instant>,
    views: RefCell<BTreeMap<(u32, bool), gpui::Entity<Animation>>>,
}
impl GiftViews {
    pub fn open(&mut self) {
        self.shown = true;
        self.opened = Some(Instant::now());
        self.closing = None;
        self.selected = None;
    }
    pub fn close(&mut self) {
        self.shown = false;
        self.closing.get_or_insert_with(Instant::now);
    }
    pub fn visible(&self) -> bool {
        self.shown
            || self
                .closing
                .is_some_and(|time| time.elapsed().as_secs_f32() < 0.2)
    }
    pub fn select(&mut self, index: u32) {
        self.selected = Some(index);
        self.detail_opened = Some(Instant::now());
        self.detail_closing = None;
    }
    pub fn close_detail(&mut self) {
        self.detail_closing.get_or_insert_with(Instant::now);
    }
    pub fn tick(&mut self) {
        if self
            .detail_closing
            .is_some_and(|time| time.elapsed().as_secs_f32() >= 0.2)
        {
            self.selected = None;
            self.detail_closing = None;
        }
    }
    pub(super) fn opacity(&self) -> f32 {
        self.closing
            .map(|time| 1. - (time.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or_else(|| {
                self.opened
                    .map(|time| (time.elapsed().as_secs_f32() / 0.2).min(1.))
                    .unwrap_or(1.)
            })
    }
}
impl Welcome {
    fn gift_text(&self, id: &str, fallback: &str) -> String {
        self.login
            .settings_rows
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| fallback.into())
    }
    fn gift_art(&self, index: u32, large: bool, edge: f32, cx: &mut Context<Self>) -> Div {
        let Some(gifts) = self.login.user_gifts.as_ref() else {
            return div().size(px(edge));
        };
        if let Some((kind, data)) = self.login.gift_assets.get(&index) {
            if *kind == 'e' {
                return div()
                    .relative()
                    .size(px(edge))
                    .text_size(px(11.))
                    .child(String::from_utf8_lossy(data).into_owned());
            }
            let mut views = self.profile.gifts.views.borrow_mut();
            let view = if let Some(view) = views.get(&(index, large)) {
                view.clone()
            } else {
                while views.len() >= 16 {
                    views.pop_first();
                }
                let kind = *kind;
                let data = data.clone();
                let error = self.gift_text("gift_load_failed", "Could not load preview media.");
                let view = cx.new(|cx| Animation::new(kind, data, edge, error, cx));
                views.insert((index, large), view.clone());
                view
            };
            view.update(cx, |view, cx| {
                view.set_active(large || self.profile.gifts.selected.is_none(), cx)
            });
            return div().relative().size(px(edge)).child(view);
        }
        let (peer, generation) = (gifts.peer, gifts.generation);
        let command = self
            .login
            .native
            .as_ref()
            .map(|backend| backend.artwork_requests());
        let last = self.profile.gift_requests.clone();
        div().relative().size(px(edge)).child(
            gpui::canvas(
                move |bounds, window, _| {
                    let intersection = bounds.intersect(&window.content_mask().bounds);
                    if intersection.size.width <= px(0.) || intersection.size.height <= px(0.) {
                        return;
                    }
                    let mut last = last.borrow_mut();
                    if last
                        .get(&index)
                        .is_none_or(|last| last.elapsed().as_secs_f32() > 2.)
                    {
                        if command.as_ref().is_some_and(|sender| {
                            sender
                                .try_send(
                                    format!("peer_gifts:{peer}|{generation}|asset|{index}\n")
                                        .into_bytes(),
                                )
                                .is_ok()
                        }) {
                            last.insert(index, Instant::now());
                        }
                    }
                },
                |_, _, _, _| (),
            )
            .absolute()
            .inset_0(),
        )
    }
    pub(crate) fn sync_profile_gifts(&mut self) {
        if !self.profile.visible() {
            self.login.user_gifts = None;
            self.login.gift_assets.clear();
            self.profile.gifts.shown = false;
        }
        let epoch = self
            .login
            .user_gifts
            .as_ref()
            .map(|gifts| (gifts.peer, gifts.generation));
        if epoch != self.profile.gifts.epoch || !self.profile.visible() {
            self.profile.gifts.views.borrow_mut().clear();
            self.profile.gift_requests.borrow_mut().clear();
            self.profile.gifts.epoch = epoch;
        }
    }
    pub(super) fn profile_gifts_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.profile.gifts.visible() {
            return div();
        }
        let opacity = self.profile.gifts.opacity();
        if opacity < 1. {
            window.request_animation_frame();
        }
        let Some(gifts) = self
            .login
            .user_gifts
            .as_ref()
            .filter(|gifts| Some(gifts.peer) == self.profile.peer)
        else {
            return div();
        };
        let width = (self.profile_width() - 20.).max(0.);
        let tile = (width - 16.) / 3.;
        let mut grid = div().flex().flex_col().gap(px(8.));
        let entries = gifts
            .entries
            .iter()
            .filter(|gift| !self.profile.gifts.nft || gift.unique)
            .collect::<Vec<_>>();
        for row in entries.chunks(3) {
            let mut line = div().flex().gap(px(8.));
            for gift in row {
                let index = gift.index;
                let button = div()
                    .id(("profile-gift", index))
                    .relative()
                    .size(px(tile))
                    .rounded(px(10.))
                    .overflow_hidden()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgb(gift.center), 0.),
                        linear_color_stop(rgb(gift.edge), 1.),
                    ))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.gift_art(index, false, st::GIFT_TILE_ART_SIZE.min(tile - 12.), cx))
                    .when(gift.number > 0, |button| {
                        button.child(
                            div()
                                .absolute()
                                .top(px(4.))
                                .right(px(4.))
                                .text_size(px(10.))
                                .text_color(rgb(0xffffff))
                                .child(format!("#{}", gift.number)),
                        )
                    })
                    .when(gift.pinned, |button| {
                        button.child(
                            div()
                                .absolute()
                                .top(px(4.))
                                .left(px(4.))
                                .child(self.icons.kit["pin"].render()),
                        )
                    });
                line = line.child(
                    self.ripple_row(format!("profile-gift-{index}"), button, cx)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.profile.gifts.select(index);
                            cx.stop_propagation();
                            cx.notify();
                        })),
                );
            }
            grid = grid.child(line);
        }
        let mut body = div()
            .id("profile-gifts-scroll")
            .max_h(px(self.viewport_height - 190.))
            .overflow_y_scroll()
            .p(px(10.))
            .child(grid);
        if !gifts.done {
            let (peer, generation) = (gifts.peer, gifts.generation);
            body = body.child(
                div()
                    .id("profile-gifts-more")
                    .w_full()
                    .h(px(42.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(self.color(0x6ab3f6)))
                    .cursor_pointer()
                    .child(if gifts.loading {
                        self.custom_text("Загрузка…", "Loading…")
                    } else {
                        self.custom_text("Загрузить ещё", "Load more")
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.login
                            .command(&format!("peer_gifts:{peer}|{generation}|more"));
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        let mut tabs = div()
            .h(px(36.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(24.))
            .text_size(px(13.));
        for (index, title) in [self.gift_text("gifts_all", "All Gifts"), "NFT".into()]
            .into_iter()
            .enumerate()
        {
            let active = self.profile.gifts.nft == (index == 1);
            tabs = tabs.child(
                div()
                    .id(("profile-gifts-tab", index))
                    .cursor_pointer()
                    .text_color(rgb(self.color(if active { 0xf5f5f5 } else { 0x708499 })))
                    .child(title)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.profile.gifts.nft = index == 1;
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        }
        let back = div()
            .id("profile-gifts-back")
            .size(px(44.))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(self.icons.back.render())
            .on_click(cx.listener(|view, _, _, cx| {
                view.profile.gifts.close();
                cx.stop_propagation();
                cx.notify();
            }));
        let back = self.ripple_icon("profile-gifts-back".into(), back, (22., 22.), 40., cx);
        let close = div()
            .id("profile-gifts-close")
            .relative()
            .size(px(44.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(self.icons.kit["info_close"].render());
        let close = self
            .ripple_icon("profile-gifts-close".into(), close, (22., 22.), 40., cx)
            .on_click(cx.listener(|view, _, _, cx| {
                view.close_user_profile();
                cx.stop_propagation();
                cx.notify();
            }));
        let panel = div()
            .w(px(width + 20.))
            .max_h(px(self.profile_layer_height()))
            .rounded(px(8.))
            .overflow_hidden()
            .occlude()
            .opacity(opacity)
            .bg(rgb(self.color(0x17212b)))
            .text_color(rgb(self.color(0xf5f5f5)))
            .child(
                div()
                    .h(px(56.))
                    .flex()
                    .items_center()
                    .child(back)
                    .child(
                        div()
                            .flex_1()
                            .pl(px(12.))
                            .child(self.gift_text("gifts_title", "Gifts")),
                    )
                    .child(close),
            )
            .child(tabs)
            .child(body)
            .when_some(
                self.login
                    .user_profile
                    .as_ref()
                    .map(|profile| profile.text("gifts_about"))
                    .filter(|text| !text.is_empty()),
                |panel, text| {
                    panel.child(
                        div()
                            .px(px(20.))
                            .py(px(24.))
                            .text_center()
                            .text_color(rgb(self.color(0x708499)))
                            .child(text),
                    )
                },
            );
        let mut layer = div()
            .absolute()
            .inset_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(layer_top(self.viewport_height)))
            .child(
                div()
                    .id("profile-gifts-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.close_user_profile();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(panel);
        if let Some(gift) = self
            .profile
            .gifts
            .selected
            .and_then(|index| gifts.entries.iter().find(|gift| gift.index == index))
        {
            let opacity = self
                .profile
                .gifts
                .detail_closing
                .map(|time| 1. - (time.elapsed().as_secs_f32() / 0.2).min(1.))
                .unwrap_or_else(|| {
                    self.profile
                        .gifts
                        .detail_opened
                        .map(|time| (time.elapsed().as_secs_f32() / 0.2).min(1.))
                        .unwrap_or(1.)
                });
            if opacity < 1. {
                window.request_animation_frame();
            }
            let mut info = div()
                .w_full()
                .flex()
                .flex_col()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(self.color(0x202b36)))
                .overflow_hidden();
            for (name, value) in [
                (self.gift_text("gift_from", "From"), gift.from.clone()),
                (self.gift_text("gift_date", "Date"), gift.date.clone()),
                (
                    self.gift_text("gift_value", "Value"),
                    gift.stars.to_string(),
                ),
                (self.gift_text("gift_model", "Model"), gift.model.clone()),
                (
                    self.gift_text("gift_backdrop", "Backdrop"),
                    gift.backdrop.clone(),
                ),
                (
                    self.gift_text("gift_symbol", "Symbol"),
                    gift.pattern.clone(),
                ),
            ] {
                if value.is_empty() {
                    continue;
                }
                let price = name == self.gift_text("gift_value", "Value");
                let value = div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .when(price, |row| row.child(self.icons.kit["gift_star"].render()))
                    .child(value);
                info = info.child(
                    div()
                        .px(px(12.))
                        .py(px(8.))
                        .flex()
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(rgb(self.color(0x202b36)))
                        .text_size(px(12.))
                        .child(div().w(px(70.)).flex_shrink_0().child(name))
                        .child(div().flex_1().min_w_0().child(value)),
                );
            }
            if !gift.message.is_empty() {
                info = info.child(
                    div()
                        .px(px(12.))
                        .py(px(8.))
                        .text_size(px(13.))
                        .child(gift.message.clone()),
                );
            }
            let terms = self.gift_text("gift_terms", "");
            let label = self.gift_text("gift_terms_label", "");
            let url = self.gift_text("gift_terms_url", "");
            let highlight = terms
                .find(&label)
                .filter(|_| !label.is_empty())
                .map(|offset| {
                    (
                        offset..offset + label.len(),
                        gpui::HighlightStyle {
                            color: Some(rgb(self.color(0x6ab3f6)).into()),
                            ..Default::default()
                        },
                    )
                });
            let terms = gpui::StyledText::new(terms.clone()).with_highlights(highlight);
            let panel = div()
                .w(px(width))
                .max_h(px(self.viewport_height - 64.))
                .p(px(20.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(16.))
                .rounded(px(8.))
                .occlude()
                .opacity(opacity)
                .bg(rgb(self.color(0x17212b)))
                .text_color(rgb(self.color(0xf5f5f5)))
                .child(self.gift_art(gift.index, true, st::GIFT_DETAIL_ART_SIZE, cx))
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(gift.name.clone()),
                )
                .child(info)
                .when(!url.is_empty(), |panel| {
                    panel.child(
                        div()
                            .id("profile-gift-terms")
                            .w_full()
                            .text_center()
                            .text_color(rgb(self.color(0x708499)))
                            .text_size(px(13.))
                            .cursor_pointer()
                            .child(terms)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.open_url(&url);
                                cx.stop_propagation();
                            })),
                    )
                })
                .child(
                    div()
                        .id("profile-gift-ok")
                        .w_full()
                        .h(px(40.))
                        .rounded(px(4.))
                        .bg(rgb(self.color(0x5288c1)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.gift_text("gift_ok", "OK"))
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.profile.gifts.close_detail();
                            cx.stop_propagation();
                            cx.notify();
                        })),
                );
            layer = layer.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("profile-gift-detail-dismiss")
                            .absolute()
                            .inset_0()
                            .bg(rgba(0x00000066))
                            .opacity(opacity)
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.profile.gifts.close_detail();
                                cx.stop_propagation();
                                cx.notify();
                            })),
                    )
                    .child(panel),
            );
        }
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gift_pages_preserve_identity_attributes_and_empty_loading_state() {
        let hex = |text: &str| {
            text.as_bytes()
                .iter()
                .map(|value| format!("{value:02x}"))
                .collect::<String>()
        };
        let row = format!(
            "0\t{}\t1\t1\t54425\t396557\t315549\t{}\t{}\t50\t{}\t{}\t{}\t{}",
            hex("Test NFT"),
            hex("Sender"),
            hex("21 May"),
            hex("Message"),
            hex("Model"),
            hex("Backdrop"),
            hex("Symbol")
        );
        let wire = format!("9007199254740993|5|0|1|{}", hex(&row));
        let gifts = Gifts::decode(&wire).unwrap();
        assert_eq!(gifts.peer, 9007199254740993);
        assert_eq!(gifts.generation, 5);
        assert_eq!(gifts.entries.len(), 1);
        assert_eq!(gifts.entries[0].number, 54425);
        assert_eq!(gifts.entries[0].model, "Model");
        assert_eq!(gifts.entries[0].message, "Message");
        assert!(gifts.entries[0].unique && gifts.entries[0].pinned && gifts.done);
        let loading = Gifts::decode("42|6|1|0|").unwrap();
        assert!(loading.loading && !loading.done && loading.entries.is_empty());
        assert!(Gifts::decode("42|6|0|0|ff").is_none());
    }
}
