use super::{State as Preview, model::Snapshot};
use crate::{Welcome, ui::metrics as st};
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};
use std::time::Instant;
#[derive(Default)]
pub(crate) struct State {
    preview: Preview,
    shown: bool,
    changed: Option<Instant>,
    serial: u64,
}
impl State {
    pub(crate) fn visible(&self) -> bool {
        self.shown
            || self
                .changed
                .is_some_and(|t| t.elapsed().as_secs_f32() < 0.2)
    }
    fn label(&self, key: &str, fallback: &str) -> String {
        self.preview.label(key, fallback)
    }
}
impl Welcome {
    fn begin_sticker_pack(&mut self) -> u64 {
        let serial = self.sticker_pack.serial.wrapping_add(1).max(1);
        self.sticker_pack = State {
            shown: true,
            changed: Some(Instant::now()),
            serial,
            preview: Preview {
                pack: true,
                tab: 1,
                epoch: serial,
                ..Default::default()
            },
        };
        self.login.search_focused = false;
        self.picker.focused = false;
        serial
    }
    pub(crate) fn open_sticker_pack(&mut self, message: i64) {
        let Some(peer) = self.login.selected_chat else {
            return;
        };
        let epoch = self.begin_sticker_pack();
        self.login
            .command(&format!("pack_open:{epoch}|{peer}|{message}"));
    }
    pub(crate) fn open_sticker_set(&mut self, set: u64) {
        if set == 0 || set > u64::MAX - 1000 {
            return;
        }
        let epoch = self.begin_sticker_pack();
        self.login.command(&format!("pack_set:{epoch}|{set}"));
    }
    pub(crate) fn close_sticker_pack(&mut self) {
        self.sticker_pack.shown = false;
        self.sticker_pack.changed = Some(Instant::now());
        self.login.command("pack_close");
    }
    pub(crate) fn sync_sticker_pack(&mut self) {
        if self.login.pack_sent.take().is_some_and(|data| {
            data.split_once('|').is_some_and(|(epoch, _)| {
                epoch.parse::<u64>().ok() == Some(self.sticker_pack.serial)
            })
        }) {
            self.login.reply = None;
            self.close_sticker_pack();
        }
        for (asset, data) in std::mem::take(&mut self.login.pack_data) {
            if !self.sticker_pack.shown {
                continue;
            }
            if asset {
                self.sticker_pack.preview.accept_asset(&data);
            } else if let Some(snapshot) = Snapshot::decode(&data) {
                if snapshot.epoch == self.sticker_pack.serial {
                    self.sticker_pack.preview.snapshot = Some(snapshot);
                }
            }
        }
        if !self.sticker_pack.visible() {
            self.sticker_pack.preview = Preview::default();
        }
    }
    pub(crate) fn sticker_pack_action(&mut self) {
        let state = &self.sticker_pack;
        let Some(set) = state
            .preview
            .snapshot
            .as_ref()
            .and_then(|s| s.sections.first())
        else {
            return;
        };
        if state.label("busy", "0") == "1" {
            return;
        }
        if set.installed && state.label("official", "0") == "1" {
            self.close_sticker_pack();
            return;
        }
        let command = format!(
            "pack_action:{}|{}",
            state.serial,
            if set.installed { "remove" } else { "install" }
        );
        if set.installed {
            self.login.warning = Some(crate::ui::confirm::Confirm::action(
                state.label("confirm", "Remove this sticker pack?"),
                state.label("remove_confirm", "Remove"),
                state.label("cancel", "Cancel"),
                command,
            ));
        } else {
            self.login.command(&command);
        }
    }
    pub(crate) fn sticker_pack_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let state = &self.sticker_pack;
        if !state.visible() {
            return div();
        }
        let p = state
            .changed
            .map(|t| (t.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or(1.);
        let alpha = if state.shown { p } else { 1. - p };
        if p < 1. {
            window.on_next_frame(|w, _| w.refresh());
        }
        let width = st::PACK_WIDTH.min(self.viewport_width - 24.);
        let snapshot = state.preview.snapshot.as_ref();
        let set = snapshot.and_then(|s| s.sections.first());
        let count = set.map(|s| s.items.len()).unwrap_or(0);
        let rows = count.div_ceil(5);
        let content = (rows as f32 * st::PACK_CELL + 26.)
            .clamp(100., st::PACK_MAX_HEIGHT)
            .min((self.viewport_height - 180.).max(80.));
        let height = st::PACK_TITLE + content + st::PACK_FOOTER;
        let top = ((self.viewport_height - height) / 2.).max(24.);
        let mut grid = div()
            .relative()
            .w_full()
            .h(px((rows as f32 * st::PACK_CELL + 26.).max(content)));
        let scroll = -f32::from(state.preview.scroll.offset().y);
        if let Some(set) = set {
            for (index, item) in set.items.iter().enumerate() {
                let y = 13. + (index / 5) as f32 * st::PACK_CELL;
                if y + st::PACK_CELL < scroll || y > scroll + content {
                    continue;
                }
                let id = item.id;
                let tile = div()
                    .id(("pack-sticker", id))
                    .absolute()
                    .left(px(19. + (index % 5) as f32 * st::PACK_CELL))
                    .top(px(y))
                    .size(px(st::PACK_CELL))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.picker_asset_view(
                        item,
                        st::PACK_CELL,
                        st::PACK_CELL,
                        &state.preview,
                        cx,
                    ));
                let tile = self
                    .ripple_rounded(
                        format!("pack-sticker-{id}"),
                        tile,
                        8.,
                        self.color(0x6ab3f3),
                        0.15,
                        cx,
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if v.login.can_send {
                            if let Some(peer) = v.login.selected_chat {
                                let reply = v.login.reply.as_ref().map(|r| r.id).unwrap_or(0);
                                v.login.command(&format!(
                                    "pack_send:{}|{peer}|{id}|{reply}",
                                    v.sticker_pack.serial
                                ));
                            }
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }));
                grid = grid.child(tile);
            }
        } else {
            grid = grid.child(
                div()
                    .py(px(36.))
                    .text_center()
                    .child(state.label("loading", "Loading…")),
            );
        }
        let installed = set.is_some_and(|s| s.installed);
        let official = state.label("official", "0") == "1";
        let label = if installed && official {
            state.label("done", "Done")
        } else if installed {
            state.label("remove", "Remove pack")
        } else {
            state.label("add", "Add stickers")
        };
        let button = div()
            .id("pack-action")
            .w_full()
            .h(px(42.))
            .rounded(px(21.))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .text_size(px(14.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .bg(rgb(self.color(if installed && !official {
                0x202b36
            } else {
                0x2f6ea5
            })))
            .text_color(rgb(if installed && !official {
                self.color(0xff595a)
            } else {
                0xffffff
            }))
            .child(label)
            .when(count > 0 && !official, |d| {
                d.child(
                    div()
                        .px(px(5.))
                        .rounded(px(8.))
                        .text_size(px(12.))
                        .bg(rgb(0xffffff))
                        .text_color(rgb(self.color(if installed { 0xff595a } else { 0x2f6ea5 })))
                        .child(count.to_string()),
                )
            });
        let button = self
            .ripple_rounded(
                "pack-action".into(),
                button,
                21.,
                self.color(0x6ab3f3),
                0.18,
                cx,
            )
            .on_click(cx.listener(|v, _, _, cx| {
                v.sticker_pack_action();
                cx.stop_propagation();
                cx.notify();
            }));
        let close = div()
            .id("pack-close")
            .size(px(32.))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(self.icons.kit["profile_close"].render());
        let close = self
            .ripple_rounded(
                "pack-close".into(),
                close,
                16.,
                self.color(0x6ab3f3),
                0.15,
                cx,
            )
            .on_click(cx.listener(|v, _, _, cx| {
                v.close_sticker_pack();
                cx.stop_propagation();
                cx.notify();
            }));
        let body = div()
            .id("sticker-pack-box")
            .absolute()
            .left(px((self.viewport_width - width) / 2.))
            .top(px(top + (1. - alpha) * 8.))
            .w(px(width))
            .h(px(height))
            .rounded(px(st::CHOICE_RADIUS))
            .overflow_hidden()
            .bg(rgb(self.color(0x17212b)))
            .opacity(alpha)
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .h(px(st::PACK_TITLE))
                    .pl(px(24.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(16.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(
                        div().flex_1().min_w_0().truncate().child(
                            set.map(|s| s.title.clone())
                                .unwrap_or_else(|| state.label("loading", "Loading…")),
                        ),
                    )
                    .child(close),
            )
            .child(
                div()
                    .id("pack-scroll")
                    .h(px(content))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&state.preview.scroll)
                    .on_scroll(|_, window, _| window.on_next_frame(|w, _| w.refresh()))
                    .child(grid),
            )
            .child(div().px(px(16.)).py(px(12.)).child(button));
        div()
            .absolute()
            .inset_0()
            .font_family("Open Sans")
            .text_color(rgb(self.color(0xf5f5f5)))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba((alpha * 120.) as u32))
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|v, _, _, cx| {
                            v.close_sticker_pack();
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    ),
            )
            .child(body)
    }
}
