// https://github.com/telegramdesktop/tdesktop/blob/be80088b699f1e9e3f1a1c1f9cc7302d97978441/Telegram/SourceFiles/ui/grouped_layout.cpp
use super::layout::Rect;

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x: x as f32,
        y: y as f32,
        width: width as f32,
        height: height as f32,
    }
}

pub fn layout(sizes: &[(u32, u32)], width: u32, minimum: u32, spacing: u32) -> Vec<Rect> {
    let ratios = sizes
        .iter()
        .map(|(w, h)| f64::from((*w).max(1)) / f64::from((*h).max(1)))
        .collect::<Vec<_>>();
    let count = ratios.len();
    if count == 0 || count > 10 {
        return Vec::new();
    }
    let w = f64::from(width.max(1));
    let m = f64::from(minimum);
    let s = f64::from(spacing);
    let average = (ratios.iter().sum::<f64>() + 1.) / count as f64;
    let proportions = ratios
        .iter()
        .map(|ratio| {
            if *ratio > 1.2 {
                'w'
            } else if *ratio < 0.8 {
                'n'
            } else {
                'q'
            }
        })
        .collect::<String>();
    let r = &ratios;
    if count == 1 {
        return vec![rect(
            0.,
            0.,
            w,
            (f64::from(sizes[0].1.max(1)) * w / f64::from(sizes[0].0.max(1)))
                .floor()
                .max(1.),
        )];
    }
    if count >= 5 || r.iter().any(|ratio| *ratio > 2.) {
        return complex(r, average, w, m, s);
    }
    let result = match count {
        2 if proportions == "ww" && average > 1.4 && r[1] - r[0] < 0.2 => {
            let h = (w / r[0]).min(w / r[1]).min((w - s) / 2.).round();
            vec![rect(0., 0., w, h), rect(0., h + s, w, h)]
        }
        2 if proportions == "ww" || proportions == "qq" => {
            let a = ((w - s) / 2.).floor();
            let h = (a / r[0]).min(a / r[1]).min(w).round();
            vec![rect(0., 0., a, h), rect(a + s, 0., a, h)]
        }
        2 => {
            let b = ((0.4 * (w - s)).max((w - s) / r[0] / (1. / r[0] + 1. / r[1])))
                .round()
                .min(w - s - (m * 1.5).round());
            let a = w - b - s;
            let h = w.min((a / r[0]).min(b / r[1]).round());
            vec![rect(0., 0., a, h), rect(a + s, 0., b, h)]
        }
        3 if proportions.starts_with('n') => {
            let c = ((w - s) / 2.).min(r[1] * (w - s) / (r[2] + r[1])).round();
            let b = w - c - s;
            let right = m.max(((w - s) / 2.).min(c * r[2]).min(b * r[1]).round());
            let left = (w * r[0]).round().min(w - s - right);
            vec![
                rect(0., 0., left, w),
                rect(left + s, 0., right, b),
                rect(left + s, b + s, right, c),
            ]
        }
        3 => {
            let a = (w / r[0]).min((w - s) * 0.66).round();
            let b = ((w - s) / 2.).floor();
            let h = (w - a - s).min((b / r[1]).min(b / r[2]).round());
            vec![
                rect(0., 0., w, a),
                rect(0., a + s, b, h),
                rect(b + s, a + s, w - b - s, h),
            ]
        }
        4 if proportions.starts_with('w') => {
            let a = (w / r[0]).min((w - s) * 0.66).round();
            let h = ((w - 2. * s) / (r[1] + r[2] + r[3])).round();
            let b = m.max(((w - 2. * s) * 0.4).min(h * r[1]).round());
            let d = m.max((w - 2. * s) * 0.33).max(h * r[3]).round();
            let c = w - b - d - 2. * s;
            let h = (w - a - s).min(h);
            vec![
                rect(0., 0., w, a),
                rect(0., a + s, b, h),
                rect(b + s, a + s, c, h),
                rect(b + c + 2. * s, a + s, d, h),
            ]
        }
        4 => {
            let a = (w * r[0]).min((w - s) * 0.6).round();
            let right = ((w - 2. * s) / (1. / r[1] + 1. / r[2] + 1. / r[3])).round();
            let h0 = (right / r[1]).round();
            let h1 = (right / r[2]).round();
            let h2 = w - h0 - h1 - 2. * s;
            let right = m.max((w - a - s).min(right));
            vec![
                rect(0., 0., a, w),
                rect(a + s, 0., right, h0),
                rect(a + s, h0 + s, right, h1),
                rect(a + s, h0 + h1 + 2. * s, right, h2),
            ]
        }
        _ => Vec::new(),
    };
    if result
        .iter()
        .any(|rect| rect.width <= 0. || rect.height <= 0.)
    {
        complex(r, average, w, m, s)
    } else {
        result
    }
}

