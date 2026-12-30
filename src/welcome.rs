// Derived from Telegram Desktop v7.5.4, intro/intro_step.cpp.
// See LICENSE and LEGAL for the GPL and OpenSSL exception.

#[repr(C)]
pub struct Metrics {
    pub height: i32,
    pub step_height: i32,
    pub min_top: i32,
    pub next_top: i32,
    pub extra: i32,
    pub minimum_height: i32,
    pub full_height: i32,
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_content_top(m: Metrics) -> i32 {
    let top = ((m.height - m.step_height) / 2).max(m.min_top);
    let span = (m.full_height - m.minimum_height).max(1);
    let offset = top + m.next_top + m.extra - m.minimum_height;
    let remaining = 1.0 - (f64::from(offset) / f64::from(span)).clamp(0.0, 1.0);
    top + (remaining * f64::from(m.extra)).round() as i32
}

#[repr(C)]
pub struct Cover {
    pub width: i32,
    pub max_width: i32,
    pub step_width: i32,
    pub minimum_gap: i32,
    pub left_width: i32,
    pub right_width: i32,
    pub height: i32,
    pub top: i32,
    pub plane_width: i32,
    pub plane_offset: i32,
    pub plane_y: i32,
    pub departing: i32,
    pub aspect: i32,
}

#[repr(C)]
#[derive(Debug, PartialEq)]
pub struct Positions {
    pub left: i32,
    pub right: i32,
    pub plane_x: i32,
    pub plane_y: i32,
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_cover(c: Cover) -> Positions {
    let mut left = 0;
    let mut right = 0;
    if c.width < c.max_width {
        let icons = c.left_width + c.right_width;
        let span = (c.max_width - c.step_width).max(1);
        let gap =
            c.minimum_gap + (c.max_width - icons - c.minimum_gap) * (c.width - c.step_width) / span;
        let outside = gap + icons - c.width;
        left = -outside / 2;
        right = -outside - left;
    }
    let mut plane_x = (c.width - c.plane_width) / 2 - c.plane_offset;
    if c.top < 0 {
        let shown = f64::from(c.top + c.height) / f64::from(c.height.max(1));
        let slide =
            |inset: i32, width: i32| (shown * f64::from(inset + width)).round() as i32 - width;
        left = slide(left, c.left_width);
        right = slide(right, c.right_width);
        if c.departing != 0 {
            plane_x -= c.aspect * c.top;
        }
    }
    Positions {
        left,
        right: c.width - right - c.right_width,
        plane_x,
        plane_y: c.top + c.plane_y,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_cover_progress(entering: bool, time: f64) -> f64 {
    let t = time.clamp(0.0, 1.0);
    if entering {
        (1.0 - (t - 1.0).powi(2)).sqrt()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_height_limits() {
        let top = |height| {
            pg_content_top(Metrics {
                height,
                step_height: 406,
                min_top: 76,
                next_top: 266,
                extra: 30,
                minimum_height: 480,
                full_height: 590,
            })
        };
        assert_eq!(top(480), 106);
        assert_eq!(top(600), 127);
        assert_eq!(top(1080), 337);
    }

    #[test]
    fn cover_motion() {
        let mut c = Cover {
            width: 380,
            max_width: 880,
            step_width: 380,
            minimum_gap: 120,
            left_width: 201,
            right_width: 200,
            height: 208,
            top: 0,
            plane_width: 148,
            plane_offset: 50,
            plane_y: 46,
            departing: 1,
            aspect: 1,
        };
        assert_eq!(
            pg_cover(Cover { ..c }),
            Positions {
                left: -70,
                right: 251,
                plane_x: 66,
                plane_y: 46
            }
        );
        c.top = -208;
        assert_eq!(
            pg_cover(c),
            Positions {
                left: -201,
                right: 380,
                plane_x: 274,
                plane_y: -162
            }
        );
        assert_eq!(pg_cover_progress(false, 0.5), 0.5);
        assert!((pg_cover_progress(true, 0.5) - 0.75_f64.sqrt()).abs() < 1e-10);
    }
}
