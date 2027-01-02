mod view;
use crate::Welcome;
use gpui::{Context, Div, Pixels, Point, RenderImage, Window, div, img, prelude::*, px, rgb};
use std::{sync::Arc, time::Instant};

pub struct Item {
    id: usize,
    text: String,
    icon: Option<Arc<RenderImage>>,
    hover_icon: Option<Arc<RenderImage>>,
    separator: bool,
    enabled: bool,
    attention: bool,
    submenu: bool,
    parent: i32,
    height: f32,
    width: f32,
    text_left: f32,
    text_top: f32,
    icon_left: f32,
    icon_top: f32,
    font: f32,
    line_height: f32,
    arrow_skip: f32,
    colors: Option<[u32; 5]>,
    icon_width: f32,
    icon_height: f32,
    arrow_width: f32,
    arrow_height: f32,
    padding_top: f32,
    padding_bottom: f32,
}

fn in_aim_triangle(
    point: Point<Pixels>,
    apex: Point<Pixels>,
    edge: f32,
    top: f32,
    bottom: f32,
) -> bool {
    let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        (a.0 - c.0) * (b.1 - c.1) - (b.0 - c.0) * (a.1 - c.1)
    };
    let point = (f32::from(point.x), f32::from(point.y));
    let apex = (f32::from(apex.x), f32::from(apex.y));
    if (apex.0 - edge).abs() < 0.01 {
        return false;
    }
    let values = [
        cross(point, apex, (edge, top)),
        cross(point, (edge, top), (edge, bottom)),
        cross(point, (edge, bottom), apex),
    ];
    !values.iter().any(|value| *value < 0.) || !values.iter().any(|value| *value > 0.)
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
    fn notification_actions_keep_their_own_namespace() {
        let mut state = State {
            generation: 8,
            shown: true,
            action_prefix: "notification:menu_action".into(),
            ..Default::default()
        };
        state.receive(&packet(8, "3\t536f756e64\t\t0\t1\t0\t0\n"));
        state.key("down");
        assert_eq!(
            state.key("enter").as_deref(),
            Some("notification:menu_action:8|3")
        );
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
        assert!(!state.shown);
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
        assert!(!state.shown);
    }

    #[test]
    fn keyboard_enters_a_submenu_and_returns_to_its_parent() {
        let mut state = State {
            generation: 9,
            shown: true,
            ..Default::default()
        };
        state.receive(&packet(
            9,
            "0\t41\t\t0\t1\t1\t0\t-1\t32\n1\t42\t\t0\t1\t0\t0\t0\t32\n",
        ));
        state.key("down");
        state.key("right");
        assert_eq!(state.path, vec![0]);
        state.key("down");
        assert_eq!(state.selected, Some(1));
        state.key("left");
        assert!(state.path.is_empty());
        assert_eq!(state.selected, Some(0));
    }

    #[test]
    fn keyboard_cancels_pending_aim_and_escape_closes_only_the_child() {
        let mut state = State {
            generation: 9,
            shown: true,
            ..Default::default()
        };
        state.receive(&packet(
            9,
            "0\t41\t\t0\t1\t1\t0\t-1\t32\n1\t42\t\t0\t1\t0\t0\t0\t32\n",
        ));
        assert_eq!(state.key("enter"), None);
        assert!(state.shown);
        state.key("down");
        state.key("right");
        let pending = state.aim_epoch;
        state.key("escape");
        assert!(state.aim_epoch != pending);
        assert!(state.shown);
        assert!(state.path.is_empty());
        assert_eq!(state.selected, Some(0));
        state.key("escape");
        assert!(!state.shown);
    }

    #[test]
    fn diagonal_motion_towards_either_submenu_stays_inside_the_aim_corridor() {
        let point = |x, y| gpui::point(px(x), px(y));
        assert!(super::in_aim_triangle(
            point(170., 40.),
            point(130., 20.),
            200.,
            0.,
            240.
        ));
        assert!(!super::in_aim_triangle(
            point(140., 260.),
            point(130., 20.),
            200.,
            0.,
            240.
        ));
        assert!(super::in_aim_triangle(
            point(210., 40.),
            point(250., 20.),
            200.,
            0.,
            240.
        ));
        assert!(!super::in_aim_triangle(
            point(220., 40.),
            point(200., 20.),
            200.,
            0.,
            240.
        ));
    }
}