fn complex(ratios: &[f64], average: f64, width: f64, minimum: f64, spacing: f64) -> Vec<Rect> {
    let ratios = ratios
        .iter()
        .map(|ratio| {
            if average > 1.1 {
                ratio.clamp(1., 2.75)
            } else {
                ratio.clamp(0.6667, 1.)
            }
        })
        .collect::<Vec<_>>();
    let count = ratios.len();
    let mut attempts = Vec::<Vec<usize>>::new();
    for first in 1..count {
        let second = count - first;
        if first <= 3 && second <= 3 {
            attempts.push(vec![first, second]);
        }
    }
    for first in 1..count - 1 {
        for second in 1..count - first {
            let third = count - first - second;
            if first <= 3 && second <= if average < 0.85 { 4 } else { 3 } && third <= 3 {
                attempts.push(vec![first, second, third]);
            }
        }
    }
    for first in 1..count - 1 {
        for second in 1..count - first {
            for third in 1..count - first - second {
                let fourth = count - first - second - third;
                if first <= 3 && second <= 3 && third <= 3 && fourth <= 3 {
                    attempts.push(vec![first, second, third, fourth]);
                }
            }
        }
    }
    let heights = |counts: &[usize]| {
        let mut offset = 0;
        counts
            .iter()
            .map(|count| {
                let sum = ratios[offset..offset + count].iter().sum::<f64>();
                offset += count;
                (width - (*count as f64 - 1.) * spacing) / sum
            })
            .collect::<Vec<_>>()
    };
    let score = |counts: &[usize]| {
        let h = heights(counts);
        let total = h.iter().sum::<f64>() + spacing * (counts.len() as f64 - 1.);
        let bad1 = if h.iter().any(|h| *h < minimum) {
            1.5
        } else {
            1.
        };
        let bad2 = if counts.windows(2).any(|pair| pair[0] > pair[1]) {
            1.5
        } else {
            1.
        };
        (total - (width as u32 * 4 / 3) as f64).abs() * bad1 * bad2
    };
    let Some(counts) = attempts.iter().min_by(|a, b| score(a).total_cmp(&score(b))) else {
        return Vec::new();
    };
    let heights = heights(counts);
    let mut result = Vec::new();
    let mut index = 0;
    let mut y = 0.;
    for (count, h) in counts.iter().zip(heights) {
        let height = h.round();
        let mut x = 0.;
        for col in 0..*count {
            let w = if col == *count - 1 {
                width - x
            } else {
                (ratios[index] * h).round()
            };
            result.push(rect(x, y, w, height));
            x += w + spacing;
            index += 1;
        }
        y += height + spacing;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_equal_photos_follow_original_integer_spacing() {
        assert_eq!(
            layout(&[(800, 800), (800, 800)], 430, 100, 4),
            vec![rect(0., 0., 213., 213.), rect(217., 0., 213., 213.)]
        );
    }

    #[test]
    fn album_tiles_do_not_overlap_at_supported_counts() {
        for count in 2..=10 {
            let sizes = (0..count)
                .map(|i| (300 + i * 71, 200 + i * 33))
                .collect::<Vec<_>>();
            let tiles = layout(&sizes, 430, 100, 4);
            assert_eq!(tiles.len(), count as usize);
            for (i, a) in tiles.iter().enumerate() {
                assert!(a.width > 0. && a.height > 0. && a.x + a.width <= 430.);
                for b in &tiles[i + 1..] {
                    assert!(
                        a.x + a.width <= b.x
                            || b.x + b.width <= a.x
                            || a.y + a.height <= b.y
                            || b.y + b.height <= a.y
                    );
                }
            }
        }
    }
}
