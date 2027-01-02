use crate::{Welcome, chats::unhex};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

pub struct ReplyPreview {
    pub id: i64,
    pub sender: String,
    pub text: String,
    pub foreground: u32,
    pub background: u32,
    pub height: f32,
}

pub struct Message {
    pub custom_emoji: Vec<crate::inline_assets::Span>,
    pub tgs: u64,
    pub media_document: u64,
    pub sticker: bool,
    pub tgs_size: (u32, u32),
    pub document: Option<portalgram::media::document::Document>,
    pub playback_epoch: u64,
    pub media: Option<portalgram::media::Attachment>,
    pub artwork: bool,
    pub reply: Option<ReplyPreview>,
    pub id: i64,
    pub out: bool,
    pub time: String,
    pub text: String,
    pub spoiler: bool,
    pub round: Option<i64>,
    pub receipt: u8,
    pub round_audio: bool,
    pub round_progress: f32,
    pub round_from: f32,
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
            let mut message = Message {
                custom_emoji: Vec::new(),
                tgs: 0,
                media_document: 0,
                sticker: false,
                tgs_size: (0, 0),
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
                        from_pause: 0.,
                        epoch: 0,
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
                round_from: 0.,
                round_playing: f.next() == Some("1"),
                round_observed: std::time::Instant::now(),
                round_state_changed: std::time::Instant::now(),
                reply: match f
                    .next()
                    .and_then(|value| value.parse::<i64>().ok())
                    .filter(|id| *id != 0)
                {
                    Some(id) => Some(ReplyPreview {
                        id,
                        sender: String::from_utf8(unhex(f.next()?)?).ok()?,
                        text: String::from_utf8(unhex(f.next()?)?).ok()?,
                        foreground: u32::from_str_radix(f.next()?, 16).ok()?,
                        background: u32::from_str_radix(f.next()?, 16).ok()?,
                        height: f.next()?.parse::<f32>().ok()?.clamp(20., 100.),
                    }),
                    None => None,
                },
                artwork: f.next() == Some("1"),
                media: match f.next() {
                    Some(kind @ ("1" | "2" | "3")) => Some(portalgram::media::Attachment {
                        kind: if kind == "1" {
                            portalgram::media::Kind::Photo
                        } else if kind == "2" {
                            portalgram::media::Kind::Video
                        } else {
                            portalgram::media::Kind::Animation
                        },
                        width: f.next()?.parse::<u32>().ok()?.clamp(1, 16384),
                        height: f.next()?.parse::<u32>().ok()?.clamp(1, 16384),
                        album: f.next()?.parse().ok()?,
                        duration_ms: f.next()?.parse().ok()?,
                        caption: String::from_utf8(unhex(f.next()?)?).ok()?,
                    }),
                    _ => None,
                },
                document: if f.next() == Some("1") {
                    Some(portalgram::media::document::Document {
                        name: String::from_utf8(unhex(f.next()?)?).ok()?,
                        mime: String::from_utf8(unhex(f.next()?)?).ok()?,
                        size: f.next()?.parse().ok()?,
                        transferred: f.next()?.parse().ok()?,
                        loaded: f.next()? == "1",
                        loading: f.next()? == "1",
                        thumbnail: f.next()? == "1",
                        image: f.next()? == "1",
                        status: String::from_utf8(unhex(f.next()?)?).ok()?,
                        caption: String::from_utf8(unhex(f.next()?)?).ok()?,
                    })
                } else {
                    None
                },
                playback_epoch: f.next().and_then(|value| value.parse().ok()).unwrap_or(0),
            };
            message.custom_emoji =
                crate::inline_assets::spans(&message.text, f.next().unwrap_or(""));
            message.tgs = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            message.tgs_size = (
                f.next().and_then(|s| s.parse().ok()).unwrap_or(0),
                f.next().and_then(|s| s.parse().ok()).unwrap_or(0),
            );
            message.media_document = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            message.sticker = f.next() == Some("1");
            Some(message)
        })
        .collect::<Option<Vec<_>>>()?;
    Some((peer, messages))
}

