use crate::{Welcome, backend::SendUpdate, history::Message, ui::metrics as st};
use gpui::{
    Bounds, Context, Div, Pixels, Point, Size, TextRun, Window, div, font, point, prelude::*, px,
    rgb, size,
};
use std::{cell::Cell, rc::Rc, time::Instant};

pub struct Flight {
    nonce: u64,
    peer: u64,
    ids: Vec<i64>,
    text: String,
    original: String,
    eligible: bool,
    source: Point<Pixels>,
    source_size: Size<Pixels>,
    source_width: f32,
    submitted: Instant,
    started: Cell<Option<Instant>>,
    residual: Cell<Option<Point<Pixels>>>,
    pub target: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub ready: bool,
    accepted: bool,
}

pub fn rise(progress: f32) -> f32 {
    let x = f64::from(progress);
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let curve = |t: f64, a: f64, b: f64| {
        (((1. - 3. * b + 3. * a) * t + (3. * b - 6. * a)) * t + 3. * a) * t
    };
    let mut start = 0.;
    let mut end = 1.;
    let mut t = x;
    for _ in 0..40 {
        t = (start + end) / 2.;
        let estimate = curve(t, 0.25, 0.25);
        if (x - estimate).abs() < 0.00001 {
            break;
        }
        if estimate < x {
            start = t;
        } else {
            end = t;
        }
    }
    curve(t, 0.1, 1.) as f32
}

impl Flight {
    pub fn matches(&self, id: i64) -> bool {
        self.ready && self.ids.contains(&id)
    }
    pub fn progress(&self) -> f32 {
        self.started
            .get()
            .map(|t| (t.elapsed().as_secs_f32() / 0.28).min(1.))
            .unwrap_or(0.)
    }
    fn finished(&self) -> bool {
        self.started
            .get()
            .map(|t| {
                t.elapsed().as_secs_f32() >= 0.28 || self.submitted.elapsed().as_secs_f32() >= 1.
            })
            .unwrap_or(self.submitted.elapsed().as_secs_f32() >= 0.72)
    }
}

impl Welcome {
    pub fn submit_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.login.can_send
            || self.login.selected_chat.is_none()
            || self.login.compose.trim().is_empty()
        {
            return;
        }
        let text = self.login.compose.clone();
        let encoded = text
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        self.send_nonce = self.send_nonce.wrapping_add(1);
        let nonce = self.send_nonce;
        let reply = self
            .login
            .reply
            .as_ref()
            .filter(|reply| Some(reply.peer) == self.login.selected_chat)
            .cloned();
        let command = match &reply {
            Some(reply) => format!("send2:{nonce}|{encoded}|{}", reply.id),
            None => format!("send2:{nonce}|{encoded}"),
        };
        if !self
            .login
            .native
            .as_mut()
            .is_some_and(|backend| backend.send(&command).is_ok())
        {
            self.login.error = Some("Could not queue the message. The text was kept.");
            return;
        }
        let run = TextRun {
            len: text.len(),
            font: font("Open Sans"),
            color: rgb(self.color(0xf5f5f5)).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let field_height = self.compose_field_height(window);
        let source_width = self.compose_width(window);
        let source_layout = super::text::Layout::new(
            text.trim(),
            source_width,
            st::FONT_SIZE,
            self.color(0xf5f5f8),
            super::text::LINE_HEIGHT,
            window,
        );
        let prefix = text
            .chars()
            .take_while(|c| c.is_whitespace())
            .collect::<String>();
        let prefix_lines = prefix.chars().filter(|c| *c == '\n').count() as f32;
        let prefix = prefix.rsplit('\n').next().unwrap_or("").to_owned();
        let prefix_width = if prefix.is_empty() {
            0.
        } else {
            let prefix_run = TextRun {
                len: prefix.len(),
                ..run.clone()
            };
            f32::from(
                window
                    .text_system()
                    .shape_line(prefix.into(), px(st::FONT_SIZE), &[prefix_run], None)
                    .width(),
            )
        };
        self.sending.push(Flight {
            nonce,
            peer: self.login.selected_chat.unwrap(),
            ids: Vec::new(),
            eligible: source_layout.height + 10. <= st::FIELD_MAX_HEIGHT,
            source_size: size(px(source_layout.width), px(source_layout.height)),
            source_width,
            original: text.clone(),
            text: text.trim().to_owned(),
            source: point(
                px(self.content_left() + st::SEND_RIGHT + st::BUTTON_WIDTH + prefix_width),
                window.viewport_size().height - px(field_height + st::SEND_PADDING)
                    + px(5. + prefix_lines * super::text::LINE_HEIGHT),
            ),
            submitted: Instant::now(),
            started: Cell::new(None),
            residual: Cell::new(None),
            target: Rc::new(Cell::new(None)),
            ready: false,
            accepted: false,
        });
        self.login.compose.clear();
        if let Some(reply) = reply {
            self.login.pending_replies.insert(nonce, reply);
            self.login.reply = None;
        }
        self.caret_since = Instant::now();
        self.caret_lit = true;
        cx.notify();
    }

