#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub fn message(width: u32, height: u32, available: f32, maximum: f32, minimum: f32) -> Rect {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    let bound = maximum.min(available.max(1.));
    let scale = (bound / width).min(bound / height).min(1.);
    Rect {
        x: 0.,
        y: 0.,
        width: (width * scale).round().max(minimum.min(bound)),
        height: (height * scale).round().max(minimum.min(bound)),
    }
}

pub fn viewer(
    width: u32,
    height: u32,
    outer: (f32, f32),
    video: bool,
    controls: f32,
    margin: f32,
) -> Rect {
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    let bottom = if video { controls + 2. * margin } else { 0. };
    let top = margin.min((outer.1 - height - bottom).max(0.)).min(bottom);
    let available = (outer.1 - bottom - top).max(1.);
    let scale = (outer.0.max(1.) / width).min(available / height).min(1.);
    let w = (width * scale).round();
    let h = (height * scale).round();
    Rect {
        x: ((outer.0 - w) / 2.).floor(),
        y: (top + (available - h) / 2.).floor(),
        width: w,
        height: h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_media_limits_keep_portrait_and_panorama_inside() {
        assert_eq!(message(1920, 1080, 430., 430., 100.).width, 430.);
        assert_eq!(message(1080, 1920, 430., 430., 100.).height, 430.);
        assert_eq!(message(4000, 100, 430., 430., 100.).height, 100.);
        assert!(message(0, 0, 50., 430., 100.).width <= 50.);
    }

    #[test]
    fn viewer_never_upscales_small_photo_and_reserves_video_controls() {
        assert_eq!(
            viewer(100, 80, (800., 600.), false, 72., 6.),
            Rect {
                x: 350.,
                y: 260.,
                width: 100.,
                height: 80.
            }
        );
        let video = viewer(1080, 1920, (800., 600.), true, 72., 6.);
        assert!(video.y + video.height <= 516.);
        assert!(video.width / video.height > 0.55);
    }
}
