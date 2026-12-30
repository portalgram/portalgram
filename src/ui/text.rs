use gpui::{Div, TextAlign, TextRun, Window, WrappedLine, div, font, point, prelude::*, px, rgb};
use std::sync::Arc;

pub const LINE_HEIGHT: f32 = 18.;

pub struct Layout {
    lines: Vec<WrappedLine>,
    pub width: f32,
    pub height: f32,
    pub last_x: f32,
    pub last_y: f32,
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
        let run = TextRun {
            len: text.len(),
            font: font("Open Sans"),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let lines = window
            .text_system()
            .shape_text(
                text.to_owned().into(),
                px(font_size),
                &[run],
                Some(px(width)),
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
        Self {
            width: lines
                .iter()
                .map(|line| f32::from(line.width()))
                .fold(0., f32::max),
            last_x: last.map(|p| f32::from(p.x)).unwrap_or(0.),
            last_y: height - line_height,
            height,
            lines,
        }
    }

    pub fn render(self, line_height: f32) -> Div {
        let width = self.width;
        let height = self.height;
        let lines = Arc::new(self.lines);
        div().w(px(width)).h(px(height)).flex_shrink_0().child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let mut origin = bounds.origin;
                    for line in lines.iter() {
                        if line
                            .paint(origin, px(line_height), TextAlign::Left, None, window, cx)
                            .is_err()
                        {
                            break;
                        }
                        origin += point(px(0.), line.size(px(line_height)).height);
                    }
                },
            )
            .size_full(),
        )
    }
}