    pub fn synchronize_sending(&mut self) {
        self.login.media_reveals.retain(|r| !r.expired());
        for update in std::mem::take(&mut self.login.send_updates) {
            match update {
                SendUpdate::Accepted {
                    nonce,
                    peer,
                    id,
                    animate,
                } => {
                    self.login.pending_replies.remove(&nonce);
                    if let Some(flight) = self
                        .sending
                        .iter_mut()
                        .find(|f| f.nonce == nonce && f.peer == peer)
                    {
                        flight.ids.push(id);
                        flight.accepted = true;
                        flight.ready = animate && flight.eligible;
                    }
                    self.sending
                        .retain(|f| f.nonce != nonce || (animate && f.eligible));
                }
                SendUpdate::Mapped { nonce, id } => {
                    if let Some(flight) = self.sending.iter_mut().find(|f| f.nonce == nonce) {
                        flight.ids.push(id);
                    }
                }
                SendUpdate::Rejected { nonce, restore } => {
                    if let Some(reply) = self.login.pending_replies.remove(&nonce) {
                        if restore
                            && self.login.reply.is_none()
                            && self.login.selected_chat == Some(reply.peer)
                        {
                            self.login.reply = Some(reply);
                        }
                    }
                    if restore {
                        if let Some(flight) = self.sending.iter().find(|f| f.nonce == nonce) {
                            self.login.restore_text(flight.peer, &flight.original);
                        }
                    }
                    if restore {
                        self.sending.retain(|f| f.nonce != nonce);
                    }
                }
            }
        }
        if self.login.native.is_none() {
            for flight in self.sending.iter().filter(|f| !f.accepted) {
                self.login.restore_text(flight.peer, &flight.original);
            }
            self.sending.clear();
        } else {
            self.sending
                .retain(|flight| !flight.accepted || !flight.finished());
        }
    }

    pub fn sending_bubble_chrome(
        &self,
        outgoing: bool,
        attached_top: bool,
        attached_bottom: bool,
        opacity: f32,
    ) -> Div {
        div()
            .absolute()
            .inset_0()
            .rounded(px(st::BUBBLE_RADIUS))
            .opacity(opacity)
            .when(outgoing, |s| {
                s.rounded_br(px(if attached_bottom { 6. } else { 0. }))
                    .rounded_tr(px(if attached_top { 6. } else { 16. }))
            })
            .when(!outgoing, |s| {
                s.rounded_bl(px(if attached_bottom { 6. } else { 0. }))
                    .rounded_tl(px(if attached_top { 6. } else { 16. }))
            })
            .bg(rgb(self.color(if outgoing { 0x2b5278 } else { 0x182533 })))
            .when(!attached_bottom, |root| {
                root.child(
                    (if outgoing {
                        self.icons.tail_out.clone()
                    } else {
                        self.icons.tail_in.clone()
                    })
                    .render()
                    .absolute()
                    .bottom_0()
                    .when(outgoing, |s| s.right(px(-6.)))
                    .when(!outgoing, |s| s.left(px(-6.))),
                )
            })
    }

