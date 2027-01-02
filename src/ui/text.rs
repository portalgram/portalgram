use gpui::{
    App, Bounds, Div, FontWeight, Pixels, Point, TextAlign, TextRun, Window, WrappedLine, div,
    font, point, prelude::*, px, rgb, size,
};
use std::sync::Arc;

pub const LINE_HEIGHT: f32 = 18.;
struct Slot {
    offset: usize,
    id: Option<u16>,
    custom: Option<u64>,
}
pub struct Layout {
    lines: Vec<WrappedLine>,
    emoji: Vec<(u16, Point<Pixels>)>,
    custom: Vec<(u64, Option<u16>, Point<Pixels>)>,
    color: u32,
    pub width: f32,
    pub height: f32,
    pub last_x: f32,
    pub last_y: f32,
}
#[cfg(test)]
fn prepare(
    text: &str,
    font_size: f32,
    color: u32,
    bold: bool,
) -> (String, Vec<TextRun>, Vec<Slot>) {
    prepare_custom(text, font_size, color, bold, &[])
}
fn prepare_custom(
    text: &str,
    font_size: f32,
    color: u32,
    bold: bool,
    custom: &[crate::inline_assets::Span],
) -> (String, Vec<TextRun>, Vec<Slot>) {
    let mut shaped = String::new();
    let mut runs = Vec::<TextRun>::new();
    let mut slots = Vec::new();
    let mut offset = 0;
    let mut normal = font("Open Sans");
    normal.weight = if bold {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::NORMAL
    };
    let slot_font = font(format!(
        "PortalGram Emoji Slots {}",
        font_size.round().clamp(8., 32.) as u8
    ));
    while offset < text.len() {
        let span = custom.iter().find(|s| s.start == offset);
        let (mut length, id) = match crate::emoji::catalog().find(&text[offset..]) {
            Some((id, length)) => (length, Some(id)),
            None => (text[offset..].chars().next().unwrap().len_utf8(), None),
        };
        if let Some(span) = span {
            length = span.end - span.start;
        }
        let start = shaped.len();
        if id.is_some() || span.is_some() {
            slots.push(Slot {
                offset: start,
                id,
                custom: span.map(|s| s.document),
            });
            shaped.push('\u{fffc}');
        } else {
            shaped.push_str(&text[offset..offset + length]);
        }
        let current = if id.is_some() || span.is_some() {
            slot_font.clone()
        } else {
            normal.clone()
        };
        let run_length = shaped.len() - start;
        if let Some(last) = runs.last_mut().filter(|r| r.font == current) {
            last.len += run_length;
        } else {
            runs.push(TextRun {
                len: run_length,
                font: current,
                color: rgb(color).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            });
        }
        offset += length;
    }
    (shaped, runs, slots)
}
impl Layout {
    pub fn new(
        text: &str,
        width: f32,
        font_size: f32,
        color: u32,
        line_height: f32,
        window: &Window,
    ) -> Self {
        Self::styled(text, width, font_size, color, line_height, false, window)
    }
    fn styled(
        text: &str,
        width: f32,
        font_size: f32,
        color: u32,
        line_height: f32,
        bold: bool,
        window: &Window,
    ) -> Self {
        Self::styled_custom(
            text,
            width,
            font_size,
            color,
            line_height,
            bold,
            &[],
            window,
        )
    }
    pub(crate) fn with_custom(
        text: &str,
        width: f32,
        font_size: f32,
        color: u32,
        line_height: f32,
        custom: &[crate::inline_assets::Span],
        window: &Window,
    ) -> Self {
        Self::styled_custom(
            text,
            width,
            font_size,
            color,
            line_height,
            false,
            custom,
            window,
        )
    }
    fn styled_custom(
        text: &str,
        width: f32,
        font_size: f32,
        color: u32,
        line_height: f32,
        bold: bool,
        custom: &[crate::inline_assets::Span],
        window: &Window,
    ) -> Self {
        let (shaped, runs, slots) = prepare_custom(text, font_size, color, bold, custom);

        let lines = window
            .text_system()
            .shape_text(
                shaped.into(),
                px(font_size),
                &runs,
                Some(px(width.max(1.))),
                None,
            )
            .unwrap_or_default()
            .into_iter()
            .collect::<Vec<_>>();
        let height = lines
            .iter()
            .map(|line| f32::from(line.size(px(line_height)).height))
            .sum::<f32>()
            .max(line_height);
        let last = lines
            .last()
            .and_then(|line| line.position_for_index(line.len(), px(line_height)));
        let mut emoji = Vec::new();
        let mut custom = Vec::new();
        let mut offset = 0;
        let mut y = 0.;
        let advance = 20. * font_size / font_size.round().clamp(8., 32.);
        for line in &lines {
            for slot in slots
                .iter()
                .filter(|slot| slot.offset >= offset && slot.offset + 3 <= offset + line.len())
            {
                if let Some(p) = line.position_for_index(slot.offset - offset + 3, px(line_height))
                {
                    let at = point(
                        p.x - px(advance) + px(1.),
                        p.y + px(y + (line_height - 18.) / 2.),
                    );
                    if let Some(document) = slot.custom {
                        custom.push((document, slot.id, at));
                    } else if let Some(id) = slot.id {
                        emoji.push((id, at));
                    }
                }
            }
            offset += line.len() + 1;
            y += f32::from(line.size(px(line_height)).height);
        }
        Self {
            color,
            width: lines
                .iter()
                .map(|line| f32::from(line.width()))
                .fold(0., f32::max),
            last_x: last.map(|p| f32::from(p.x)).unwrap_or(0.),
            last_y: height - line_height,
            height,
            lines,
            emoji,
            custom,
        }
    }
    pub(crate) fn paint(
        &self,
        origin: Point<Pixels>,
        line_height: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut at = origin;
        for line in &self.lines {
            if line
                .paint(at, px(line_height), TextAlign::Left, None, window, cx)
                .is_err()
            {
                return;
            }
            at += point(px(0.), line.size(px(line_height)).height);
        }
        for &(id, position) in &self.emoji {
            crate::emoji::paint(
                id,
                Bounds::new(origin + position, size(px(18.), px(18.))),
                window,
            );
        }
    }
    pub(crate) fn render_custom(self, line_height: f32, cx: &mut App) -> Div {
        let custom = self.custom.clone();
        let color = self.color;
        let mut body = self.render(line_height).relative();
        for (document, fallback, at) in custom {
            body = body.child(
                crate::inline_assets::colored_element(document, fallback, 18., color, cx)
                    .absolute()
                    .left(at.x)
                    .top(at.y),
            );
        }
        body
    }
    pub fn render(self, line_height: f32) -> Div {
        let width = self.width;
        let height = self.height;
        let layout = Arc::new(self);
        div().w(px(width)).h(px(height)).flex_shrink_0().child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| layout.paint(bounds.origin, line_height, window, cx),
            )
            .size_full(),
        )
    }
}
pub fn single_line(text: String, font_size: f32, color: u32, bold: bool) -> Div {
    div().w_full().h(px(LINE_HEIGHT)).overflow_hidden().child(
        gpui::canvas(
            move |bounds, window, _| {
                let mut layout = Layout::styled(
                    &text,
                    1_000_000.,
                    font_size,
                    color,
                    LINE_HEIGHT,
                    bold,
                    window,
                );
                if layout.width > f32::from(bounds.size.width) {
                    let mut ends = vec![0];
                    let mut offset = 0;
                    while offset < text.len() {
                        offset += crate::emoji::catalog()
                            .find(&text[offset..])
                            .map(|(_, n)| n)
                            .unwrap_or_else(|| text[offset..].chars().next().unwrap().len_utf8());
                        ends.push(offset);
                    }
                    let mut low = 0;
                    let mut high = ends.len();
                    while low + 1 < high {
                        let mid = (low + high) / 2;
                        let test = Layout::styled(
                            &format!("{}…", &text[..ends[mid]]),
                            1_000_000.,
                            font_size,
                            color,
                            LINE_HEIGHT,
                            bold,
                            window,
                        );
                        if test.width <= f32::from(bounds.size.width) {
                            low = mid;
                        } else {
                            high = mid;
                        }
                    }
                    layout = Layout::styled(
                        &format!("{}…", &text[..ends[low]]),
                        1_000_000.,
                        font_size,
                        color,
                        LINE_HEIGHT,
                        bold,
                        window,
                    );
                }
                layout
            },
            |bounds, layout, window, cx| layout.paint(bounds.origin, LINE_HEIGHT, window, cx),
        )
        .size_full(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placeholders_never_contain_system_emoji() {
        let (text, runs, slots) = prepare("a 😀😃😄😁\n👩🏽‍💻 🇷🇺", 13., 0xffffff, false);
        assert_eq!(slots.len(), 6);
        assert_eq!(text.chars().filter(|c| *c == '\u{fffc}').count(), 6);
        assert_eq!(runs.iter().map(|r| r.len).sum::<usize>(), text.len());
        assert!(!text.contains('😀'));
    }
    #[test]
    fn ascii_text_is_unchanged() {
        let (text, runs, slots) = prepare("Hello\nworld", 13., 0xffffff, false);
        assert_eq!(text, "Hello\nworld");
        assert_eq!(runs.len(), 1);
        assert!(slots.is_empty());
    }
}
