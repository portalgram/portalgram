use crate::{
    Welcome,
    ui::{icons::Icon, metrics as st},
};
use gpui::{RenderImage, div, img, prelude::*, px, rgb, rgba};
use portalgram::media::{
    Key, Source,
    layout::Rect,
    playback::{Player, Status},
};
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub enum Placement {
    Inline {
        width: f32,
        height: f32,
        corners: u8,
    },
    Viewer {
        width: f32,
        height: f32,
        image: Rect,
    },
}

pub struct PlayerView {
    source: Source,
    looping: bool,
    placement: Placement,
    player: Option<Player>,
    frame: Option<Arc<RenderImage>>,
    status: Status,
    icons: [Icon; 4],
    visible: Rc<Cell<bool>>,
    scheduled: Rc<Cell<bool>>,
    muted: bool,
    dragging: bool,
    resume: bool,
    seeked: Instant,
}

impl PlayerView {
    pub(crate) fn key(&mut self, key: &str) -> bool {
        let Some(player) = &self.player else {
            return false;
        };
        match key {
            "space" | "enter" => player.toggle(),
            "left" => player.seek(self.status.position.saturating_sub(Duration::from_secs(5))),
            "right" => player
                .seek((self.status.position + Duration::from_secs(5)).min(self.status.duration)),
            "m" => {
                self.muted = !self.muted;
                player.mute(self.muted);
            }
            _ => return false,
        }
        true
    }
    fn schedule(entity: gpui::WeakEntity<Self>, window: &mut gpui::Window) {
        window.on_next_frame(move |window, cx| {
            let keep = entity
                .update(cx, |view, cx| {
                    if !view.visible.get() {
                        view.player = None;
                        if let Some(frame) = view.frame.take() {
                            cx.drop_image(frame, None);
                        }
                        view.scheduled.set(false);
                        return false;
                    }
                    if view.player.is_none() {
                        view.player = Some(Player::new(
                            view.source.clone(),
                            view.looping,
                            true,
                            view.muted,
                        ));
                    }
                    if let Some(player) = &view.player {
                        let mut changed = false;
                        if let Some(frame) = player.take_frame() {
                            changed = true;
                            let frame =
                                Arc::new(RenderImage::new([image::Frame::new(frame.pixels)]));
                            if let Some(old) = view.frame.replace(frame) {
                                cx.drop_image(old, None);
                            }
                        }
                        let status = player.status();
                        changed |= status.position != view.status.position
                            || status.playing != view.status.playing
                            || status.error != view.status.error
                            || status.duration != view.status.duration;
                        view.status = status;
                        if changed {
                            cx.notify();
                        }
                    }
                    true
                })
                .unwrap_or(false);
            if keep {
                Self::schedule(entity, window);
            }
        });
    }

    fn seek(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        bounds: gpui::Bounds<gpui::Pixels>,
        final_seek: bool,
    ) {
        if !final_seek && self.seeked.elapsed() < Duration::from_millis(80) {
            return;
        }
        let fraction = (f32::from(position.x - bounds.origin.x)
            / f32::from(bounds.size.width).max(1.))
        .clamp(0., 1.);
        if let Some(player) = &self.player {
            player.seek(self.status.duration.mul_f32(fraction));
        }
        self.seeked = Instant::now();
    }
}