    pub fn sending_overlay(&self, window: &mut Window) -> Div {
        let mut layer = div().absolute().inset_0();
        let waiting = self
            .sending
            .iter()
            .rev()
            .find(|f| {
                Some(f.peer) == self.login.selected_chat
                    && f.eligible
                    && f.started.get().is_none()
                    && !f.finished()
            })
            .map(|f| f.nonce);
        for flight in self
            .sending
            .iter()
            .filter(|f| Some(f.peer) == self.login.selected_chat && !f.finished())
        {
            window.request_animation_frame();
            let message = self
                .login
                .messages
                .iter()
                .find(|message| flight.matches(message.id));
            let Some((message, bounds)) = message.zip(flight.target.get()) else {
                if self.login.compose.is_empty() && waiting == Some(flight.nonce) {
                    layer = layer.child(
                        div()
                            .absolute()
                            .left(flight.source.x)
                            .top(flight.source.y - px(crate::caption::HEIGHT as f32))
                            .child(
                                super::text::Layout::new(
                                    &flight.text,
                                    flight.source_width,
                                    st::FONT_SIZE,
                                    self.color(0xf5f5f8),
                                    super::text::LINE_HEIGHT,
                                    window,
                                )
                                .render(super::text::LINE_HEIGHT),
                            ),
                    );
                }
                continue;
            };
            if flight.started.get().is_none() {
                flight.started.set(Some(Instant::now()));
            }
            let target = point(
                bounds.origin.x,
                bounds.origin.y.min(
                    window.viewport_size().height
                        - px(st::FIELD_HEIGHT + 2. * st::SEND_PADDING + st::HISTORY_BOTTOM + 2.)
                        - bounds.size.height,
                ),
            );
            let target_layout = super::text::Layout::new(
                &message.text,
                f32::from(bounds.size.width) - 22.,
                st::FONT_SIZE,
                self.color(0xf5f5f6),
                super::text::LINE_HEIGHT,
                window,
            );
            let morph = f32::from(flight.source_size.height) > super::text::LINE_HEIGHT
                || target_layout.height > super::text::LINE_HEIGHT;
            let reply_height = message
                .reply
                .as_ref()
                .map(|reply| reply.height)
                .unwrap_or(0.);
            let source_top = reply_height
                + if morph {
                    8. + target_layout.height - f32::from(flight.source_size.height)
                } else {
                    8.
                };
            let residual = flight.residual.get().unwrap_or_else(|| {
                let delta = flight.source - target - point(px(11.), px(source_top));
                flight.residual.set(Some(delta));
                delta
            });
            let progress = flight.progress();
            let slide = (progress * 0.28 / 0.16).min(1.);
            let x = (f32::from(residual.x) * (1. - slide).powi(5)).round();
            let y = (f32::from(residual.y) * (1. - rise(progress))).round();
            let mix = (progress * 0.28 / 0.11).min(1.);
            let index = self.login.messages.iter().position(|m| m.id == message.id);
            let bottom = index
                .and_then(|i| self.login.messages.get(i + 1))
                .is_some_and(|next| {
                    super::bubble::attached(message.group.as_ref(), next.group.as_ref())
                });
            let top = self
                .login
                .messages
                .iter()
                .position(|m| m.id == message.id)
                .and_then(|i| i.checked_sub(1))
                .and_then(|i| self.login.messages.get(i))
                .is_some_and(|previous| {
                    super::bubble::attached(previous.group.as_ref(), message.group.as_ref())
                });
            let from_width = if morph {
                f32::from(bounds.size.width) + f32::from(flight.source_size.width)
                    - target_layout.width
            } else {
                f32::from(bounds.size.width)
            };
            let from_height = if morph {
                f32::from(bounds.size.height) + f32::from(flight.source_size.height)
                    - target_layout.height
            } else {
                f32::from(bounds.size.height)
            };
            let box_width = from_width + (f32::from(bounds.size.width) - from_width) * mix;
            let box_height = from_height + (f32::from(bounds.size.height) - from_height) * mix;
            let box_top = f32::from(bounds.size.height) - box_height;
            let ink = div()
                .absolute()
                .left(px(11.))
                .top(px(source_top))
                .opacity(if morph { 1. - mix } else { 1. })
                .child(
                    super::text::Layout::new(
                        &flight.text,
                        flight.source_width,
                        st::FONT_SIZE,
                        self.color(0xf5f5f6),
                        super::text::LINE_HEIGHT,
                        window,
                    )
                    .render(super::text::LINE_HEIGHT),
                );
            layer = layer.child(
                div()
                    .absolute()
                    .left(target.x + px(x))
                    .top(target.y + px(y) - px(crate::caption::HEIGHT as f32))
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(box_top))
                            .w(px(box_width))
                            .h(px(box_height))
                            .child(self.sending_bubble_chrome(message.out, top, bottom, mix)),
                    )
                    .when_some(message.reply.as_ref(), |root, reply| {
                        root.child(
                            div()
                                .absolute()
                                .left(px(11.))
                                .top(px(8.))
                                .opacity(mix)
                                .child(
                                    self.reply_preview(reply, f32::from(bounds.size.width) - 22.),
                                ),
                        )
                    })
                    .child(ink)
                    .when(morph, |root| {
                        root.child(
                            div()
                                .absolute()
                                .left(px(11.))
                                .top(px(8. + reply_height))
                                .opacity(mix)
                                .child(target_layout.render(super::text::LINE_HEIGHT)),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .right(px(9.))
                            .bottom(px(3.))
                            .opacity(mix)
                            .child(self.message_info(message, false, window)),
                    ),
            );
        }
        layer
    }