#[derive(Default)]
pub struct State {
    action_prefix: String,
    generation: u64,
    origin: Point<Pixels>,
    items: Vec<Item>,
    shown: bool,
    closing: Option<Instant>,
    started: Option<Instant>,
    retired: Vec<Arc<RenderImage>>,
    selected: Option<usize>,
    path: Vec<usize>,
    sub_started: std::collections::BTreeMap<usize, Instant>,
    panel_bounds:
        std::rc::Rc<std::cell::RefCell<std::collections::BTreeMap<i32, gpui::Bounds<Pixels>>>>,
    apex: std::collections::BTreeMap<usize, Point<Pixels>>,
    aim_epoch: u64,
}

impl State {
    fn action_command(&self, id: usize) -> String {
        format!(
            "{}:{}|{id}",
            if self.action_prefix.is_empty() {
                "context_action"
            } else {
                &self.action_prefix
            },
            self.generation
        )
    }
    fn pointer_hover(
        &mut self,
        id: usize,
        parent: i32,
        submenu: bool,
        position: Point<Pixels>,
    ) -> Option<u64> {
        let level = if parent < 0 {
            0
        } else {
            self.path.iter().position(|value| *value as i32 == parent)? + 1
        };
        let aiming = self
            .path
            .get(level)
            .copied()
            .filter(|owner| *owner != id)
            .is_some_and(|owner| {
                let bounds = self.panel_bounds.borrow();
                let Some(child) = bounds.get(&(owner as i32)) else {
                    return false;
                };
                let Some(mine) = bounds.get(&parent) else {
                    return false;
                };
                let Some(apex) = self.apex.get(&owner).copied() else {
                    return false;
                };
                let right = child.center().x >= mine.center().x;
                let edge = f32::from(if right { child.left() } else { child.right() });
                let beyond = if right {
                    f32::from(position.x) >= edge
                } else {
                    f32::from(position.x) <= edge
                };
                if beyond && !mine.contains(&position) {
                    return position.y >= child.top() && position.y <= child.bottom();
                }
                in_aim_triangle(
                    position,
                    apex,
                    edge,
                    f32::from(child.top()),
                    f32::from(child.bottom()),
                )
            });
        self.aim_epoch = self.aim_epoch.wrapping_add(1);
        if aiming {
            return Some(self.aim_epoch);
        }
        self.hover(id, parent, submenu);
        if self.path.get(level) == Some(&id) {
            self.apex.insert(id, position);
        }
        None
    }
    fn hover(&mut self, id: usize, parent: i32, submenu: bool) {
        self.selected = Some(id);
        let level = if parent < 0 {
            0
        } else {
            let Some(level) = self.path.iter().position(|value| *value as i32 == parent) else {
                return;
            };
            level + 1
        };
        if self.path.get(level) == Some(&id) {
            return;
        }
        self.path.truncate(level);
        if submenu {
            self.path.push(id);
            self.sub_started.insert(id, Instant::now());
        }
    }
    pub fn close(&mut self) {
        if !self.shown {
            return;
        }
        self.shown = false;
        self.aim_epoch = self.aim_epoch.wrapping_add(1);
        self.selected = None;
        self.closing = Some(Instant::now());
    }

    fn clear_items(&mut self) {
        for item in self.items.drain(..) {
            if let Some(icon) = item.icon {
                self.retired.push(icon);
            }
            if let Some(icon) = item.hover_icon {
                self.retired.push(icon);
            }
        }
    }

