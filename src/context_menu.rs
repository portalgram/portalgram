use crate::Welcome;
use gpui::{Context, Div, Pixels, Point, RenderImage, Window, div, img, prelude::*, px, rgb};
use std::{sync::Arc, time::Instant};

pub struct Item {
    id: usize,
    text: String,
    icon: Option<Arc<RenderImage>>,
    separator: bool,
    enabled: bool,
    attention: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(generation: u64, rows: &str) -> String {
        let rows = rows
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        format!("{generation}|{rows}")
    }

    #[test]
    fn ignores_old_and_closed_requests_and_rejects_partial_models() {
        let mut state = State {
            generation: 4,
            shown: true,
            ..Default::default()
        };
        state.receive(&packet(3, "0\t436f7079\t\t0\t1\t0\t0\n"));
        assert!(state.items.is_empty());
        state.receive(&packet(4, "0\t436f7079\t\t0\t1\t0\t0\n"));
        assert_eq!(state.items[0].text, "Copy");
        state.receive(&packet(4, "0\t436f7079\t\t0\t1\t0\t0\ninvalid"));
        assert_eq!(state.items.len(), 1);
        state.close();
        state.receive(&packet(4, "0\t436f7079\t\t0\t1\t0\t0\n"));
        assert!(state.items.is_empty());
    }

    #[test]
    fn keyboard_skips_separators_and_keeps_generation_in_actions() {
        let mut state = State {
            generation: 8,
            shown: true,
            ..Default::default()
        };
        state.receive(&packet(
            8,
            "0\t41\t\t0\t1\t0\t0\n1\t\t\t1\t1\t0\t0\n2\t42\t\t0\t0\t0\t0\n3\t43\t\t0\t1\t0\t0\n",
        ));
        state.key("down");
        assert_eq!(state.selected, Some(0));
        state.key("down");
        assert_eq!(state.selected, Some(3));
        assert_eq!(state.key("enter").as_deref(), Some("context_action:8|3"));
        assert!(!state.visible());
    }
}

#[derive(Default)]
pub struct State {
    generation: u64,
    origin: Point<Pixels>,
    items: Vec<Item>,
    shown: bool,
    started: Option<Instant>,
    retired: Vec<Arc<RenderImage>>,
    selected: Option<usize>,
}

impl State {
    pub fn close(&mut self) {
        self.shown = false;
        self.selected = None;
        self.clear_items();
    }

    fn clear_items(&mut self) {
        for item in self.items.drain(..) {
            if let Some(icon) = item.icon {
                self.retired.push(icon);
            }
        }
    }

    pub fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.retired)
    }

    pub fn visible(&self) -> bool {
        self.shown
    }

    pub fn key(&mut self, key: &str) -> Option<String> {
        if key == "escape" {
            self.close();
            return None;
        }
        let enabled = self
            .items
            .iter()
            .filter(|item| item.enabled && !item.separator)
            .map(|item| item.id)
            .collect::<Vec<_>>();
        if enabled.is_empty() {
            return None;
        }
        match key {
            "up" | "down" => {
                let at = self
                    .selected
                    .and_then(|selected| enabled.iter().position(|id| *id == selected));
                let next = match (key, at) {
                    ("up", Some(at)) => (at + enabled.len() - 1) % enabled.len(),
                    ("down", Some(at)) => (at + 1) % enabled.len(),
                    ("up", None) => enabled.len() - 1,
                    _ => 0,
                };
                self.selected = Some(enabled[next]);
            }
            "enter" => {
                let selected = self.selected.unwrap_or(enabled[0]);
                let command = format!("context_action:{}|{selected}", self.generation);
                self.close();
                return Some(command);
            }
            _ => {}
        }
        None
    }

    pub fn receive(&mut self, data: &str) {
        let Some((generation, rows)) = data.split_once('|') else {
            return;
        };
        if generation.parse::<u64>().ok() != Some(self.generation) || !self.shown {
            return;
        }
        let Some(bytes) = crate::codec::unhex_limited(rows, 1_000_000) else {
            return;
        };
        let Ok(rows) = String::from_utf8(bytes) else {
            return;
        };
        let items = rows
            .lines()
            .map(|line| {
                let mut fields = line.split('\t');
                let id = fields.next()?.parse().ok()?;
                let text = String::from_utf8(crate::chats::unhex(fields.next()?)?).ok()?;
                let icon = crate::ui::icons::decode(fields.next()?);
                let separator = fields.next()? == "1";
                let enabled = fields.next()? == "1";
                let _submenu = fields.next()?;
                let attention = fields.next()? == "1";
                Some(Item {
                    id,
                    text,
                    icon,
                    separator,
                    enabled,
                    attention,
                })
            })
            .collect::<Option<Vec<_>>>();
        if let Some(items) = items {
            self.clear_items();
            self.items = items;
            self.started = Some(Instant::now());
        }
    }
}

