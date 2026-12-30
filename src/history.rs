use crate::{Welcome, chats::unhex};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

pub struct Message {
    pub id: i64,
    pub out: bool,
    pub time: String,
    pub text: String,
    pub spoiler: bool,
    pub round: Option<i64>,
    pub receipt: u8,
    pub round_audio: bool,
    pub round_progress: f32,
    pub round_playing: bool,
    pub round_observed: std::time::Instant,
    pub round_state_changed: std::time::Instant,
    pub status: String,
    pub voice: Option<crate::ui::voice::Voice>,
    pub group: Option<crate::ui::bubble::Group>,
}
pub fn decode(data: &str) -> Option<(u64, Vec<Message>)> {
    let payload = String::from_utf8(unhex(data)?).ok()?;
    let mut lines = payload.lines();
    let peer = lines.next()?.parse().ok()?;
    let messages = lines
        .map(|line| {
            let mut f = line.split('\t');
            Some(Message {
                id: f.next()?.parse().ok()?,
                out: f.next()? == "1",
                time: String::from_utf8(unhex(f.next()?)?).ok()?,
                text: String::from_utf8(unhex(f.next()?)?).ok()?,
                spoiler: f.next().is_some_and(|s| s == "1"),
                voice: if f.next() == Some("1") {
                    Some(crate::ui::voice::Voice {
                        waveform: unhex(f.next()?)?,
                        observed: std::time::Instant::now(),
                        from_progress: 0.,
                        previous_playing: false,
                        transition: std::time::Instant::now(),
                        duration: f.next()?.parse().ok()?,
                        playing: f.next()? == "1",
                        progress: f.next()?.parse::<i64>().ok()?.clamp(0, 1000) as u32,
                    })
                } else {
                    None
                },
                group: if let Some(date) = f.next() {
                    Some(crate::ui::bubble::Group {
                        date: date.parse().ok()?,
                        sender: f.next()?.parse().ok()?,
                        forwarded: f.next()? == "1",
                        eligible: f.next()? == "1",
                        day: f.next()?.parse().ok()?,
                        topic: f.next()?.parse().ok()?,
                    })
                } else {
                    None
                },
                round: if f.next() == Some("1") {
                    Some(f.next()?.parse().ok()?)
                } else {
                    None
                },
                receipt: f.next().and_then(|v| v.parse().ok()).unwrap_or(3),
                status: f
                    .next()
                    .and_then(unhex)
                    .and_then(|s| String::from_utf8(s).ok())
                    .unwrap_or_default(),
                round_audio: f.next() == Some("1"),
                round_progress: f.next().and_then(|v| v.parse().ok()).unwrap_or(0.),
                round_playing: f.next() == Some("1"),
                round_observed: std::time::Instant::now(),
                round_state_changed: std::time::Instant::now(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((peer, messages))
}
impl Welcome {
    pub fn history(&self, window: &mut gpui::Window, cx: &mut Context<Self>) -> Div {
        let title = self
            .login
            .active_chat
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let mut messages = div().w_full().flex_shrink_0().flex().flex_col();
        let saved = self
            .login
            .active_chat
            .as_ref()
            .is_some_and(|c| Some(c.id) == self.login.selected_chat && c.saved);
        for (index, message) in self.login.messages.iter().enumerate() {
            let previous = index
                .checked_sub(1)
                .and_then(|i| self.login.messages.get(i));
            let next = self.login.messages.get(index + 1);
            let attached_top = saved
                && previous.is_some_and(|p| {
                    crate::ui::bubble::attached(p.group.as_ref(), message.group.as_ref())
                });
            let attached_bottom = saved
                && next.is_some_and(|n| {
                    crate::ui::bubble::attached(message.group.as_ref(), n.group.as_ref())
                });
            if let Some(duration) = message.round {
                messages = messages.child(
                    div()
                        .w_full()
                        .flex()
                        .when(message.out, |s| s.justify_end())
                        .mt(px(6.))
                        .mb(px(2.))
                        .flex_shrink_0()
                        .child(self.round(message, duration, window, cx)),
                );
                continue;
            }
            let id = message.id;
            let hidden = message.spoiler && !self.login.revealed.contains(&id);
            let (bubble_width, bubble_height) = crate::ui::bubble::geometry(
                &message.text,
                &message.time,
                (f32::from(window.viewport_size().width) - self.content_left() - 72.).min(430.),
                if message.out {
                    crate::ui::metrics::SEND_STATE_SPACE
                } else {
                    0.
                },
                window,
            );
            let bubble = div()
                .relative()
                .id(("bubble", id as u64))
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                        view.open_message_context(id, event.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.login.revealed.insert(id);
                    cx.notify();
                }))
                .max_w(px(crate::ui::metrics::MESSAGE_MAX_WIDTH))
                .when(message.voice.is_none(), |style| {
                    style.w(px(bubble_width)).h(px(bubble_height))
                })
                .px(px(11.))
                .py(px(8.))
                .child(self.sending_bubble_chrome(message.out, attached_top, attached_bottom, 1.))
                .child(if !hidden && message.voice.is_some() {
                    self.voice(
                        message.id,
                        message.voice.as_ref().unwrap(),
                        &message.status,
                        (f32::from(window.viewport_size().width) - self.content_left() - 72.)
                            .min(416.)
                            - 22.,
                        cx,
                    )
                } else {
                    crate::ui::text::Layout::new(
                        if hidden { "Spoiler" } else { &message.text },
                        bubble_width - 22.,
                        crate::ui::metrics::FONT_SIZE,
                        self.color(if message.out { 0xf5f5f6 } else { 0xf5f5f7 }),
                        crate::ui::text::LINE_HEIGHT,
                        window,
                    )
                    .render(crate::ui::text::LINE_HEIGHT)
                })
                .child(
                    div()
                        .absolute()
                        .right(px(9.))
                        .bottom(px(3.))
                        .child(self.message_info(message, false, window)),
                );
            let flight = self.flight_for(message);
            let reveal = flight
                .map(|f| crate::ui::sending::rise(f.progress()))
                .unwrap_or(1.);
            let bubble = bubble.when_some(flight, |bubble, flight| {
                let target = flight.target.clone();
                bubble.opacity(0.).child(
                    gpui::canvas(
                        move |bounds, _, _| {
                            target.set(Some(bounds));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            });
            messages = messages.child(
                div()
                    .id(message.id as u64)
                    .flex_shrink_0()
                    .mt(px(if attached_top { 0. } else { 6. * reveal }))
                    .mb(px(2. * reveal))
                    .when(flight.is_some(), |row| row.h(px(bubble_height * reveal)))
                    .w_full()
                    .flex()
                    .when(message.out, |s| s.justify_end())
                    .child(bubble),
            );
        }
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .h_full()
            .flex()
            .flex_col()
            .relative()
            .when(self.login.background.is_some(), |root| {
                root.child(
                    gpui::img(self.login.background.as_ref().unwrap().clone())
                        .object_fit(gpui::ObjectFit::Fill)
                        .absolute()
                        .inset_0()
                        .size_full(),
                )
            })
            .child(
                div()
                    .h(px(56.))
                    .flex_shrink_0()
                    .px(px(20.))
                    .flex()
                    .items_center()
                    .bg(rgb(self.color(0x17212b)))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .id("history-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.history_scroll)
                    .on_scroll(cx.listener(|view, _, _, cx| {
                        if !view.login.loading_older
                            && !view.login.messages.is_empty()
                            && f32::from(view.history_scroll.offset().y).abs() < 96.
                        {
                            view.login.loading_older = true;
                            view.login.command("history:older");
                            cx.notify();
                        }
                    }))
                    .px(px(16.))
                    .pt(px(2.))
                    .child(
                        messages.child(
                            div()
                                .w_full()
                                .h(px(crate::ui::metrics::HISTORY_BOTTOM))
                                .flex_shrink_0(),
                        ),
                    ),
            )
            .when(self.login.can_send, |root| {
                root.child(self.composer(window, cx))
            })
            .when(!self.login.can_send && self.login.can_mute, |root| {
                let button = div()
                    .id("channel-notifications")
                    .w_full()
                    .h(px(crate::ui::metrics::BUTTON_HEIGHT))
                    .relative()
                    .cursor_pointer()
                    .flex_shrink_0()
                    .bg(rgb(self.color(0x17212c)))
                    .flex()
                    .items_center()
                    .justify_center();
                root.child(
                    self.ripple_row("channel-notifications".to_owned(), button, cx)
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(self.color(0x6ab3f3)))
                                .child(self.login.mute_label.clone()),
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.login.command("toggle_mute");
                            cx.notify();
                        })),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn history_preserves_direction_and_spoiler_state() {
        let hex = |text: &str| {
            text.as_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        let text = "One\nTwo\tThree";
        let row = format!("42\n8\t1\t{}\t{}\t1\n", hex("12:30"), hex(text));
        let (peer, messages) = super::decode(&hex(&row)).unwrap();
        assert_eq!(peer, 42);
        assert_eq!(messages.len(), 1);
        assert!(messages[0].out);
        assert!(messages[0].spoiler);
        assert_eq!(messages[0].text, text);
        assert!(super::decode("gg").is_none());
    }
}
