use super::*;
impl Welcome {
    pub(crate) fn picker_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.picker.shown {
            return false;
        }
        let key = &event.keystroke;
        if key.key == "escape" {
            if self.picker.variants.take().is_none() {
                if !self.picker.query.is_empty() {
                    self.picker.query.clear();
                    self.picker.cursor = 0;
                } else {
                    self.picker.close();
                }
            }
            return true;
        }
        if key.modifiers.control && matches!(key.key.as_str(), "f" | "k") {
            self.picker.focused = false;
            return false;
        }
        if !self.picker.focused {
            return false;
        }
        let state = &mut self.picker;
        state.cursor = state.cursor.min(state.query.len());
        if !state.query.is_char_boundary(state.cursor) {
            state.cursor = state.query.len();
        }
        match key.key.as_str() {
            "a" if key.modifiers.control => {
                state.select_all = true;
                return true;
            }
            "c" | "x" if key.modifiers.control => {
                if state.select_all {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(state.query.clone()));
                    if key.key == "x" {
                        state.query.clear();
                        state.cursor = 0;
                        state.select_all = false;
                    }
                }
                return true;
            }
            "left" | "home" => {
                state.cursor = if key.key == "home" || state.select_all {
                    0
                } else {
                    state.query[..state.cursor]
                        .char_indices()
                        .last()
                        .map_or(0, |(i, _)| i)
                };
                state.select_all = false;
                return true;
            }
            "right" | "end" => {
                state.cursor = if key.key == "end" || state.select_all {
                    state.query.len()
                } else {
                    state.query[state.cursor..]
                        .chars()
                        .next()
                        .map_or(state.cursor, |c| state.cursor + c.len_utf8())
                };
                state.select_all = false;
                return true;
            }
            "backspace" | "delete" => {
                if state.select_all {
                    state.query.clear();
                    state.cursor = 0;
                } else if key.key == "backspace" && state.cursor > 0 {
                    let start = state.query[..state.cursor].char_indices().last().unwrap().0;
                    state.query.replace_range(start..state.cursor, "");
                    state.cursor = start;
                } else if key.key == "delete" && state.cursor < state.query.len() {
                    state.query.remove(state.cursor);
                }
                state.select_all = false;
                return true;
            }
            _ => {}
        }
        let value = if key.modifiers.control && key.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else if !key.modifiers.control && !key.modifiers.alt {
            key.key_char.clone()
        } else {
            None
        };
        if let Some(value) = value {
            if state.select_all {
                state.query.clear();
                state.cursor = 0;
                state.select_all = false;
            }
            for ch in value.chars().filter(|c| !c.is_control()) {
                if state.query.len() + ch.len_utf8() > 256 {
                    break;
                }
                state.query.insert(state.cursor, ch);
                state.cursor += ch.len_utf8();
            }
        }
        true
    }
}
