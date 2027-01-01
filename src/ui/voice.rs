use crate::Welcome;
use gpui::{Context, Div, div, prelude::*, px, rgb};

pub struct Voice {
    pub waveform: Vec<u8>,
    pub observed: std::time::Instant,
    pub from_progress: f32,
    pub from_pause: f32,
    pub epoch: u64,
    pub transition: std::time::Instant,
    pub duration: i64,
    pub playing: bool,
    pub progress: u32,
}

impl Welcome {
    pub fn voice(
        &self,
        id: i64,
        voice: &Voice,
        status: &str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let pause = voice.pause_amount();
        let progress = voice.value();
        let waveform_width = (width - 44. - 12. - 38.).max(3.);
        let active_width = (waveform_width * progress / 1000.).round();
        let mut waveform = div().w(px(waveform_width)).h(px(22.)).relative();
        for (left, top, height) in bars(&voice.waveform, waveform_width as i32) {
            waveform = waveform.child(
                div()
                    .absolute()
                    .left(px(left as f32))
                    .top(px(top))
                    .w(px(super::metrics::WAVE_BAR))
                    .h(px(height as f32))
                    .bg(rgb(self.color(0x7da8d3)))
                    .when((left as f32) < active_width, |bar| {
                        bar.child(
                            div()
                                .h_full()
                                .w(px(
                                    (active_width - left as f32).min(super::metrics::WAVE_BAR)
                                ))
                                .bg(rgb(self.color(0xffffff))),
                        )
                    }),
            );
        }
        let seconds = voice.duration.max(0) / 1000;
        div()
            .relative()
            .flex()
            .items_center()
            .gap(px(0.))
            .w(px(width))
            .child(
                div()
                    .id(("voice-control", id as u64))
                    .size(px(44.))
                    .mr(px(12.))
                    .rounded_full()
                    .bg(rgb(self.color(0x5288b8)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .relative()
                            .size(px(24.))
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .opacity(1. - pause)
                                    .child(self.icons.play.render()),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .opacity(pause)
                                    .child(self.icons.pause.render()),
                            ),
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.login.command(&format!("play:{id}"));
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .mr(px(10.))
                    .child(waveform)
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(self.color(0x7da8d3)))
                            .child(if status.is_empty() {
                                format!("{}:{:02}", seconds / 60, seconds % 60)
                            } else {
                                status.to_owned()
                            }),
                    ),
            )
            .child(
                div()
                    .id(("transcribe", id as u64))
                    .absolute()
                    .right_0()
                    .top_0()
                    .w(px(28.))
                    .h(px(22.))
                    .cursor_pointer()
                    .child(self.icons.transcribe.render())
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.toast = Some(std::time::Instant::now());
                        cx.notify();
                    })),
            )
    }
}

pub fn bars(samples: &[u8], width: i32) -> Vec<(i32, f32, i32)> {
    use super::metrics as st;
    let size = if samples.is_empty() {
        100
    } else {
        samples.len() as i32
    };
    let count = (width / (st::WAVE_BAR + st::WAVE_SKIP) as i32).min(size);
    if count <= 0 {
        return Vec::new();
    }
    let norm = samples.iter().copied().max().unwrap_or(0) as i32 + 1;
    let delta = (st::WAVE_MAX - st::WAVE_MIN) as i32;
    let mut result = Vec::new();
    let (mut sum, mut maximum, mut left) = (0, 0, 0);
    for index in 0..size {
        let value = samples.get(index as usize).copied().unwrap_or(0) as i32;
        if sum + count < size {
            maximum = maximum.max(value);
            sum += count;
            continue;
        }
        sum += count - size;
        if sum < (count + 1) / 2 {
            maximum = maximum.max(value);
        }
        let value = (maximum * delta + norm / 2) / norm;
        result.push((
            left,
            1. + (st::WAVE_MAX - value as f32) / 2.,
            st::WAVE_MIN as i32 + value,
        ));
        left += (st::WAVE_BAR + st::WAVE_SKIP) as i32;
        maximum = if sum < (count + 1) / 2 {
            0
        } else {
            samples.get(index as usize).copied().unwrap_or(0) as i32
        };
    }
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn waveform_uses_native_flat_and_peak_geometry() {
        let flat = super::bars(&[], 180);
        assert_eq!(flat.len(), 60);
        assert_eq!(flat[0], (0, 9.5, 3));
        assert_eq!(flat[59], (177, 9.5, 3));
        assert_eq!(super::bars(&[31], 180), vec![(0, 2.5, 17)]);
        assert!(super::bars(&[31], 2).is_empty());
    }
}

