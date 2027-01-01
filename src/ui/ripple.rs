use crate::Welcome;
use gpui::{
    Bounds, Context, Div, MouseButton, Pixels, Point, Stateful, canvas, point, prelude::*, px,
    quad, rgba, size,
};
use std::{cell::Cell, rc::Rc, time::Instant};

fn lens(
    window: &mut gpui::Window,
    first: Point<Pixels>,
    radius: f32,
    second: Point<Pixels>,
    mask: f32,
    color: gpui::Rgba,
) {
    let a = (f32::from(first.x), f32::from(first.y));
    let b = (f32::from(second.x), f32::from(second.y));
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let distance = dx.hypot(dy);
    if radius <= 0. || distance >= radius + mask {
        return;
    }
    if distance + radius <= mask || distance + mask <= radius {
        let (center, r) = if radius <= mask {
            (first, radius)
        } else {
            (second, mask)
        };
        window.paint_quad(quad(
            Bounds::new(center - point(px(r), px(r)), size(px(r * 2.), px(r * 2.))),
            px(r),
            color,
            px(0.),
            rgba(0),
            gpui::BorderStyle::default(),
        ));
        return;
    }
    let along = (radius * radius - mask * mask + distance * distance) / (2. * distance);
    let height = (radius * radius - along * along).max(0.).sqrt();
    let x = a.0 + dx * along / distance;
    let y = a.1 + dy * along / distance;
    let first_point = (x - dy * height / distance, y + dx * height / distance);
    let second_point = (x + dy * height / distance, y - dx * height / distance);
    let mut path = gpui::PathBuilder::fill();
    path.move_to(point(px(first_point.0), px(first_point.1)));
    for (from, to, center, r, other, other_radius) in [
        (first_point, second_point, a, radius, b, mask),
        (second_point, first_point, b, mask, a, radius),
    ] {
        let start = (from.1 - center.1).atan2(from.0 - center.0);
        let end = (to.1 - center.1).atan2(to.0 - center.0);
        let sweep = (end - start).rem_euclid(std::f32::consts::TAU);
        let middle = start + sweep / 2.;
        let inside = (center.0 + r * middle.cos() - other.0)
            .hypot(center.1 + r * middle.sin() - other.1)
            <= other_radius;
        let length = if inside {
            sweep
        } else {
            std::f32::consts::TAU - sweep
        };
        path.arc_to(
            point(px(r), px(r)),
            px(0.),
            length > std::f32::consts::PI,
            inside,
            point(px(to.0), px(to.1)),
        );
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

pub struct Ripple {
    id: String,
    origin: Point<Pixels>,
    started: Instant,
    released: Option<Instant>,
}
#[derive(Clone, Copy)]
enum Mask {
    Circle(f32, f32, f32),
    Rounded(f32, f32),
}

fn rounded_ripple(
    window: &mut gpui::Window,
    bounds: Bounds<Pixels>,
    origin: Point<Pixels>,
    radius: f32,
    round: f32,
    color: gpui::Rgba,
) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    let round = round.min(width / 2.).min(height / 2.).max(0.);
    let paint = |window: &mut gpui::Window| {
        window.paint_quad(quad(
            Bounds::new(
                origin - point(px(radius), px(radius)),
                size(px(radius * 2.), px(radius * 2.)),
            ),
            px(radius),
            color,
            px(0.),
            rgba(0),
            gpui::BorderStyle::default(),
        ))
    };
    for (x, y, w, h) in [
        (0., round, width, height - 2. * round),
        (round, 0., width - 2. * round, round),
        (round, height - round, width - 2. * round, round),
    ] {
        if w > 0. && h > 0. {
            window.with_content_mask(
                Some(gpui::ContentMask {
                    bounds: Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h))),
                }),
                paint,
            );
        }
    }
    for (x, y, cx, cy) in [
        (0., 0., round, round),
        (width - round, 0., width - round, round),
        (0., height - round, round, height - round),
        (width - round, height - round, width - round, height - round),
    ] {
        window.with_content_mask(
            Some(gpui::ContentMask {
                bounds: Bounds::new(
                    bounds.origin + point(px(x), px(y)),
                    size(px(round), px(round)),
                ),
            }),
            |window| {
                lens(
                    window,
                    origin,
                    radius,
                    bounds.origin + point(px(cx), px(cy)),
                    round,
                    color,
                )
            },
        );
    }
}

impl Welcome {
    pub(crate) fn ripple_rounded(
        &self,
        id: String,
        row: Stateful<Div>,
        radius: f32,
        color: u32,
        opacity: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(
            id,
            row,
            Some(Mask::Rounded(radius, opacity)),
            color,
            false,
            cx,
        )
    }
    pub fn ripple_row(
        &self,
        id: String,
        row: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(id, row, None, self.color(0x233141), false, cx)
    }

    pub fn ripple_icon(
        &self,
        id: String,
        row: Stateful<Div>,
        center: (f32, f32),
        diameter: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(
            id,
            row,
            Some(Mask::Circle(center.0, center.1, diameter / 2.)),
            self.color(0x202b36),
            false,
            cx,
        )
    }