impl gpui::Render for PlayerView {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        for icon in &self.icons {
            icon.set_density(window.scale_factor());
        }
        let (width, height, image, viewer, corners) = match self.placement {
            Placement::Inline {
                width,
                height,
                corners,
            } => (
                width,
                height,
                Rect {
                    x: 0.,
                    y: 0.,
                    width,
                    height,
                },
                false,
                corners,
            ),
            Placement::Viewer {
                width,
                height,
                image,
            } => (width, height, image, true, 0),
        };
        let mut body = div().relative().w(px(width)).h(px(height));
        let mut picture = div()
            .id("player-picture")
            .absolute()
            .left(px(image.x))
            .top(px(image.y))
            .w(px(image.width))
            .h(px(image.height));
        if let Some(frame) = &self.frame {
            picture = picture.child(
                img(frame.clone())
                    .size_full()
                    .object_fit(if viewer {
                        gpui::ObjectFit::Contain
                    } else {
                        gpui::ObjectFit::Cover
                    })
                    .when(corners & 1 != 0, |image| {
                        image.rounded_tl(px(st::BUBBLE_RADIUS))
                    })
                    .when(corners & 2 != 0, |image| {
                        image.rounded_tr(px(st::BUBBLE_RADIUS))
                    })
                    .when(corners & 4 != 0, |image| {
                        image.rounded_bl(px(st::BUBBLE_RADIUS))
                    })
                    .when(corners & 8 != 0, |image| {
                        image.rounded_br(px(st::BUBBLE_RADIUS))
                    }),
            );
        }
        if viewer {
            picture = picture.on_click(cx.listener(|view, _, _, cx| {
                if let Some(player) = &view.player {
                    player.toggle();
                }
                cx.stop_propagation();
                cx.notify();
            }));
        }
        body = body.child(picture);
        if viewer {
            let position = self.status.position.as_secs();
            let duration = self.status.duration.as_secs();
            let progress = if self.status.duration.is_zero() {
                0.
            } else {
                (self.status.position.as_secs_f32() / self.status.duration.as_secs_f32())
                    .clamp(0., 1.)
            };
            let bar_bounds = Rc::new(Cell::new(gpui::Bounds::default()));
            let measured = bar_bounds.clone();
            let down = bar_bounds.clone();
            let moved = bar_bounds.clone();
            let outside = bar_bounds.clone();
            let up = bar_bounds;
            let controls_width = (width - 32.).min(480.).max(1.);
            let track_width = (controls_width - 24.).max(1.);
            let controls = div()
                .id("video-controls")
                .absolute()
                .left(px((width - controls_width) / 2.))
                .bottom(px(st::VIEWER_ICON_HEIGHT + 12.))
                .w(px(controls_width))
                .h(px(st::VIEWER_CONTROLLER_HEIGHT))
                .rounded(px(9.))
                .bg(rgba(0x000000b0))
                .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .child(
                    div()
                        .id("video-play")
                        .absolute()
                        .left(px(4.))
                        .top(px(2.))
                        .size(px(40.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.icons[if self.status.playing { 1 } else { 0 }].render())
                        .on_click(cx.listener(|view, _, _, cx| {
                            if let Some(player) = &view.player {
                                player.toggle();
                            }
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(48.))
                        .top(px(12.))
                        .text_size(px(12.))
                        .text_color(rgb(0xffffff))
                        .child(format!(
                            "{}:{:02} / {}:{:02}",
                            position / 60,
                            position % 60,
                            duration / 60,
                            duration % 60
                        )),
                )
                .child(
                    div()
                        .id("video-volume")
                        .absolute()
                        .right(px(8.))
                        .top(px(6.))
                        .size(px(32.))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.icons[if self.muted { 2 } else { 3 }].render())
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.muted = !view.muted;
                            if let Some(player) = &view.player {
                                player.mute(view.muted);
                            }
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("video-seek")
                        .absolute()
                        .left(px(12.))
                        .top(px(40.))
                        .w(px(track_width))
                        .h(px(24.))
                        .cursor_pointer()
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(10.))
                                .w_full()
                                .h(px(3.))
                                .rounded_full()
                                .bg(rgba(0xffffff50)),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(10.))
                                .w(px(track_width * progress))
                                .h(px(3.))
                                .rounded_full()
                                .bg(rgb(0xffffff)),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px((track_width * progress - 6.).max(0.)))
                                .top(px(5.5))
                                .size(px(12.))
                                .rounded_full()
                                .bg(rgb(0xffffff)),
                        )
                        .child(
                            gpui::canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| ())
                                .absolute()
                                .inset_0(),
                        )
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                                view.dragging = true;
                                view.resume = view.status.playing;
                                if let Some(player) = &view.player {
                                    player.set_playing(false);
                                }
                                view.seek(event.position, down.get(), true);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .on_mouse_move(cx.listener(
                            move |view, event: &gpui::MouseMoveEvent, _, cx| {
                                if view.dragging {
                                    view.seek(event.position, moved.get(), false);
                                    cx.notify();
                                }
                            },
                        ))
                        .on_mouse_up(
                            gpui::MouseButton::Left,
                            cx.listener(move |view, event: &gpui::MouseUpEvent, _, cx| {
                                if view.dragging {
                                    view.seek(event.position, up.get(), true);
                                    view.dragging = false;
                                    if let Some(player) = &view.player {
                                        player.set_playing(view.resume);
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }),
                        )
                        .on_mouse_up_out(
                            gpui::MouseButton::Left,
                            cx.listener(move |view, event: &gpui::MouseUpEvent, _, cx| {
                                if view.dragging {
                                    view.seek(event.position, outside.get(), true);
                                    view.dragging = false;
                                    if let Some(player) = &view.player {
                                        player.set_playing(view.resume);
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }),
                        ),
                );
            body = body.child(controls);
        }
        if let Some(error) = &self.status.error {
            body = body.child(
                div()
                    .absolute()
                    .top(px(height / 2.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .text_color(rgb(0xffffff))
                    .text_size(px(13.))
                    .child(error.clone()),
            );
        }
        let measured = self.visible.clone();
        let visible = self.visible.clone();
        let scheduled = self.scheduled.clone();
        let entity = cx.entity().downgrade();
        body.child(
            gpui::canvas(
                move |bounds, window, _| {
                    let intersection = bounds.intersect(&window.content_mask().bounds);
                    measured
                        .set(intersection.size.width > px(0.) && intersection.size.height > px(0.));
                },
                move |_, _, window, _| {
                    if visible.get() && !scheduled.replace(true) {
                        Self::schedule(entity.clone(), window);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}

impl Welcome {
    pub(crate) fn media_player(
        &self,
        key: Key,
        placement: Placement,
        looping: bool,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Div {
        let Some(source) = self.media_source(key) else {
            return div();
        };
        let viewer = matches!(placement, Placement::Viewer { .. });
        let mut players = self.media_players.borrow_mut();
        let player = players.entry((key.0, key.1, viewer)).or_insert_with(|| {
            cx.new(|cx| {
                cx.on_release(|view: &mut PlayerView, cx| {
                    if let Some(frame) = view.frame.take() {
                        cx.drop_image(frame, None);
                    }
                })
                .detach();
                PlayerView {
                    source,
                    looping,
                    placement,
                    player: None,
                    frame: None,
                    status: Status::default(),
                    icons: [
                        self.icons.kit["viewer_play"].clone(),
                        self.icons.kit["viewer_pause"].clone(),
                        self.icons.kit["viewer_volume_off"].clone(),
                        self.icons.kit["viewer_volume_on"].clone(),
                    ],
                    visible: Rc::new(Cell::new(false)),
                    scheduled: Rc::new(Cell::new(false)),
                    muted: !viewer,
                    dragging: false,
                    resume: false,
                    seeked: Instant::now(),
                }
            })
        });
        player.update(cx, |view, _| view.placement = placement);
        div().size_full().child(player.clone())
    }
}

impl PlayerView {
    pub(crate) fn preview(
        source: Source,
        width: f32,
        height: f32,
        icons: [Icon; 4],
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        cx.on_release(|view: &mut Self, cx| {
            if let Some(frame) = view.frame.take() {
                cx.drop_image(frame, None);
            }
        })
        .detach();
        Self {
            source,
            looping: true,
            placement: Placement::Inline {
                width,
                height,
                corners: 0,
            },
            player: None,
            frame: None,
            status: Status::default(),
            icons,
            visible: Rc::new(Cell::new(false)),
            scheduled: Rc::new(Cell::new(false)),
            muted: true,
            dragging: false,
            resume: false,
            seeked: Instant::now(),
        }
    }
}
