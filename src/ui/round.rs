use crate::{Welcome, history::Message};
use gpui::{Div, div, img, prelude::*, px, rgb};

pub struct Seek {
    pub id: i64,
    pub progress: f32,
    pub changed: std::time::Instant,
    pub last_preview: std::time::Instant,
    pub dragging: bool,
}

fn progress(point: gpui::Point<gpui::Pixels>, bounds: gpui::Bounds<gpui::Pixels>) -> f32 {
    let delta = point - bounds.center();
    (f32::from(delta.y).atan2(f32::from(delta.x)) / std::f32::consts::TAU + 0.25).rem_euclid(1.)
}
impl Welcome {
    pub fn round(
        &self,
        message: &Message,
        duration: i64,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Stateful<Div> {
        let seconds = duration.max(0) / 1000;
        let mut circle = div().size(px(240.));
        if let Some(frame) = self
            .login
            .selected_chat
            .and_then(|peer| self.login.round_frames.get(&(peer, message.id)))
        {
            circle = circle.child(img(frame.clone()).size_full());
        } else {
            circle = circle.rounded_full().bg(rgb(self.color(0x000000)));
        }
        let badge = |content: Div| {
            div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(rgb(self.color(0x1e2c3a)))
                .text_size(px(13.))
                .child(content)
        };
        let id = message.id;
        let peer = self.login.selected_chat.unwrap_or(0);
        let serial = self
            .login
            .round_sequences
            .get(&(peer, id))
            .copied()
            .unwrap_or(0);
        let entity = cx.entity().clone();
        let bounds = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
        let painted = bounds.clone();
        let moved = bounds.clone();
        let active = message.round_audio;
        let seeking = self.round_seek.as_ref().filter(|seek| seek.id == id);
        let grabbed = seeking
            .map(|seek| {
                let t = (seek.changed.elapsed().as_secs_f32() / 0.15).min(1.);
                if seek.dragging { t } else { 1. - t }
            })
            .unwrap_or(0.);
        let paused = active && !message.round_playing;
        let t = (message.round_state_changed.elapsed().as_secs_f32()
            / if paused { 0.22 } else { 0.15 })
        .min(1.);
        let shown = if paused {
            let p = t - 1.;
            1. + 2.70158 * p * p * p + 1.70158 * p * p
        } else {
            1. - t
        };
        let amount = shown.max(grabbed);
        let extrapolated = if message.round_playing && duration > 0 {
            message.round_observed.elapsed().as_secs_f32().min(0.12) * 1000. / duration as f32
        } else {
            0.
        };
        let value = seeking
            .filter(|seek| seek.dragging)
            .map(|seek| seek.progress)
            .unwrap_or(message.round_progress + extrapolated)
            .clamp(0., 1.);
        if t < 1. || grabbed > 0. && grabbed < 1. || message.round_playing {
            window.request_animation_frame();
        }
        div()
            .id(("round", id as u64))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                    view.open_message_context(id, event.position);
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .w(px(240.))
            .h(px(240.))
            .relative()
            .cursor_pointer()
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    if let Some(seek) = view
                        .round_seek
                        .as_mut()
                        .filter(|seek| seek.id == id && seek.dragging)
                    {
                        seek.dragging = false;
                        seek.changed = std::time::Instant::now();
                        let value = seek.progress;
                        view.login
                            .command(&format!("round_seek:{id}|finish|{value:.6}"));
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                    let area = bounds.get();
                    let offset = event.position - area.center();
                    let distance = f32::from(offset.x).hypot(f32::from(offset.y));
                    if active && (80. ..=120.).contains(&distance) {
                        let value = progress(event.position, area);
                        view.round_seek = Some(Seek {
                            id,
                            progress: value,
                            changed: std::time::Instant::now(),
                            last_preview: std::time::Instant::now(),
                            dragging: true,
                        });
                        view.login
                            .command(&format!("round_seek:{id}|start|{value:.6}"));
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(
                cx.listener(move |view, event: &gpui::MouseMoveEvent, _, cx| {
                    if let Some(seek) = view
                        .round_seek
                        .as_mut()
                        .filter(|seek| seek.id == id && seek.dragging)
                    {
                        seek.progress = progress(event.position, moved.get());
                        let value = seek.progress;
                        if seek.last_preview.elapsed().as_millis() >= 200 {
                            seek.last_preview = std::time::Instant::now();
                            view.login
                                .command(&format!("round_seek:{id}|update|{value:.6}"));
                        }
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    if let Some(seek) = view
                        .round_seek
                        .as_mut()
                        .filter(|seek| seek.id == id && seek.dragging)
                    {
                        seek.dragging = false;
                        seek.changed = std::time::Instant::now();
                        let value = seek.progress;
                        view.login
                            .command(&format!("round_seek:{id}|finish|{value:.6}"));
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                if view
                    .round_seek
                    .as_ref()
                    .is_some_and(|seek| seek.id == id && seek.changed.elapsed().as_millis() < 200)
                {
                    return;
                }
                view.login.command(&format!("play:{id}"));
                cx.notify();
            }))
            .child(circle)
            .when(!message.round_audio, |root| {
                root.child(
                    div()
                        .absolute()
                        .left(px(107.5))
                        .top(px(4.))
                        .size(px(25.))
                        .rounded_full()
                        .bg(gpui::rgba(0x00000054))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.icons.round_mute.render()),
                )
            })
            .child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .child(badge(div().child(if message.status.is_empty() {
                        format!("{:02}:{:02}", seconds / 60, seconds % 60)
                    } else {
                        message.status.clone()
                    }))),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .bottom_0()
                    .child(badge(self.message_info(message, true, window))),
            )
            .child(
                div()
                    .id(("round-transcribe", id as u64))
                    .absolute()
                    .when(message.out, |button| button.left(px(-36.)))
                    .when(!message.out, |button| button.right(px(-36.)))
                    .bottom(px(4.))
                    .size(px(28.))
                    .rounded_full()
                    .bg(rgb(self.color(0x1e2c3a)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(self.icons.transcribe.render())
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.toast = Some(std::time::Instant::now());
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        painted.set(bounds);
                        if active && value > 0. {
                            let center = bounds.center();
                            let radius = 120. - (3. + 15. * amount);
                            let width = 2. + 3. * amount.clamp(0., 1.);
                            if amount > 0. {
                                let mut track = gpui::PathBuilder::stroke(px(width));
                                for step in 0..=180 {
                                    let angle = std::f32::consts::TAU * step as f32 / 180.;
                                    let point = center
                                        + gpui::point(
                                            px(radius * angle.cos()),
                                            px(radius * angle.sin()),
                                        );
                                    if step == 0 {
                                        track.move_to(point);
                                    } else {
                                        track.line_to(point);
                                    }
                                }
                                if let Ok(path) = track.build() {
                                    window.paint_path(
                                        path,
                                        gpui::rgba(
                                            0xffffff00 | (51. * amount.clamp(0., 1.)) as u32,
                                        ),
                                    );
                                }
                            }
                            let mut path = gpui::PathBuilder::stroke(px(width)).with_style(
                                gpui::PathStyle::Stroke(gpui::StrokeOptions {
                                    line_width: width,
                                    line_cap: gpui::LineCap::Round,
                                    ..Default::default()
                                }),
                            );
                            let segments = (value * 180.).ceil().max(1.) as usize;
                            for step in 0..=segments {
                                let angle = -std::f32::consts::FRAC_PI_2
                                    + std::f32::consts::TAU * value * step as f32 / segments as f32;
                                let point = center
                                    + gpui::point(
                                        px(radius * angle.cos()),
                                        px(radius * angle.sin()),
                                    );
                                if step == 0 {
                                    path.move_to(point);
                                } else {
                                    path.line_to(point);
                                }
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, gpui::rgba(0xffffffb8));
                            }
                            if amount > 0. {
                                let angle =
                                    -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * value;
                                let dot = center
                                    + gpui::point(
                                        px(radius * angle.cos()),
                                        px(radius * angle.sin()),
                                    );
                                let diameter = 6. + 10. * amount + 6. * grabbed;
                                window.paint_quad(gpui::quad(
                                    gpui::Bounds::new(
                                        dot - gpui::point(px(diameter / 2.), px(diameter / 2.)),
                                        gpui::size(px(diameter), px(diameter)),
                                    ),
                                    px(diameter / 2.),
                                    gpui::rgba(0xffffff00 | (255. * amount.clamp(0., 1.)) as u32),
                                    px(0.),
                                    gpui::rgba(0),
                                    gpui::BorderStyle::default(),
                                ));
                            }
                        }
                        if bounds.intersects(&window.content_mask().bounds) {
                            entity.update(cx, |view, _| {
                                let needed = view.login.round_acks.get(&(peer, id)).is_none_or(
                                    |(last, time)| {
                                        *last != serial || time.elapsed().as_millis() >= 250
                                    },
                                );
                                if needed {
                                    if let Some(bridge) = view.login.native.as_mut() {
                                        match bridge
                                            .send(&format!("round_seen:{peer}|{id}|{serial}"))
                                        {
                                            Ok(()) => {
                                                view.login.round_acks.insert(
                                                    (peer, id),
                                                    (serial, std::time::Instant::now()),
                                                );
                                            }
                                            Err(error)
                                                if error.kind()
                                                    == std::io::ErrorKind::WouldBlock => {}
                                            Err(_) => {
                                                view.login.error =
                                                    Some("Connection to media service was lost.");
                                            }
                                        }
                                    }
                                }
                            });
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}
