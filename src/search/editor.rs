use super::*;

impl Welcome {
    pub(crate) fn dialog_search_key(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = &event.keystroke;
        if key.modifiers.control && key.key == "f" {
            self.begin_chat_search();
            return true;
        }
        if key.modifiers.control && key.key == "k" {
            self.clear_dialog_search();
            self.login.search_focused = true;
            return true;
        }
        if !self.login.search_focused {
            return false;
        }
        self.search.cursor = self.search.cursor.min(self.login.search.len());
        if !self.login.search.is_char_boundary(self.search.cursor) {
            self.search.cursor = self.login.search.len();
        }
        match key.key.as_str() {
            "escape" => {
                if self.search.active(&self.login.search) {
                    self.clear_dialog_search();
                } else {
                    self.login.search_focused = false;
                }
                return true;
            }
            "enter" => {
                if let Some(index) = self.search.selected.or_else(|| {
                    self.search
                        .snapshot
                        .as_ref()
                        .and_then(|s| s.rows.iter().position(|r| !matches!(r.kind, 6 | 7 | 9)))
                }) {
                    self.choose_search_row(index);
                }
                return true;
            }
            "up" | "down" => {
                if let Some(snapshot) = &self.search.snapshot {
                    let indexes = snapshot
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| !matches!(r.kind, 6 | 9))
                        .map(|(i, _)| i)
                        .collect::<Vec<_>>();
                    if !indexes.is_empty() {
                        let current = self
                            .search
                            .selected
                            .and_then(|selected| indexes.iter().position(|i| *i == selected));
                        let next = if key.key == "down" {
                            current.map_or(0, |i| (i + 1).min(indexes.len() - 1))
                        } else {
                            current.unwrap_or(indexes.len()).saturating_sub(1)
                        };
                        let index = indexes[next];
                        self.search.selected = Some(index);
                        let y = snapshot.rows[..index]
                            .iter()
                            .map(|r| {
                                if r.kind == 9 {
                                    st::SEARCH_SECTION_HEIGHT
                                } else {
                                    st::SEARCH_ROW_HEIGHT
                                }
                            })
                            .sum::<f32>();
                        self.search.scroll.set_offset(gpui::point(
                            px(0.),
                            px(-y.min(f32::from(self.search.scroll.max_offset().y))),
                        ));
                    }
                }
                return true;
            }
            "a" if key.modifiers.control => {
                self.search.select_all = true;
                return true;
            }
            "c" | "x" if key.modifiers.control => {
                if self.search.select_all {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                        self.login.search.clone(),
                    ));
                    if key.key == "x" {
                        self.login.search.clear();
                        self.search.cursor = 0;
                        self.search.select_all = false;
                    }
                }
                return true;
            }
            "left" | "home" => {
                self.search.cursor = if key.key == "home" || self.search.select_all {
                    0
                } else {
                    self.login.search[..self.search.cursor]
                        .char_indices()
                        .last()
                        .map_or(0, |(i, _)| i)
                };
                self.search.select_all = false;
                return true;
            }
            "right" | "end" => {
                self.search.cursor = if key.key == "end" || self.search.select_all {
                    self.login.search.len()
                } else {
                    self.login.search[self.search.cursor..]
                        .chars()
                        .next()
                        .map_or(self.search.cursor, |c| self.search.cursor + c.len_utf8())
                };
                self.search.select_all = false;
                return true;
            }
            _ => {}
        }
        if matches!(key.key.as_str(), "backspace" | "delete") {
            if self.search.select_all {
                self.login.search.clear();
                self.search.cursor = 0;
            } else if key.key == "backspace" && self.search.cursor > 0 {
                let from = self.login.search[..self.search.cursor]
                    .char_indices()
                    .last()
                    .unwrap()
                    .0;
                self.login
                    .search
                    .replace_range(from..self.search.cursor, "");
                self.search.cursor = from;
            } else if key.key == "delete" && self.search.cursor < self.login.search.len() {
                self.login.search.remove(self.search.cursor);
            }
            self.search.select_all = false;
            return true;
        }
        let value = if key.modifiers.control && key.key == "v" {
            cx.read_from_clipboard().and_then(|c| c.text())
        } else if !key.modifiers.control && !key.modifiers.alt {
            key.key_char.clone()
        } else {
            None
        };
        if let Some(value) = value {
            if self.search.select_all {
                self.login.search.clear();
                self.search.cursor = 0;
                self.search.select_all = false;
            }
            for ch in value.chars().filter(|c| !c.is_control()) {
                if self.login.search.len() + ch.len_utf8() > 512 {
                    break;
                }
                self.login.search.insert(self.search.cursor, ch);
                self.search.cursor += ch.len_utf8();
            }
        }
        true
    }
}
