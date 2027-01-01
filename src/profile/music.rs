use super::*;

const DURATION: f32 = 0.15;

#[derive(Clone, PartialEq)]
pub(super) struct Track {
    identity: String,
    performer: String,
    title: String,
}
impl Track {
    fn from_profile(profile: &Profile) -> Option<Self> {
        let label = profile.text("music");
        if label.is_empty() {
            return None;
        }
        Some(Self {
            identity: profile
                .values
                .get("music_id")
                .cloned()
                .unwrap_or(label.clone()),
            performer: profile.text("music_performer"),
            title: profile.values.get("music_title").cloned().unwrap_or(label),
        })
    }
}
pub(super) struct Motion {
    track: Option<Track>,
    from: f32,
    to: f32,
    changed: Instant,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            track: None,
            from: 0.,
            to: 0.,
            changed: Instant::now(),
        }
    }
}
impl Motion {
    fn update(&mut self, track: Option<Track>, initial: bool, now: Instant) {
        let target = if track.is_some() { 1. } else { 0. };
        if initial {
            self.track = track;
            self.from = target;
            self.to = target;
            self.changed = now;
            return;
        }
        if target != self.to {
            self.from = self.progress(now);
            self.to = target;
            self.changed = now;
        }
        if track.is_some() {
            self.track = track;
        } else if self.progress(now) == 0. {
            self.track = None;
        }
    }
    pub(super) fn sync(&mut self, profile: &Profile, initial: bool) {
        self.update(Track::from_profile(profile), initial, Instant::now());
    }
    pub(super) fn progress(&self, now: Instant) -> f32 {
        let progress = now.saturating_duration_since(self.changed).as_secs_f32() / DURATION;
        self.from + (self.to - self.from) * progress.min(1.)
    }
    fn animating(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.changed).as_secs_f32() < DURATION
    }
    pub(super) fn reserve(&self) -> f32 {
        let full =
            st::PROFILE_MUSIC_SKIP * 2. + st::PROFILE_MUSIC_HEIGHT - st::PROFILE_ACTION_BOTTOM;
        full * self.progress(Instant::now())
    }
    pub(super) fn target_reserve(&self) -> f32 {
        (st::PROFILE_MUSIC_SKIP * 2. + st::PROFILE_MUSIC_HEIGHT - st::PROFILE_ACTION_BOTTOM)
            * self.to
    }
}