    pub fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        if self
            .closing
            .is_some_and(|time| time.elapsed().as_secs_f32() >= crate::ui::panel::HIDE_MS / 1000.)
        {
            self.clear_items();
            self.path.clear();
            self.closing = None;
        }
        std::mem::take(&mut self.retired)
    }

    pub fn visible(&self) -> bool {
        (self.shown || self.closing.is_some()) && !self.items.is_empty()
    }

    pub fn key(&mut self, key: &str) -> Option<String> {
        if !self.shown {
            return None;
        }
        self.aim_epoch = self.aim_epoch.wrapping_add(1);
        if key == "escape" {
            if let Some(parent) = self.path.pop() {
                self.selected = Some(parent);
            } else {
                self.close();
            }
            return None;
        }
        if key == "left" {
            if let Some(parent) = self.path.pop() {
                self.selected = Some(parent);
            }
            return None;
        }
        let enabled = self
            .items
            .iter()
            .filter(|item| {
                item.enabled
                    && !item.separator
                    && item.parent == self.path.last().map(|id| *id as i32).unwrap_or(-1)
            })
            .map(|item| item.id)
            .collect::<Vec<_>>();
        if enabled.is_empty() {
            return None;
        }
        if key == "right" {
            if let Some(item) = self
                .selected
                .and_then(|id| self.items.iter().find(|item| item.id == id))
                .filter(|item| item.submenu)
            {
                let (id, parent) = (item.id, item.parent);
                self.hover(id, parent, true);
                self.selected = None;
            }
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
            "enter" | "space" | " " => {
                let selected = self.selected.filter(|id| enabled.contains(id))?;
                if let Some(item) = self
                    .items
                    .iter()
                    .find(|item| item.id == selected && item.submenu)
                {
                    let parent = item.parent;
                    self.hover(selected, parent, true);
                    self.selected = None;
                    return None;
                }
                let command = self.action_command(selected);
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
                let submenu = fields.next()? == "1";
                let attention = fields.next()? == "1";
                let parent = fields
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(-1);
                let height = fields
                    .next()
                    .and_then(|value| value.parse::<f32>().ok())
                    .filter(|value| value.is_finite() && (1. ..=200.).contains(value))
                    .unwrap_or(if separator { 8. } else { 32. });
                let mut metric = |fallback: f32| {
                    fields
                        .next()
                        .and_then(|value| value.parse::<f32>().ok())
                        .filter(|value| value.is_finite() && (0. ..=4096.).contains(value))
                        .unwrap_or(fallback)
                };
                let width = metric(0.);
                let text_left = metric(54.);
                let text_top = metric(8.);
                let icon_left = metric(15.);
                let icon_top = metric(5.);
                let font = metric(13.).clamp(8., 40.);
                let line_height = metric(18.).clamp(8., 80.);
                let arrow_skip = metric(6.);
                let colors = (0..5)
                    .map(|_| {
                        fields
                            .next()
                            .and_then(|value| u32::from_str_radix(value, 16).ok())
                    })
                    .collect::<Option<Vec<_>>>()
                    .and_then(|values| values.try_into().ok());
                let mut metric = |fallback: f32| {
                    fields
                        .next()
                        .and_then(|value| value.parse::<f32>().ok())
                        .filter(|value| value.is_finite() && (0. ..=4096.).contains(value))
                        .unwrap_or(fallback)
                };
                let icon_width = metric(24.);
                let icon_height = metric(24.);
                let arrow_width = metric(24.);
                let arrow_height = metric(24.);
                let padding_top = metric(5.);
                let padding_bottom = metric(5.);
                let hover_icon = fields.next().and_then(crate::ui::icons::decode);
                Some(Item {
                    id,
                    text,
                    icon,
                    hover_icon,
                    separator,
                    enabled,
                    attention,
                    submenu,
                    parent,
                    height,
                    width,
                    text_left,
                    text_top,
                    icon_left,
                    icon_top,
                    font,
                    line_height,
                    arrow_skip,
                    colors,
                    icon_width,
                    icon_height,
                    arrow_width,
                    arrow_height,
                    padding_top,
                    padding_bottom,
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
