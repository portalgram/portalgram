include!(concat!(env!("OUT_DIR"), "/popup_metrics.rs"));

pub fn ease_out_circ(progress: f32) -> f32 {
    let progress = progress.clamp(0., 1.);
    (1. - (progress - 1.).powi(2)).max(0.).sqrt()
}

pub fn frame(elapsed: f32) -> (f32, f32, f32, f32) {
    let progress = (elapsed / (SHOW_MS / 1000.)).clamp(0., 1.);
    let width = START_WIDTH + (1. - START_WIDTH) * ease_out_circ(progress / WIDTH_DURATION);
    let height = START_HEIGHT + (1. - START_HEIGHT) * ease_out_circ(progress / HEIGHT_DURATION);
    let alpha = ease_out_circ(progress / ALPHA_DURATION);
    (width, height, alpha, ease_out_circ(progress))
}

#[cfg(test)]
mod tests {
    #[test]
    fn panel_uses_separate_native_phases_and_preserves_bounds() {
        let start = super::frame(0.);
        assert_eq!((start.0, start.1, start.2), (0.5, 0.3, 0.));
        assert_eq!(super::frame(0.06).2, 1.);
        assert_eq!(super::frame(0.12).0, 1.);
        assert_eq!(super::frame(0.2), (1., 1., 1., 1.));
        for step in 0..200 {
            let a = super::frame(step as f32 / 1000.);
            let b = super::frame((step + 1) as f32 / 1000.);
            assert!(a.0 <= b.0 && a.1 <= b.1 && a.2 <= b.2 && b.0 <= 1. && b.1 <= 1.);
        }
    }
}