fn shares(performer: f32, title: f32, available: f32) -> (f32, f32) {
    if performer + title <= available {
        (performer, title)
    } else if performer + title > 0. {
        let left = (available * performer / (performer + title)).floor();
        (left, available - left)
    } else {
        (0., 0.)
    }
}
impl Welcome {
    pub(super) fn profile_music(
        &self,
        profile: &Profile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let motion = &self.profile.music;
        if motion.animating(Instant::now()) {
            window.request_animation_frame();
        }
        let progress = motion.progress(Instant::now());
        let Some(track) = motion.track.as_ref().filter(|_| progress > 0.) else {
            return div();
        };
        let bg = profile.rgb("music_bg", self.color(0x202b36));
        let fg = profile.rgb("music_fg", self.color(0xf5f5f5));
        let secondary = profile.rgb("music_secondary", self.color(0x708499));
        let measure = |text: &str, bold: bool| {
            let mut font = gpui::font("Open Sans");
            if bold {
                font.weight = FontWeight::SEMIBOLD;
            }
            let run = gpui::TextRun {
                len: text.len(),
                font,
                color: rgb(fg).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            f32::from(
                window
                    .text_system()
                    .shape_line(
                        text.to_owned().into(),
                        px(st::PROFILE_MUSIC_FONT),
                        &[run],
                        None,
                    )
                    .width,
            )
        };
        let performer = measure(&track.performer, true);
        let title = measure(&track.title, false);
        let skip = if performer > 0. && title > 0. {
            measure(" ", false)
        } else {
            0.
        };
        let note = measure("♫ ", false);
        let arrow = &self.icons.kit["profile_music_arrow"];
        let chrome = st::PROFILE_MUSIC_LEFT
            + note
            + skip
            + st::PROFILE_MUSIC_ARROW_SKIP
            + arrow.dimensions().0
            + st::PROFILE_MUSIC_RIGHT;
        let available = (self.profile_width() - 2. * st::PROFILE_ACTION_SIDE - chrome).max(0.);
        let (performer_share, title_share) = shares(performer, title, available);
        let text = |value: &str, natural: f32, share: f32, color: u32, bold: bool| {
            div()
                .relative()
                .w(px(share))
                .h(px(st::PROFILE_MUSIC_HEIGHT))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .w(px(natural + 1.))
                        .h_full()
                        .text_color(rgb(color))
                        .when(bold, |text| text.font_weight(FontWeight::SEMIBOLD))
                        .child(value.to_owned()),
                )
                .when(natural > share, |text| {
                    text.child(
                        div()
                            .absolute()
                            .right_0()
                            .top_0()
                            .bottom_0()
                            .w(px(st::PROFILE_MUSIC_FADE.min(share)))
                            .bg(linear_gradient(
                                90.,
                                linear_color_stop(rgba(bg << 8), 0.),
                                linear_color_stop(rgb(bg), 1.),
                            )),
                    )
                })
        };
        let pill = div()
            .id("profile-music")
            .relative()
            .w(px(chrome + performer_share + title_share))
            .h(px(st::PROFILE_MUSIC_HEIGHT))
            .rounded_full()
            .bg(rgb(bg))
            .opacity(progress)
            .pl(px(st::PROFILE_MUSIC_LEFT))
            .pr(px(st::PROFILE_MUSIC_RIGHT))
            .flex()
            .items_center()
            .text_size(px(st::PROFILE_MUSIC_FONT))
            .line_height(px(st::PROFILE_MUSIC_HEIGHT))
            .text_color(rgb(fg))
            .cursor_pointer()
            .child(div().w(px(note)).flex_shrink_0().child("♫ "))
            .child(text(&track.performer, performer, performer_share, fg, true))
            .child(div().w(px(skip)).flex_shrink_0())
            .child(text(&track.title, title, title_share, secondary, false))
            .child(div().w(px(st::PROFILE_MUSIC_ARROW_SKIP)).flex_shrink_0())
            .child(arrow.render_tinted(fg));
        div()
            .absolute()
            .top(px(
                st::PROFILE_COVER_HEIGHT - st::PROFILE_ACTION_BOTTOM + st::PROFILE_MUSIC_SKIP
            ))
            .w_full()
            .h(px(st::PROFILE_MUSIC_HEIGHT))
            .flex()
            .justify_center()
            .child(
                self.ripple_rounded(
                    "profile-music".into(),
                    pill,
                    st::PROFILE_MUSIC_HEIGHT / 2.,
                    fg,
                    st::PROFILE_ACTION_RIPPLE_ALPHA,
                    cx,
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.profile_action("music");
                    cx.stop_propagation();
                    cx.notify();
                })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track() -> Track {
        Track {
            identity: "7".into(),
            performer: "Artist".into(),
            title: " – Title".into(),
        }
    }
    #[test]
    fn late_music_does_not_jump_or_restart_on_repeated_snapshots() {
        let now = Instant::now();
        let mut motion = Motion::default();
        motion.update(None, true, now);
        motion.update(Some(track()), false, now);
        assert_eq!(motion.progress(now), 0.);
        let half = now + std::time::Duration::from_millis(75);
        assert!((motion.progress(half) - 0.5).abs() < 0.001);
        motion.update(Some(track()), false, half);
        assert!((motion.progress(half) - 0.5).abs() < 0.001);
        motion.update(None, false, half);
        assert!((motion.progress(half) - 0.5).abs() < 0.001);
        let end = half + std::time::Duration::from_millis(150);
        motion.update(None, false, end);
        assert_eq!(motion.progress(end), 0.);
        assert!(motion.track.is_none());
    }
    #[test]
    fn loaded_music_joins_initial_profile_fade_and_text_shares_keep_the_arrow_visible() {
        let now = Instant::now();
        let mut motion = Motion::default();
        motion.update(Some(track()), true, now);
        assert_eq!(motion.progress(now), 1.);
        assert_eq!(shares(30., 70., 50.), (15., 35.));
        assert_eq!(shares(0., 100., 20.), (0., 20.));
        assert_eq!(shares(0., 0., 0.), (0., 0.));
    }
}