    pub fn ripple_active(
        &self,
        id: String,
        row: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(id, row, None, self.color(0x2095d0), false, cx)
    }

    pub fn ripple_dialog(
        &self,
        id: String,
        row: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(id, row, None, self.color(0x233142), false, cx)
    }

    pub fn ripple_sidebar(
        &self,
        id: String,
        row: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(id, row, None, self.color(0x233143), false, cx)
    }

    pub fn ripple_toggle(
        &self,
        id: String,
        row: Stateful<Div>,
        center: (f32, f32),
        diameter: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.ripple_with(
            id,
            row,
            Some(Mask::Circle(center.0, center.1, diameter / 2.)),
            self.color(0x202b36),
            true,
            cx,
        )
    }

    pub fn release_ripples(&mut self) -> bool {
        let mut changed = false;
        for ripple in &mut self.ripples {
            if ripple.released.is_none() {
                ripple.released = Some(Instant::now());
                changed = true;
            }
        }
        changed
    }

    fn ripple_with(
        &self,
        id: String,
        row: Stateful<Div>,
        mask: Option<Mask>,
        foreground: u32,
        isolated: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let measured = bounds.clone();
        let state = self
            .ripples
            .iter()
            .rev()
            .find(|r| r.id == id)
            .filter(|r| r.released.is_none_or(|t| t.elapsed().as_secs_f32() < 0.2))
            .map(|r| (r.origin, r.started, r.released));
        let layer = canvas(
            move |bounds, _, _| {
                measured.set(bounds);
            },
            move |bounds, _, window, _| {
                let Some((origin, start, released)) = state else {
                    return;
                };
                let progress = (start.elapsed().as_secs_f32() / 0.65).min(1.);
                let shown = 1. - (1. - progress).powi(5);
                let width = f32::from(bounds.size.width);
                let height = f32::from(bounds.size.height);
                let x = f32::from(origin.x);
                let y = f32::from(origin.y);
                let (x, y, width, height) = match mask {
                    Some(Mask::Circle(cx, cy, r)) => (x - cx + r, y - cy + r, r * 2., r * 2.),
                    _ => (x, y, width, height),
                };
                let radius = (x.max(width - x).hypot(y.max(height - y)).round() * shown).round();
                let opacity = released
                    .map(|t| 1. - (t.elapsed().as_secs_f32() / 0.2).min(1.))
                    .unwrap_or(1.);
                let color = gpui::rgb(foreground).opacity(
                    opacity
                        * match mask {
                            Some(Mask::Rounded(_, alpha)) => alpha,
                            _ => 1.,
                        },
                );
                if let Some(Mask::Rounded(round, _)) = mask {
                    rounded_ripple(window, bounds, bounds.origin + origin, radius, round, color);
                    return;
                }
                if let Some(Mask::Circle(x, y, r)) = mask {
                    lens(
                        window,
                        bounds.origin + origin,
                        radius,
                        bounds.origin + point(px(x), px(y)),
                        r,
                        color,
                    );
                    return;
                }
                window.paint_quad(quad(
                    Bounds::new(
                        bounds.origin + origin - point(px(radius), px(radius)),
                        size(px(radius * 2.), px(radius * 2.)),
                    ),
                    px(radius),
                    color,
                    px(0.),
                    rgba(0),
                    gpui::BorderStyle::default(),
                ));
            },
        )
        .absolute()
        .inset_0();
        let released = id.clone();
        let outside = id.clone();
        let captured = id.clone();
        row.overflow_hidden()
            .child(layer)
            .capture_any_mouse_up(cx.listener(move |view, event: &gpui::MouseUpEvent, _, cx| {
                if event.button != MouseButton::Left {
                    return;
                }
                let mut changed = false;
                for ripple in view
                    .ripples
                    .iter_mut()
                    .filter(|r| r.id == captured && r.released.is_none())
                {
                    ripple.released = Some(Instant::now());
                    changed = true;
                }
                if changed {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                    view.ripples
                        .retain(|r| r.started.elapsed().as_secs_f32() < 2.);
                    view.ripples.push(Ripple {
                        id: id.clone(),
                        origin: event.position - bounds.get().origin,
                        started: Instant::now(),
                        released: None,
                    });
                    if isolated {
                        cx.stop_propagation();
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    for ripple in view
                        .ripples
                        .iter_mut()
                        .filter(|r| r.id == outside && r.released.is_none())
                    {
                        ripple.released = Some(Instant::now());
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, _, _, cx| {
                    for ripple in view
                        .ripples
                        .iter_mut()
                        .filter(|r| r.id == released && r.released.is_none())
                    {
                        ripple.released = Some(Instant::now());
                    }
                    cx.notify();
                }),
            )
    }

    pub fn animate_ripples(&self, window: &mut gpui::Window) {
        if self.ripples.iter().any(|r| {
            r.released
                .map(|t| t.elapsed().as_secs_f32() < 0.2)
                .unwrap_or(r.started.elapsed().as_secs_f32() < 0.65)
        }) {
            window.request_animation_frame();
        }
    }
}