impl Voice {
    pub fn pause_amount(&self) -> f32 {
        let t = (self.transition.elapsed().as_secs_f32() / 0.18).min(1.);
        let t = 1. - (1. - t).powi(3);
        self.from_pause + ((if self.playing { 1. } else { 0. }) - self.from_pause) * t
    }
    pub fn value_after(&self, elapsed: std::time::Duration) -> f32 {
        let t = (elapsed.as_secs_f32() / 0.2).min(1.);
        self.from_progress + (self.progress as f32 - self.from_progress) * t
    }
    pub fn value(&self) -> f32 {
        self.value_after(self.observed.elapsed())
    }
    pub fn reconcile(&mut self, old: &Self) {
        if self.playing == old.playing {
            self.transition = old.transition;
            self.from_pause = old.from_pause;
        } else {
            self.from_pause = old.pause_amount();
        }
        if self.epoch != old.epoch || (!self.playing && self.progress == 0 && old.progress > 0) {
            self.from_progress = self.progress as f32;
            return;
        }
        if self.progress < old.progress {
            self.progress = old.progress;
        }
        if self.progress == old.progress {
            self.observed = old.observed;
            self.from_progress = old.from_progress;
        } else if self.progress > old.progress {
            self.from_progress = old.value();
        }
    }
}

#[cfg(test)]
mod playback_tests {
    use super::*;
    fn voice(progress: u32) -> Voice {
        Voice {
            waveform: Vec::new(),
            observed: std::time::Instant::now(),
            from_progress: 0.,
            from_pause: 1.,
            epoch: 0,
            transition: std::time::Instant::now(),
            duration: 2000,
            playing: true,
            progress,
        }
    }
    #[test]
    fn repeated_samples_do_not_restart_the_clock_or_forecast() {
        let mut old = voice(200);
        old.observed -= std::time::Duration::from_secs(1);
        let mut repeated = voice(200);
        repeated.reconcile(&old);
        assert_eq!(repeated.observed, old.observed);
        assert_eq!(
            repeated.value_after(std::time::Duration::from_secs(30)),
            200.
        );
        let mut next = voice(300);
        next.reconcile(&old);
        assert_eq!(next.value_after(std::time::Duration::ZERO), 200.);
        assert_eq!(
            next.value_after(std::time::Duration::from_millis(100)),
            250.
        );
        assert_eq!(
            next.value_after(std::time::Duration::from_millis(200)),
            300.
        );
    }

    #[test]
    fn stale_samples_cannot_rewind_waveform_but_restart_can() {
        let mut old = voice(400);
        old.from_progress = 400.;
        let mut stale = voice(350);
        stale.reconcile(&old);
        assert_eq!(stale.value_after(std::time::Duration::from_secs(1)), 400.);
        let mut restarted = voice(0);
        restarted.epoch = 1;
        restarted.reconcile(&old);
        assert_eq!(restarted.value_after(std::time::Duration::ZERO), 0.);
    }

    #[test]
    fn reversing_pause_transition_keeps_the_current_opacity() {
        let mut old = voice(0);
        old.from_pause = 0.;
        old.transition -= std::time::Duration::from_millis(50);
        let amount = old.pause_amount();
        let mut paused = voice(0);
        paused.playing = false;
        paused.reconcile(&old);
        assert!((paused.from_pause - amount).abs() < 0.02);
    }
}