    pub fn sending_animating(&self) -> bool {
        self.sending.iter().any(|f| !f.finished())
    }

    pub fn waiting_field_text(&self) -> bool {
        self.sending.iter().any(|f| {
            Some(f.peer) == self.login.selected_chat
                && f.eligible
                && f.started.get().is_none()
                && !f.finished()
        })
    }

    pub fn flight_for(&self, message: &Message) -> Option<&Flight> {
        self.sending.iter().find(|flight| {
            Some(flight.peer) == self.login.selected_chat
                && flight.matches(message.id)
                && !flight.finished()
        })
    }
}

pub(crate) struct MediaReveal {
    peer: u64,
    document: u64,
    id: i64,
    before: std::collections::BTreeSet<i64>,
    requested: Instant,
    started: Cell<Option<Instant>>,
    height: Rc<Cell<f32>>,
}
impl MediaReveal {
    pub(crate) fn decode(data: &str, messages: &[Message]) -> Option<Self> {
        let fields = data.split('|').collect::<Vec<_>>();
        if fields.len() != 3 {
            return None;
        }
        let peer = fields[0].parse().ok()?;
        let id = fields[1].parse().ok()?;
        let document = fields[2].parse::<u64>().ok()?;
        if document == 0 {
            return None;
        }
        Some(Self {
            peer,
            document,
            id,
            before: messages.iter().map(|m| m.id).collect(),
            requested: Instant::now(),
            started: Cell::new(None),
            height: Rc::new(Cell::new(0.)),
        })
    }
    pub(crate) fn expired(&self) -> bool {
        self.started
            .get()
            .is_some_and(|t| t.elapsed().as_secs_f32() >= 0.15)
            || self.requested.elapsed().as_secs_f32() > 3.
    }
}
pub(crate) fn media_reveal_progress(elapsed: f32) -> f32 {
    let t = (elapsed / 0.15).clamp(0., 1.);
    1. - (1. - t).powi(5)
}
impl Welcome {
    pub(crate) fn reveal_media(
        &self,
        message: &Message,
        body: impl IntoElement,
        window: &mut Window,
    ) -> Div {
        let reveal = self.login.media_reveals.iter().rev().find(|r| {
            Some(r.peer) == self.login.selected_chat
                && r.document == message.media_document
                && message.out
                && (message.id == r.id || !r.before.contains(&message.id))
                && !r.expired()
        });
        let Some(reveal) = reveal else {
            return div().flex_shrink_0().child(body);
        };
        let height = reveal.height.clone();
        let elapsed = reveal
            .started
            .get()
            .map(|t| t.elapsed().as_secs_f32())
            .unwrap_or(0.);
        let progress = media_reveal_progress(elapsed);
        let scroll = self.history_scroll.clone();
        let follow = !self.navigating_history();
        window.on_next_frame(move |w, _| {
            if follow {
                scroll.scroll_to_bottom();
            }
            w.refresh();
        });

        if reveal.height.get() > 0. && reveal.started.get().is_none() {
            reveal.started.set(Some(Instant::now()));
        }
        div()
            .relative()
            .flex_shrink_0()
            .h(px((height.get() * progress).max(0.)))
            .overflow_hidden()
            .child(
                div().relative().flex_shrink_0().child(body).child(
                    gpui::canvas(
                        move |bounds, _, _| {
                            height.set(f32::from(bounds.size.height));
                        },
                        |_, _, _, _| (),
                    )
                    .absolute()
                    .inset_0(),
                ),
            )
    }
}
#[cfg(test)]
mod media_tests {
    #[test]
    fn media_reveal_matches_source_quintic_duration() {
        assert_eq!(super::media_reveal_progress(0.), 0.);
        assert!((super::media_reveal_progress(0.075) - 0.96875).abs() < 0.00001);
        assert_eq!(super::media_reveal_progress(0.15), 1.);
        assert!(super::MediaReveal::decode("1|2|0", &[]).is_none());
    }
}
