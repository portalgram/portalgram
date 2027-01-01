use crate::Welcome;
use gpui::{Bounds, Pixels, div, prelude::*, px, rgba};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Navigation {
    peer: Option<u64>,
    revision: u64,
    pub pending: Option<(i64, Instant)>,
    pub detached: bool,
    flight: Option<(f32, f32, Instant)>,
    highlight: Option<(i64, Instant)>,
    bounds: Rc<RefCell<BTreeMap<i64, Bounds<Pixels>>>>,
}

fn centered(offset: f32, item_center: f32, viewport_center: f32, maximum: f32) -> f32 {
    (offset + viewport_center - item_center).clamp(-maximum, 0.)
}

impl Welcome {
    pub(crate) fn open_search_message(&mut self, chat: crate::chats::Chat, id: i64) {
        self.login.open_chat(chat);
        self.navigation = Navigation {
            peer: self.login.selected_chat,
            ..Default::default()
        };
        self.jump_to_reply(id);
    }

    pub(crate) fn jump_to_reply(&mut self, id: i64) {
        if id <= 0 {
            return;
        }
        self.navigation.pending = Some((id, Instant::now()));
        self.navigation.flight = None;
        self.navigation.highlight = None;
        if !self.login.messages.iter().any(|message| message.id == id) {
            self.navigation.detached = true;
            self.navigation.bounds.borrow_mut().remove(&id);
            self.login.command(&format!("history:around:{id}"));
        }
    }

    pub(crate) fn animate_history_navigation(&mut self, window: &mut gpui::Window) {
        if self.navigation.peer != self.login.selected_chat {
            self.navigation = Navigation {
                peer: self.login.selected_chat,
                ..Navigation::default()
            };
        }
        if self.navigation.revision != self.login.revision {
            let ids = self
                .login
                .messages
                .iter()
                .map(|message| message.id)
                .collect::<std::collections::BTreeSet<_>>();
            self.navigation
                .bounds
                .borrow_mut()
                .retain(|id, _| ids.contains(id));
            self.navigation.revision = self.login.revision;
        }
        if let Some((id, started)) = self.navigation.pending {
            if started.elapsed() > Duration::from_secs(15) {
                self.navigation.pending = None;
            } else {
                let area = self.history_scroll.bounds();
                let item = self
                    .navigation
                    .bounds
                    .borrow()
                    .get(&id)
                    .copied()
                    .filter(|_| self.login.messages.iter().any(|message| message.id == id));
                if let Some(item) = item.filter(|_| area.size.height > px(0.)) {
                    let offset = f32::from(self.history_scroll.offset().y);
                    let to = centered(
                        offset,
                        f32::from(item.center().y),
                        f32::from(area.center().y),
                        f32::from(self.history_scroll.max_offset().y),
                    );
                    let from = offset.clamp(
                        to - f32::from(area.size.height),
                        to + f32::from(area.size.height),
                    );
                    self.navigation.flight = Some((from, to, Instant::now()));
                    self.navigation.pending = None;
                    self.navigation.highlight = Some((id, Instant::now()));
                }
                window.request_animation_frame();
            }
        }
        if let Some((from, to, started)) = self.navigation.flight {
            let t = (started.elapsed().as_secs_f32() / 0.2).min(1.);
            let ease = (1. - (t * std::f32::consts::PI).cos()) / 2.;
            self.history_scroll
                .set_offset(gpui::point(px(0.), px(from + (to - from) * ease)));
            if t >= 1. {
                self.navigation.flight = None;
            } else {
                window.request_animation_frame();
            }
        }
        if self
            .navigation
            .highlight
            .is_some_and(|(_, start)| start.elapsed().as_secs_f32() < 3.5)
        {
            window.request_animation_frame();
        }
    }

    pub(crate) fn navigating_history(&self) -> bool {
        self.navigation.pending.is_some() || self.navigation.flight.is_some()
    }

    pub(crate) fn cancel_history_navigation(&mut self) {
        self.navigation.flight = None;
        self.navigation.pending = None;
    }

    pub(crate) fn message_anchor<T: gpui::Styled + gpui::ParentElement + FluentBuilder>(
        &self,
        ids: Vec<i64>,
        row: T,
    ) -> T {
        let alpha = self
            .navigation
            .highlight
            .filter(|(id, _)| ids.contains(id))
            .map(|(_, start)| {
                let t = start.elapsed().as_secs_f32();
                if t < 0.5 {
                    t / 0.5
                } else {
                    ((3.5 - t) / 3.).clamp(0., 1.)
                }
            })
            .unwrap_or(0.);
        let bounds = self.navigation.bounds.clone();
        row.relative()
            .when(alpha > 0., |row| {
                row.child(div().absolute().inset_0().bg(rgba(
                    (self.color(0x358cd4) << 8) | (alpha * 76.).round() as u32,
                )))
            })
            .child(
                gpui::canvas(
                    move |area, _, _| {
                        for id in &ids {
                            bounds.borrow_mut().insert(*id, area);
                        }
                    },
                    |_, _, _, _| (),
                )
                .absolute()
                .inset_0(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::centered;
    #[test]
    fn centers_targets_and_clamps_at_history_edges() {
        assert_eq!(centered(-400., 100., 300., 2000.), -200.);
        assert_eq!(centered(-400., 1000., 300., 2000.), -1100.);
        assert_eq!(centered(-20., 100., 300., 2000.), 0.);
        assert_eq!(centered(-1950., 800., 300., 2000.), -2000.);
    }
}