impl Message {
    pub fn round_value(&self) -> f32 {
        let t = (self.round_observed.elapsed().as_secs_f32() / 0.1).min(1.);
        (self.round_from + (self.round_progress - self.round_from) * t).clamp(0., 1.)
    }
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
            if message.tgs != 0 {
                let id = message.id;
                let edge =
                    (self.viewport_width - self.content_left() - self.picker_reserved() - 32.)
                        .clamp(64., crate::ui::metrics::STICKER_MAX);
                if crate::inline_assets::tgs_ready(message.tgs, edge, window, cx) {
                    let (w, h) = message.tgs_size;
                    let scale = edge / (w.max(h).max(1) as f32);
                    let (width, height) = if w > 0 && h > 0 {
                        (w as f32 * scale, h as f32 * scale)
                    } else {
                        (edge, edge)
                    };
                    let mut body = div()
                        .id(("tgs-file", message.id as u64))
                        .when(message.sticker, |d| {
                            d.cursor_pointer().on_click(cx.listener(move |v, _, _, cx| {
                                v.open_sticker_pack(id);
                                cx.stop_propagation();
                                cx.notify();
                            }))
                        })
                        .relative()
                        .w(px(width))
                        .flex()
                        .flex_col()
                        .when_some(message.reply.as_ref(), |body, reply| {
                            let target = reply.id;
                            body.child(self.reply_preview(reply, width).cursor_pointer().on_click(
                                cx.listener(move |v, _, _, cx| {
                                    v.jump_to_reply(target);
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            ))
                        })
                        .child(crate::inline_assets::element_rect(
                            message.tgs,
                            None,
                            width,
                            height,
                            cx,
                        ));

                    if let Some(document) = &message.document {
                        if !document.caption.is_empty() {
                            body = body.child(
                                crate::ui::text::Layout::with_custom(
                                    &document.caption,
                                    edge,
                                    13.,
                                    self.color(0xf5f5f5),
                                    18.,
                                    &message.custom_emoji,
                                    window,
                                )
                                .render_custom(18., cx),
                            );
                        }
                    }
                    let body = body
                        .child(
                            div()
                                .h(px(22.))
                                .flex()
                                .justify_end()
                                .child(self.message_info(message, true, window)),
                        )
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |v, event: &gpui::MouseDownEvent, _, cx| {
                                v.open_message_context(id, event.position);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        );
                    messages = messages.child(
                        div()
                            .w_full()
                            .flex()
                            .flex_shrink_0()
                            .mt(px(6.))
                            .mb(px(2.))
                            .when(message.out, |d| d.justify_end())
                            .child(self.message_anchor(
                                vec![message.id],
                                self.reveal_media(message, body, window),
                            )),
                    );
                    continue;
                }
            }
            if message.artwork {
                messages = messages.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_shrink_0()
                        .mt(px(6.))
                        .mb(px(2.))
                        .when(message.out, |row| row.justify_end())
                        .child(self.message_anchor(vec![message.id], {
                            let body = self.artwork(message, window, cx);
                            self.reveal_media(message, body, window)
                        })),
                );
                continue;
            }
            if let Some(document) = &message.document {
                messages = messages.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_shrink_0()
                        .mt(px(6.))
                        .mb(px(2.))
                        .when(message.out, |row| row.justify_end())
                        .child(self.message_anchor(
                            vec![message.id],
                            self.document_message(message, document, window, cx),
                        )),
                );
                continue;
            }
            if let Some(media) = &message.media {
                if media.album != 0 {
                    let group = self
                        .login
                        .messages
                        .iter()
                        .filter(|item| {
                            item.media
                                .as_ref()
                                .is_some_and(|item| item.album == media.album)
                        })
                        .collect::<Vec<_>>();
                    if group.len() > 1 {
                        if group[0].id == message.id {
                            messages = messages.child(
                                div()
                                    .w_full()
                                    .flex()
                                    .flex_shrink_0()
                                    .mt(px(6.))
                                    .mb(px(2.))
                                    .when(message.out, |row| row.justify_end())
                                    .child(self.message_anchor(
                                        group.iter().map(|message| message.id).collect(),
                                        self.media_album(&group, window, cx),
                                    )),
                            );
                        }
                        continue;
                    }
                }
                messages = messages.child(
                    div()
                        .w_full()
                        .flex()
                        .flex_shrink_0()
                        .mt(px(6.))
                        .mb(px(2.))
                        .when(message.out, |row| row.justify_end())
                        .child(self.message_anchor(vec![message.id], {
                            let body = self.media_message(message, media, window, cx);
                            self.reveal_media(message, body, window)
                        })),
                );
                continue;
            }
            if let Some(duration) = message.round {
                messages = messages.child(
                    div()
                        .w_full()
                        .flex()
                        .when(message.out, |s| s.justify_end())
                        .mt(px(6.))
                        .mb(px(2.))
                        .flex_shrink_0()
                        .child(self.message_anchor(
                            vec![message.id],
                            self.round(message, duration, window, cx),
                        )),
                );
                continue;
            }
            let id = message.id;
            let hidden = message.spoiler && !self.login.revealed.contains(&id);
            let (mut bubble_width, mut bubble_height) = crate::ui::bubble::geometry(
                &message.text,
                &message.time,
                (f32::from(window.viewport_size().width)
                    - self.content_left()
                    - self.picker_reserved()
                    - 72.)
                    .min(430.),
                if message.out {
                    crate::ui::metrics::SEND_STATE_SPACE
                } else {
                    0.
                },
                &message.custom_emoji,
                window,
            );
            let reply_height = message
                .reply
                .as_ref()
                .map(|reply| reply.height)
                .unwrap_or(0.);
            if let Some(reply) = &message.reply {
                let available = (f32::from(window.viewport_size().width)
                    - self.content_left()
                    - self.picker_reserved()
                    - 72.)
                    .min(430.);
                let name = crate::ui::text::Layout::new(
                    &reply.sender,
                    available - 39.,
                    13.,
                    reply.foreground,
                    18.,
                    window,
                );
                let preview = crate::ui::text::Layout::new(
                    &reply.text.replace(['\r', '\n'], " "),
                    available - 39.,
                    13.,
                    0xffffff,
                    18.,
                    window,
                );
                bubble_width =
                    bubble_width.max((name.width.max(preview.width) + 39.).min(available));
                bubble_height += reply_height;
            }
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
                    if !view.login.selected_messages.is_empty() {
                        view.login.toggle_selection(id);
                        cx.notify();
                        return;
                    }
                    view.login.revealed.insert(id);
                    cx.notify();
                }))
                .max_w(px(crate::ui::metrics::MESSAGE_MAX_WIDTH))
                .when(message.voice.is_none(), |style| {
                    style.w(px(bubble_width)).h(px(bubble_height))
                })
                .px(px(11.))
                .py(px(8.))
                .flex()
                .flex_col()
                .child(self.sending_bubble_chrome(message.out, attached_top, attached_bottom, 1.))
                .when(self.login.selected_messages.contains(&id), |bubble| {
                    bubble.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(16.))
                            .bg(gpui::rgba(0x4082bc40)),
                    )
                })
                .when_some(message.reply.as_ref(), |bubble, reply| {
                    bubble.child(
                        self.reply_preview(reply, bubble_width - 22.)
                            .cursor_pointer()
                            .on_click(cx.listener({
                                let target = reply.id;
                                move |view, _, _, cx| {
                                    if view.login.selected_messages.is_empty() {
                                        view.jump_to_reply(target);
                                    } else {
                                        view.login.toggle_selection(id);
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                            .mb(px(crate::ui::metrics::REPLY_BOTTOM)),
                    )
                })
                .child(if !hidden && message.voice.is_some() {
                    self.voice(
                        message.id,
                        message.voice.as_ref().unwrap(),
                        &message.status,
                        (f32::from(window.viewport_size().width)
                            - self.content_left()
                            - self.picker_reserved()
                            - 72.)
                            .min(416.)
                            - 22.,
                        cx,
                    )
                } else {
                    crate::ui::text::Layout::with_custom(
                        if hidden { "Spoiler" } else { &message.text },
                        bubble_width - 22.,
                        crate::ui::metrics::FONT_SIZE,
                        self.color(if message.out { 0xf5f5f6 } else { 0xf5f5f7 }),
                        crate::ui::text::LINE_HEIGHT,
                        if hidden { &[] } else { &message.custom_emoji },
                        window,
                    )
                    .render_custom(crate::ui::text::LINE_HEIGHT, cx)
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
                    .child(self.message_anchor(vec![message.id], bubble)),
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
                    .when(self.login.selected_messages.is_empty(), |header| {
                        header.child(
                            div()
                                .id("peer-profile-header")
                                .flex_1()
                                .h_full()
                                .cursor_pointer()
                                .flex()
                                .flex_col()
                                .justify_center()
                                .child(title)
                                .when_some(
                                    self.login.peer_status.as_ref().filter(|(peer, _, _)| {
                                        Some(*peer) == self.login.selected_chat && !saved
                                    }),
                                    |header, (_, status, online)| {
                                        header.child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::NORMAL)
                                                .text_color(rgb(self.color(if *online {
                                                    0x6ab3f6
                                                } else {
                                                    0x708499
                                                })))
                                                .child(status.clone()),
                                        )
                                    },
                                )
                                .on_click(cx.listener(|view, _, _, cx| {
                                    if let Some((peer, _, _)) =
                                        view.login.peer_status.as_ref().filter(|(peer, _, _)| {
                                            Some(*peer) == view.login.selected_chat
                                        })
                                    {
                                        view.open_user_profile(*peer);
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                })),
                        )
                    })
                    .when(self.login.selected_messages.is_empty(), |header| {
                        header.child(self.history_search_button(cx))
                    })
                    .when(!self.login.selected_messages.is_empty(), |header| {
                        header
                            .child(
                                div()
                                    .id("clear-message-selection")
                                    .size(px(40.))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(self.icons.close.render())
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.login.selected_messages.clear();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(self.login.selected_messages.len().to_string()),
                            )
                            .child(
                                div()
                                    .id("selected-message-actions")
                                    .size(px(40.))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(self.icons.kit["title_menu_dots"].render())
                                    .on_click(cx.listener(
                                        |view, event: &gpui::ClickEvent, _, cx| {
                                            view.open_selection_context(event.position());
                                            cx.notify();
                                        },
                                    )),
                            )
                    }),
            )
            .child(
                div()
                    .id("history-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.history_scroll)
                    .on_scroll(cx.listener(|view, _, _, cx| {
                        view.cancel_history_navigation();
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
            .when(self.navigation.detached, |root| {
                root.child(
                    div()
                        .id("history-latest")
                        .absolute()
                        .right(px(22.))
                        .bottom(px(self.compose_field_height(window) + 16.))
                        .size(px(44.))
                        .rounded_full()
                        .bg(rgb(self.color(0x17212b)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .child(self.icons.kit["history_down"].render())
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.cancel_history_navigation();
                            view.navigation.detached = false;
                            if let Some(peer) = view.login.selected_chat {
                                view.login.messages.clear();
                                view.login.command(&format!("open:{peer}"));
                                view.history_scroll.scroll_to_bottom();
                            }
                            cx.notify();
                        })),
                )
            })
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
    fn document_payload_never_promotes_filename_extensions_to_media() {
        for extension in [
            "png", "jpg", "webm", "webp", "mkv", "mov", "exe", "svg", "stl",
        ] {
            let name = format!("example.{extension}");
            let hex = |text: &str| {
                text.as_bytes()
                    .iter()
                    .map(|value| format!("{value:02x}"))
                    .collect::<String>()
            };
            let fields = vec![
                "8".into(),
                "1".into(),
                hex("12:34"),
                String::new(),
                "0".into(),
                "0".into(),
                "1000".into(),
                "42".into(),
                "0".into(),
                "1".into(),
                "1".into(),
                "0".into(),
                "0".into(),
                "3".into(),
                String::new(),
                "0".into(),
                "0".into(),
                "0".into(),
                "0".into(),
                "0".into(),
                "0".into(),
                "1".into(),
                hex(&name),
                hex("video/mp4"),
                "123456".into(),
                "123456".into(),
                "1".into(),
                "0".into(),
                "0".into(),
                "0".into(),
                hex("120.6 KB"),
                String::new(),
                "7".into(),
            ];
            let (_, messages) =
                super::decode(&hex(&format!("42\n{}\n", fields.join("\t")))).unwrap();
            assert!(messages[0].media.is_none());
            let document = messages[0].document.as_ref().unwrap();
            assert_eq!(document.name, name);
            assert_eq!(document.size, 123456);
            assert!(document.loaded);
            assert_eq!(messages[0].playback_epoch, 7);
        }
    }
    #[test]
    fn history_preserves_media_caption_album_and_duration() {
        let fields = [
            "8",
            "1",
            "31323a3330",
            "",
            "0",
            "0",
            "1000",
            "42",
            "0",
            "1",
            "1",
            "0",
            "0",
            "3",
            "",
            "0",
            "0",
            "0",
            "0",
            "0",
            "2",
            "1920",
            "1080",
            "18446744073709551600",
            "12345",
            "43617074696f6e0a6c696e652032",
        ];
        let payload = format!("42\n{}\n", fields.join("\t"));
        let encoded = payload
            .as_bytes()
            .iter()
            .map(|value| format!("{value:02x}"))
            .collect::<String>();
        let (_, messages) = super::decode(&encoded).unwrap();
        let media = messages[0].media.as_ref().unwrap();
        assert_eq!(media.kind, portalgram::media::Kind::Video);
        assert_eq!((media.width, media.height), (1920, 1080));
        assert_eq!(media.album, 18446744073709551600);
        assert_eq!(media.duration_ms, 12345);
        assert_eq!(media.caption, "Caption\nline 2");
        assert!(!messages[0].artwork);
    }
    #[test]
    fn history_decodes_reply_colors_and_artwork_without_changing_text() {
        let payload = "42\n8\t1\t31323a3330\t313233\t0\t0\t1000\t42\t0\t1\t1\t0\t0\t3\t\t0\t0\t0\t7\t416c696365\t4f726967696e616c\t6ab3f3\t6ab3f31a\t44\t1\n";
        let encoded = payload
            .as_bytes()
            .iter()
            .map(|value| format!("{value:02x}"))
            .collect::<String>();
        let (_, messages) = super::decode(&encoded).unwrap();
        let reply = messages[0].reply.as_ref().unwrap();
        assert_eq!(
            (reply.id, reply.sender.as_str(), reply.text.as_str()),
            (7, "Alice", "Original")
        );
        assert_eq!(reply.background, 0x6ab3f31a);
        assert_eq!(reply.height, 44.);
        assert!(messages[0].artwork);
        assert_eq!(messages[0].text, "123");
    }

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

#[cfg(test)]
mod inline_tests {
    fn hex(text: &str) -> String {
        text.as_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }
    #[test]
    fn history_preserves_custom_emoji_and_tgs_metadata_without_breaking_old_rows() {
        let fields = vec![
            "7".into(),
            "1".into(),
            hex("12:34"),
            hex("a😀"),
            "0".into(),
            "0".into(),
            "1700000000".into(),
            "42".into(),
            "0".into(),
            "1".into(),
            "1".into(),
            "0".into(),
            "0".into(),
            "3".into(),
            String::new(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            hex("1,2,9007199254740993;"),
            "88".into(),
            "512".into(),
            "256".into(),
            "9007199254740997".into(),
            "1".into(),
        ];
        let (_, messages) = super::decode(&hex(&format!("42\n{}\n", fields.join("\t")))).unwrap();
        assert_eq!(messages[0].custom_emoji[0].document, 9007199254740993);
        assert_eq!(
            (
                messages[0].custom_emoji[0].start,
                messages[0].custom_emoji[0].end
            ),
            (1, 5)
        );
        assert_eq!((messages[0].tgs, messages[0].tgs_size), (88, (512, 256)));
        let (_, old) = super::decode(&hex(&format!("42\n{}\n", fields[..23].join("\t")))).unwrap();
        assert!(old[0].custom_emoji.is_empty());
        assert_eq!(old[0].tgs, 0);
    }
}