impl Welcome {
    pub fn open_chat_context(&mut self, peer: u64, origin: Point<Pixels>) {
        self.open_context("context_chat", peer, origin);
    }

    pub fn open_message_context(&mut self, message: i64, origin: Point<Pixels>) {
        if message > 0 {
            self.open_context("context_message", message as u64, origin);
        }
    }

    fn open_context(&mut self, kind: &str, target: u64, origin: Point<Pixels>) {
        self.context.generation = self.context.generation.wrapping_add(1);
        self.context.origin = origin;
        self.context.clear_items();
        self.context.started = None;
        self.context.shown = true;
        self.context.selected = None;
        self.login
            .command(&format!("{kind}:{}|{target}", self.context.generation));
    }

    pub fn context_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if !self.context.shown || self.context.items.is_empty() {
            return div();
        }
        let width = self
            .context
            .items
            .iter()
            .map(|item| {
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
            .fold(168., f32::max)
            .min(320.);
        let height = 10.
            + self
                .context
                .items
                .iter()
                .map(|item| if item.separator { 8. } else { 32. })
                .sum::<f32>();
        let origin = self.context.origin;
        let right = f32::from(origin.x) + width > self.viewport_width;
        let above = f32::from(origin.y) + height > self.viewport_height;
        let elapsed = self
            .context
            .started
            .map(|time| time.elapsed().as_secs_f32())
            .unwrap_or(0.);
        let progress = (elapsed / 0.2).min(1.);
        let extent = 1. - (1. - progress).powi(3);
        if progress < 1. {
            window.request_animation_frame();
        }
        let x = if right {
            f32::from(origin.x) - width * extent
        } else {
            f32::from(origin.x)
        };
        let y = if above {
            f32::from(origin.y) - height * extent
        } else {
            f32::from(origin.y)
        };
        let mut body = div().w(px(width)).py(px(5.)).bg(rgb(self.color(0x17212b)));
        for item in &self.context.items {
            if item.separator {
                body = body.child(
                    div()
                        .h(px(8.))
                        .py(px(3.))
                        .child(div().h(px(2.)).bg(rgb(self.color(0x101921)))),
                );
                continue;
            }
            let id = item.id;
            let generation = self.context.generation;
            let mut row = div()
                .id(("context-action", id))
                .w_full()
                .h(px(32.))
                .relative()
                .when(self.context.selected == Some(id), |row| {
                    row.bg(rgb(self.color(0x202b36)))
                })
                .text_size(px(13.))
                .text_color(rgb(self.color(if item.attention {
                    0xe85a5a
                } else {
                    0xf5f5f5
                })))
                .when(item.enabled, |row| {
                    row.cursor_pointer()
                        .hover(|style| style.bg(rgb(self.color(0x202b36))))
                })
                .when(!item.enabled, |row| row.opacity(0.5));
            if let Some(icon) = &item.icon {
                row = row.child(
                    img(icon.clone())
                        .absolute()
                        .left(px(15.))
                        .top(px(5.))
                        .size(px(22.)),
                );
            }
            row = row.child(
                div()
                    .absolute()
                    .left(px(54.))
                    .top(px(7.))
                    .whitespace_nowrap()
                    .child(item.text.clone()),
            );
            if item.enabled {
                row = row.on_click(cx.listener(move |view, _, _, cx| {
                    view.context.close();
                    view.login
                        .command(&format!("context_action:{generation}|{id}"));
                    cx.stop_propagation();
                    cx.notify();
                }));
            }
            body = body.child(row);
        }
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("context-dismiss")
                    .absolute()
                    .inset_0()
                    .occlude()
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
            )
            .child(
                div()
                    .id("context-popup")
                    .absolute()
                    .left(px(x.max(0.)))
                    .top(px(y.max(0.)))
                    .w(px(width * extent))
                    .h(px(height * extent))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .occlude()
                    .opacity(progress)
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|_, _, _, cx| cx.stop_propagation()),
                    )
                    .child(body),
            )
    }
}
