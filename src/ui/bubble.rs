use super::metrics as st;
use gpui::{TextRun, Window, font, px, rgb};
fn run(text: &str) -> TextRun {
    TextRun {
        len: text.len(),
        font: font("Open Sans"),
        color: rgb(0xffffff).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}
pub fn geometry(
    text: &str,
    time: &str,
    available: f32,
    extra_info: f32,
    custom: &[crate::inline_assets::Span],
    window: &Window,
) -> (f32, f32) {
    let width = (available - 22.).min(408.).max(40.);
    let time_width = f32::from(
        window
            .text_system()
            .shape_line(
                time.to_owned().into(),
                px(st::FONT_SIZE),
                &[run(time)],
                None,
            )
            .width(),
    ) + st::DATE_SPACE
        + extra_info
        - st::DATE_DELTA_X;
    let layout = super::text::Layout::with_custom(
        text,
        width,
        st::FONT_SIZE,
        0xffffff,
        super::text::LINE_HEIGHT,
        custom,
        window,
    );
    let inner = layout
        .width
        .max(layout.last_x + time_width)
        .ceil()
        .min(width);
    let extra = if layout.last_x + time_width > inner {
        super::text::LINE_HEIGHT
    } else {
        0.
    };
    (inner + 22., layout.height + 16. + extra)
}

pub struct Group {
    pub date: i64,
    pub sender: u64,
    pub forwarded: bool,
    pub eligible: bool,
    pub day: i64,
    pub topic: i64,
}
pub fn attached(previous: Option<&Group>, current: Option<&Group>) -> bool {
    let (Some(a), Some(b)) = (previous, current) else {
        return false;
    };
    a.eligible
        && b.eligible
        && a.day == b.day
        && a.topic == b.topic
        && (a.date - b.date).abs() < 900
        && a.sender == b.sender
        && a.forwarded == b.forwarded
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_groups_follow_sender_forwarding_day_and_time() {
        let a = Group {
            date: 1000,
            sender: 42,
            forwarded: false,
            eligible: true,
            day: 1,
            topic: 0,
        };
        let mut b = Group {
            date: 1899,
            sender: 42,
            forwarded: false,
            eligible: true,
            day: 1,
            topic: 0,
        };
        assert!(attached(Some(&a), Some(&b)));
        b.date = 1900;
        assert!(!attached(Some(&a), Some(&b)));
        b.date = 1001;
        b.forwarded = true;
        assert!(!attached(Some(&a), Some(&b)));
        b.forwarded = false;
        b.day = 2;
        assert!(!attached(Some(&a), Some(&b)));
    }
}
