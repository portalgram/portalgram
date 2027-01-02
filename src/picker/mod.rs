mod editor;
mod layout;
mod model;
pub(crate) mod pack;
mod view;
use crate::{Welcome, emoji, login::Page, ui::metrics as st};
use gpui::{Context, Div, Window, div, point, prelude::*, px};
use model::Snapshot;
use std::{cell::RefCell, collections::BTreeMap, sync::Arc, time::Instant};
#[derive(Clone)]
struct Transition {
    started: Instant,
    old: Box<State>,
    direction: f32,
}
#[derive(Clone, Default)]
pub struct State {
    pack: bool,
    pub shown: bool,
    transition: Option<Transition>,
    changed: Option<Instant>,
    closing: bool,
    from_phase: f32,
    popup_size: (f32, f32),
    popup_alpha: f32,
    pub tab: u8,
    pub query: String,
    pub focused: bool,
    cursor: usize,
    select_all: bool,
    epoch: u64,
    peer: u64,
    requested: Option<String>,
    loaded_request: Option<String>,
    pub snapshot: Option<Snapshot>,
    scroll: gpui::ScrollHandle,
    recent: Vec<u16>,
    preferred: BTreeMap<u16, u16>,
    more_requested: RefCell<Option<(usize, Instant)>>,
    variants: Option<u16>,
    variant_origin: Option<(f32, f32)>,
    pending_variant: Option<(u16, Instant)>,
    assets: BTreeMap<u64, (char, Arc<[u8]>)>,
    asset_requests: std::rc::Rc<RefCell<BTreeMap<u64, Instant>>>,
    animations: RefCell<BTreeMap<(u64, u16), gpui::Entity<crate::profile::animation::Animation>>>,
    players: RefCell<BTreeMap<(u64, u16, u16), gpui::Entity<crate::ui::player::PlayerView>>>,
}
impl State {
    fn accept_asset(&mut self, data: &str) {
        let f = data.split('|').collect::<Vec<_>>();
        if f.len() != 4 || f[0].parse::<u64>().ok() != Some(self.epoch) {
            return;
        }
        let Some(id) = f[1].parse::<u64>().ok() else {
            return;
        };
        if !self.snapshot.as_ref().is_some_and(|s| {
            s.sections
                .iter()
                .any(|set| set.items.iter().any(|item| item.id == id))
        }) {
            return;
        }
        let Some(kind) = f[2]
            .chars()
            .next()
            .filter(|k| matches!(k, 'j' | 'p' | 'f' | 'v' | 'e'))
        else {
            return;
        };
        let limit = if kind == 'f' { 8192 } else { 16 * 1024 * 1024 };
        let Some(bytes) = crate::codec::unhex_limited(f[3], limit) else {
            return;
        };
        while self.assets.len() >= 48
            || self.assets.values().map(|(_, b)| b.len()).sum::<usize>() + bytes.len()
                > 32 * 1024 * 1024
        {
            let Some((&old, _)) = self.assets.first_key_value() else {
                break;
            };
            self.assets.remove(&old);
            self.animations.borrow_mut().retain(|(id, _), _| *id != old);
            self.players.borrow_mut().retain(|(id, _, _), _| *id != old);
        }
        self.animations
            .borrow_mut()
            .retain(|(key, _), _| *key != id);
        self.players
            .borrow_mut()
            .retain(|(key, _, _), _| *key != id);
        self.asset_requests.borrow_mut().remove(&id);
        self.assets.insert(id, (kind, Arc::from(bytes)));
    }
    fn label(&self, key: &str, fallback: &str) -> String {
        self.snapshot
            .as_ref()
            .and_then(|s| s.labels.get(key))
            .cloned()
            .unwrap_or_else(|| fallback.into())
    }
    pub fn visible(&self) -> bool {
        self.shown
            || self.closing
                && self
                    .changed
                    .is_some_and(|t| t.elapsed().as_secs_f32() < 0.2)
    }
    fn phase(&self) -> f32 {
        let p = self
            .changed
            .map(|t| (t.elapsed().as_secs_f32() / 0.2).min(1.))
            .unwrap_or(1.);
        let p = 1. - (1. - p).powi(3);
        let target = if self.shown { 1. } else { 0. };
        self.from_phase + (target - self.from_phase) * p
    }
    fn popup_frame(&self) -> (f32, f32, f32) {
        let elapsed = self
            .changed
            .map(|t| t.elapsed().as_secs_f32())
            .unwrap_or(0.2);
        if self.shown && self.from_phase == 0. {
            let (width, height, alpha, _) = crate::ui::panel::frame(elapsed);
            return (width, height, alpha);
        }
        let p = (elapsed / 0.2).clamp(0., 1.);
        if self.shown {
            (
                self.popup_size.0 + (1. - self.popup_size.0) * p,
                self.popup_size.1 + (1. - self.popup_size.1) * p,
                self.popup_alpha + (1. - self.popup_alpha) * p,
            )
        } else {
            (
                self.popup_size.0,
                self.popup_size.1,
                self.popup_alpha * (1. - p),
            )
        }
    }
    fn close(&mut self) {
        let (width, height, alpha) = self.popup_frame();
        self.popup_size = (width, height);
        self.popup_alpha = alpha;
        self.from_phase = self.phase();
        self.shown = false;
        self.closing = true;
        self.changed = Some(Instant::now());
        self.focused = false;
        self.variants = None;
        self.pending_variant = None;
    }
}
fn hex(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
impl Welcome {
    pub(crate) fn picker_release(&mut self) {
        self.picker.pending_variant = None;
    }
    pub(crate) fn toggle_picker(&mut self) {
        if self.picker.shown {
            self.picker.close();
        } else {
            let (width, height, alpha) = self.picker.popup_frame();
            self.picker.popup_size = (width, height);
            self.picker.popup_alpha = alpha;
            self.picker.from_phase = self.picker.phase();
            self.picker.shown = true;
            self.picker.closing = false;
            self.picker.changed = Some(Instant::now());
            self.login.search_focused = false;
        }
    }
    pub(crate) fn picker_docked(&self) -> bool {
        self.viewport_width >= self.content_left() + st::SELECTOR_WIDTH + 380.
    }
    pub(crate) fn picker_background_reserved(&self) -> f32 {
        if self.picker.shown && self.picker_docked() {
            st::SELECTOR_WIDTH
        } else {
            0.
        }
    }
    pub(crate) fn picker_reserved(&self) -> f32 {
        if self.picker.visible() && self.picker_docked() {
            st::SELECTOR_WIDTH * self.picker.phase()
        } else {
            0.
        }
    }
    pub(crate) fn sync_picker(&mut self) {
        if self
            .picker
            .transition
            .as_ref()
            .is_some_and(|t| t.started.elapsed().as_secs_f32() >= 0.2)
        {
            self.picker.transition = None;
        }
        if let Some(sent) = self.login.picker_sent.take() {
            if self.login.selected_chat == Some(self.picker.peer)
                && sent
                    .split_once('|')
                    .is_some_and(|(epoch, _)| epoch.parse::<u64>().ok() == Some(self.picker.epoch))
            {
                self.login.reply = None;
            }
        }
        if self.login.page != Page::Chats {
            self.picker = State::default();
            return;
        }
        if !self.picker.shown {
            if self.picker.requested.take().is_some() {
                self.login.command("picker_close");
            }
            if !self.picker.visible() {
                self.picker.players.borrow_mut().clear();
            }
            return;
        }
        let request = format!(
            "{}|{}|{}",
            self.picker.tab,
            hex(&self.picker.query),
            self.login.selected_chat.unwrap_or(0)
        );
        if self.picker.requested.as_ref() != Some(&request) {
            self.picker.peer = self.login.selected_chat.unwrap_or(0);
            self.picker.epoch = self.picker.epoch.wrapping_add(1);
            self.picker.requested = Some(request.clone());
            if self.picker.loaded_request.as_ref() != Some(&request) {
                self.picker.snapshot = None;
                self.picker.scroll.set_offset(point(px(0.), px(0.)));
            }
            *self.picker.more_requested.borrow_mut() = None;
            self.picker.asset_requests.borrow_mut().clear();
            self.login
                .command(&format!("picker:{}|{request}", self.picker.epoch));
        }
        for (asset, data) in std::mem::take(&mut self.login.picker_data) {
            if !asset {
                if let Some(snapshot) = Snapshot::decode(&data)
                    .filter(|s| s.epoch == self.picker.epoch && s.tab == self.picker.tab)
                {
                    self.picker.recent = snapshot
                        .recent
                        .iter()
                        .filter_map(|s| {
                            emoji::catalog()
                                .find(s)
                                .filter(|(_, n)| *n == s.len())
                                .map(|(i, _)| i)
                        })
                        .collect();
                    self.picker.preferred = snapshot
                        .variants
                        .iter()
                        .filter_map(|(base, variant)| {
                            let (base, _) = emoji::catalog().find(base)?;
                            let (variant, _) = emoji::catalog().find(variant)?;
                            emoji::catalog()
                                .variants(base)
                                .contains(&variant)
                                .then_some((base, variant))
                        })
                        .collect();
                    self.picker.loaded_request = self.picker.requested.clone();
                    self.picker.snapshot = Some(snapshot);
                }
            } else {
                self.picker.accept_asset(&data);
            }
        }
    }
    fn picker_label(&self, key: &str, fallback: &str) -> String {
        self.picker.label(key, fallback)
    }
    fn switch_picker_tab(&mut self, tab: u8) {
        if self.picker.tab == tab {
            return;
        }
        self.picker.transition = None;
        let previous = self.picker.clone();
        let direction = if tab > previous.tab { 1. } else { -1. };
        self.picker.tab = tab;
        self.picker.query.clear();
        self.picker.cursor = 0;
        self.picker.select_all = false;
        self.picker.focused = false;
        self.picker.variants = None;
        self.picker.snapshot = None;
        self.picker.scroll = gpui::ScrollHandle::new();
        self.picker.asset_requests = std::rc::Rc::new(RefCell::new(BTreeMap::new()));
        self.picker.transition = Some(Transition {
            started: Instant::now(),
            old: Box::new(previous),
            direction,
        });
    }
    fn picker_choose_emoji(&mut self, index: u16) {
        let Some(entry) = emoji::catalog().entries.get(index as usize) else {
            return;
        };
        let text = entry.text();
        if self.login.compose.len() + text.len() > 16384 {
            return;
        }
        self.login.compose.push_str(&text);
        self.caret_since = Instant::now();
        self.caret_lit = true;
        self.picker.focused = false;
        let variant = self.picker.variants.take().is_some();
        if variant {
            self.picker
                .preferred
                .insert(entry.original.unwrap_or(index), index);
        }
        self.picker.recent.retain(|i| *i != index);
        self.picker.recent.insert(0, index);
        self.picker.recent.truncate(56);
        self.login.command(&format!(
            "picker_{}:{}",
            if variant { "variant" } else { "recent" },
            hex(&text)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_response_releases_only_the_matching_request() {
        let rows = "S\t55\t5061636b\t0\nI\t1\t0\t64\t64\t0\t\n";
        let snapshot = Snapshot::decode(&format!("7|1|0|{}", hex(rows))).unwrap();
        let mut state = State {
            epoch: 7,
            snapshot: Some(snapshot),
            ..Default::default()
        };
        state.asset_requests.borrow_mut().insert(1, Instant::now());
        state.accept_asset("6|1|p|abcd");
        assert!(state.asset_requests.borrow().contains_key(&1));
        state.accept_asset("7|99|p|abcd");
        assert!(state.assets.is_empty());
        state.accept_asset("7|1|p|abcd");
        assert!(!state.asset_requests.borrow().contains_key(&1));
        assert_eq!(state.assets.len(), 1);
    }

    #[test]
    fn reversing_panel_preserves_its_current_phase() {
        let mut state = State::default();
        state.shown = true;
        state.changed = Some(Instant::now() - std::time::Duration::from_millis(70));
        let before = state.phase();
        let frame = state.popup_frame();
        state.close();
        let after = state.popup_frame();
        assert!(
            (frame.0 - after.0).abs() < 0.01
                && (frame.1 - after.1).abs() < 0.01
                && (frame.2 - after.2).abs() < 0.01
        );
        assert!((state.phase() - before).abs() < 0.01);
        assert!(state.visible());
    }
}
