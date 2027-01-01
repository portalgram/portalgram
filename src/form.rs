use crate::Welcome;
use gpui::{Context, Div, FontWeight, RenderImage, Window, div, img, prelude::*, px, rgb};
use std::{sync::Arc, time::Instant};

struct Node {
    id: usize,
    kind: u8,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    font: f32,
    weight: u16,
    color: u32,
    text: String,
    image: Option<Arc<RenderImage>>,
    checked: bool,
    enabled: bool,
}

#[derive(Default)]
pub struct State {
    token: u64,
    width: f32,
    height: f32,
    nodes: Vec<Node>,
    retired: Vec<Arc<RenderImage>>,
    opened: Option<Instant>,
    closing: Option<Instant>,
}

impl State {
    pub fn reset(&mut self) {
        self.clear();
        self.token = 0;
    }
    pub fn visible(&self) -> bool {
        self.opened.is_some()
    }

    pub fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        if self
            .closing
            .is_some_and(|time| time.elapsed().as_secs_f32() >= 0.2)
        {
            self.clear();
        }
        std::mem::take(&mut self.retired)
    }

    fn clear(&mut self) {
        for node in self.nodes.drain(..) {
            if let Some(image) = node.image {
                self.retired.push(image);
            }
        }
        self.opened = None;
        self.closing = None;
    }

    pub fn receive(&mut self, data: &str) {
        let Some((token, data)) = data.split_once('|') else {
            return;
        };
        let Ok(token) = token.parse::<u64>() else {
            return;
        };
        if token < self.token {
            return;
        }
        if data.is_empty() {
            if self.token == token && self.opened.is_some() {
                if self.closing.is_none() {
                    self.closing = Some(Instant::now());
                }
            } else {
                self.clear();
            }
            self.token = token;
            return;
        }
        if token == self.token && self.closing.is_some() {
            return;
        }
        let Some(bytes) = crate::codec::unhex_limited(data, 4_000_000) else {
            return;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            return;
        };
        let mut lines = text.lines();
        let Some(header) = lines.next() else {
            return;
        };
        let Some((width, height)) = header.split_once('\t') else {
            return;
        };
        let Some((width, height)) = width.parse::<f32>().ok().zip(height.parse::<f32>().ok())
        else {
            return;
        };
        if !width.is_finite()
            || !height.is_finite()
            || !(1. ..=1600.).contains(&width)
            || !(1. ..=10000.).contains(&height)
        {
            return;
        }
        let nodes = lines
            .map(|line| {
                let mut fields = line.split('\t');
                let id = fields.next()?.parse().ok()?;
                let kind = fields.next()?.parse().ok()?;
                let x = fields.next()?.parse::<f32>().ok()?;
                let y = fields.next()?.parse::<f32>().ok()?;
                let width = fields.next()?.parse::<f32>().ok()?;
                let height = fields.next()?.parse::<f32>().ok()?;
                let font = fields.next()?.parse::<f32>().ok()?.clamp(8., 40.);
                let weight = fields.next()?.parse().ok()?;
                let color = u32::from_str_radix(fields.next()?, 16).ok()?;
                let text = String::from_utf8(crate::chats::unhex(fields.next()?)?).ok()?;
                let image = crate::ui::icons::decode(fields.next()?);
                let checked = fields.next()? == "1";
                let enabled = fields.next()? == "1";
                if ![x, y, width, height, font]
                    .iter()
                    .all(|value| value.is_finite())
                    || !(0. ..=1600.).contains(&width)
                    || !(0. ..=10000.).contains(&height)
                {
                    return None;
                }
                Some(Node {
                    id,
                    kind,
                    x,
                    y,
                    width,
                    height,
                    font,
                    weight,
                    color,
                    text,
                    image,
                    checked,
                    enabled,
                })
            })
            .collect::<Option<Vec<_>>>();
        if let Some(nodes) = nodes {
            let opened = self
                .opened
                .filter(|_| self.token == token)
                .unwrap_or_else(Instant::now);
            self.clear();
            self.token = token;
            self.width = width;
            self.height = height;
            self.nodes = nodes;
            self.opened = Some(opened);
        }
    }

    pub fn key(&self, key: &str) -> Option<String> {
        if !self.visible() || self.closing.is_some() {
            return None;
        }
        match key {
            "escape" => Some(format!("form:{}|cancel|0", self.token)),
            "enter" => self
                .nodes
                .iter()
                .find(|node| node.kind == 2 && node.enabled)
                .map(|node| format!("form:{}|{}|1", self.token, node.id)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(token: u64, body: &str) -> String {
        format!(
            "{token}|{}",
            body.as_bytes()
                .iter()
                .map(|value| format!("{value:02x}"))
                .collect::<String>()
        )
    }

    #[test]
    fn form_rejects_stale_and_invalid_models_and_cannot_submit_disabled_buttons() {
        let mut state = State::default();
        state.receive(&packet(
            5,
            "320\t180\n0\t2\t10\t140\t80\t34\t14\t600\tffffff\t4f4b\t\t0\t0\n",
        ));
        assert!(state.visible());
        assert!(state.key("enter").is_none());
        state.receive(&packet(4, "320\t180\n"));
        assert_eq!(state.nodes.len(), 1);
        state.receive(&packet(6, "NaN\t180\n"));
        assert_eq!(state.token, 5);
        assert_eq!(state.key("escape").as_deref(), Some("form:5|cancel|0"));
        state.receive("5|");
        assert!(state.closing.is_some());
        assert!(state.key("enter").is_none());
        state.closing = Some(Instant::now() - std::time::Duration::from_secs(1));
        state.take_retired();
        assert!(!state.visible());
    }
}

impl Welcome {
    pub fn form_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(opened) = self.form.opened else {
            return div();
        };
        let progress = if let Some(closing) = self.form.closing {
            1. - (closing.elapsed().as_secs_f32() / 0.2).min(1.)
        } else {
            (opened.elapsed().as_secs_f32() / 0.2).min(1.)
        };
        if progress < 1. {
            window.request_animation_frame();
        }
        let token = self.form.token;
        let mut body = div()
            .relative()
            .w(px(self.form.width))
            .h(px(self.form.height))
            .font_family("Open Sans")
            .bg(rgb(self.color(0x17212d)))
            .rounded(px(8.))
            .overflow_hidden()
            .occlude()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            );
        for node in &self.form.nodes {
            let id = node.id;
            let value = !node.checked;
            let mut element = div()
                .absolute()
                .left(px(node.x))
                .top(px(node.y))
                .w(px(node.width))
                .h(px(node.height))
                .text_size(px(node.font))
                .text_color(rgb(node.color))
                .font_weight(if node.weight >= 600 {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                });
            if node.kind == 3 {
                if let Some(image) = &node.image {
                    element = element.child(img(image.clone()).size_full());
                }
            } else if node.kind == 2 {
                element = element
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(node.text.clone());
            } else {
                element = element
                    .line_height(px(node.font + 6.))
                    .child(node.text.clone());
            }
            if node.kind == 2 || node.kind == 3 {
                let mut control = element.id(("form-control", id));
                if node.enabled && self.form.closing.is_none() {
                    control =
                        control
                            .cursor_pointer()
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.login
                                    .command(&format!("form:{token}|{id}|{}", u8::from(value)));
                                cx.stop_propagation();
                                cx.notify();
                            }));
                } else {
                    control = control.opacity(0.5);
                }
                if node.kind == 2 {
                    control = self.ripple_row(format!("form:{token}:{id}"), control, cx);
                }
                body = body.child(control);
            } else {
                body = body.child(element);
            }
        }
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("form-dismiss")
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba(0x00000066))
                    .opacity(progress)
                    .occlude()
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.login.command(&format!("form:{token}|cancel|0"));
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(div().opacity(progress).child(body))
    }
}
