use super::preferences::{Kind, Preference};
use crate::Welcome;
mod view;
use std::time::Instant;

pub struct Dialog {
    epoch: u64,
    mode: String,
    rows: Vec<Preference>,
    selected: String,
    previous: String,
    selected_at: Instant,
    query: String,
    query_sent: String,
    query_changed: Instant,
    opened: Instant,
    closing: Option<Instant>,
    scroll: gpui::ScrollHandle,
    field: usize,
    fields: [String; 3],
    field_replace: bool,
    drum_from: f32,
    drum_drag: Option<(f32, f32)>,
}
impl Dialog {
    fn decode(data: &str, old: Option<&Self>) -> Option<Self> {
        let rows =
            super::preferences::decode(data, old.map(|d| d.rows.as_slice()).unwrap_or_default())?;
        let epoch = rows.iter().find(|r| r.id == "epoch")?;
        let (epoch, mode) = (epoch.title.parse().ok()?, epoch.details.clone());
        if !matches!(
            mode.as_str(),
            "tone" | "mute" | "custom_mute" | "candidates" | "closed"
        ) {
            return None;
        }
        let selected = rows
            .iter()
            .find(|r| r.kind == Kind::Radio && r.value == 1)
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let now = Instant::now();
        let fields = std::array::from_fn(|i| {
            rows.iter()
                .find(|r| r.id == ["days", "hours", "minutes"][i])
                .map(|r| r.value.to_string())
                .unwrap_or_default()
        });
        let mut dialog = Self {
            epoch,
            mode,
            rows,
            previous: selected.clone(),
            selected,
            selected_at: now - std::time::Duration::from_secs(1),
            query: String::new(),
            query_sent: String::new(),
            query_changed: now,
            opened: now,
            closing: None,
            scroll: gpui::ScrollHandle::new(),
            field: 0,
            fields,
            field_replace: true,
            drum_from: 0.,
            drum_drag: None,
        };
        if let Some(old) = old.filter(|d| d.epoch == epoch) {
            dialog.field = old.field;
            dialog.fields = old.fields.clone();
            dialog.field_replace = old.field_replace;
            dialog.drum_from = old.drum_from;
            dialog.drum_drag = old.drum_drag;
            dialog.previous = old.previous.clone();
            dialog.selected_at = old.selected_at;
            let old_authoritative = old
                .rows
                .iter()
                .find(|r| r.kind == Kind::Radio && r.value == 1)
                .map(|r| r.id.as_str());
            let new_authoritative = dialog
                .rows
                .iter()
                .find(|r| r.kind == Kind::Radio && r.value == 1)
                .map(|r| r.id.as_str());
            if old_authoritative == new_authoritative
                && dialog
                    .rows
                    .iter()
                    .any(|r| r.kind == Kind::Radio && r.id == old.selected)
            {
                dialog.selected = old.selected.clone();
            }
            if dialog.selected != old.selected {
                dialog.previous = old.selected.clone();
                dialog.selected_at = Instant::now();
            }
            dialog.query = old.query.clone();
            dialog.query_sent = old.query_sent.clone();
            dialog.query_changed = old.query_changed;
            dialog.opened = old.opened;
            dialog.closing = old.closing;
            dialog.scroll = old.scroll.clone();
        }
        Some(dialog)
    }
    fn label(&self, id: &str) -> String {
        self.rows
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.title.clone())
            .unwrap_or_default()
    }
    fn visible(&self) -> bool {
        self.closing.is_none_or(|t| t.elapsed().as_secs_f32() < 0.2)
    }
    fn select(&mut self, id: &str) {
        if self.selected != id
            && self
                .rows
                .iter()
                .any(|r| r.kind == Kind::Radio && r.id == id)
        {
            if self.mode == "mute" {
                self.drum_from = self.drum_position();
            }
            self.previous = self.selected.clone();
            self.selected = id.into();
            self.selected_at = Instant::now();
        }
    }
    fn duration_seconds(&self) -> u32 {
        let values = self
            .fields
            .each_ref()
            .map(|s| s.parse::<u32>().unwrap_or(0));
        values[0].min(31) * 86400 + values[1].min(23) * 3600 + values[2].min(59) * 60
    }
    fn drum_position(&self) -> f32 {
        if self.drum_drag.is_some() {
            return self.drum_from;
        }
        let target = self.selected.parse::<f32>().unwrap_or(0.);
        self.drum_from
            + (target - self.drum_from) * (self.selected_at.elapsed().as_secs_f32() / 0.2).min(1.)
    }
    fn command(&self, action: &str, value: &str) -> String {
        format!("notification:dialog:{}|{action}|{value}", self.epoch)
    }
}
impl Welcome {
    pub(crate) fn sync_notification_dialog(&mut self) {
        if let Some(peer) = self.login.notification_profile.take() {
            self.open_user_profile(peer);
        }
        let type_scope = if let super::Page::NotificationType(index) = self.settings.page {
            Some(super::notification_type::scope(index))
        } else {
            None
        };
        if !self.settings.shown || type_scope.is_none() {
            if let Some(d) = self.settings.notification_dialog.take() {
                self.settings.notification_dialog_closed =
                    self.settings.notification_dialog_closed.max(d.epoch);
            }
            self.login.notification_dialog_rows = None;
            return;
        }
        if let Some(data) = self.login.notification_dialog_rows.take() {
            if let Some(dialog) = Dialog::decode(&data, self.settings.notification_dialog.as_ref())
            {
                if dialog.epoch >= self.settings.notification_dialog_epoch
                    && (dialog.mode == "closed"
                        || (dialog.epoch > self.settings.notification_dialog_closed
                            && Some(dialog.label("scope").as_str()) == type_scope))
                {
                    self.settings.notification_dialog_epoch = dialog.epoch;
                    if dialog.mode == "closed" {
                        if let Some(current) = self.settings.notification_dialog.as_mut() {
                            current.closing = Some(Instant::now());
                        }
                    } else {
                        self.settings.notification_dialog = Some(dialog);
                    }
                }
            }
        }
        if let Some(dialog) = self
            .settings
            .notification_dialog
            .as_mut()
            .filter(|d| d.mode == "candidates" && d.closing.is_none())
        {
            if dialog.query != dialog.query_sent
                && dialog.query_changed.elapsed().as_millis() >= 300
            {
                dialog.query_sent = dialog.query.clone();
                let hex = dialog
                    .query
                    .as_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                self.login
                    .command(&format!("notification:query:{}|{hex}", dialog.epoch));
            }
        }
    }
    fn close_notification_dialog(&mut self, save: bool) {
        self.settings.preference_drag = None;
        if let Some(dialog) = self
            .settings
            .notification_dialog
            .as_mut()
            .filter(|d| d.closing.is_none())
        {
            if save && dialog.selected.is_empty() && dialog.mode != "custom_mute" {
                return;
            }
            let value = if dialog.mode == "custom_mute" {
                dialog.duration_seconds().to_string()
            } else {
                dialog.selected.clone()
            };
            self.login
                .command(&dialog.command(if save { "save" } else { "cancel" }, &value));
            self.settings.notification_dialog_closed =
                self.settings.notification_dialog_closed.max(dialog.epoch);
            dialog.closing = Some(Instant::now());
        }
    }
    pub(crate) fn notification_dialog_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        cx: &mut gpui::Context<Self>,
    ) -> bool {
        if self.context.visible() {
            return false;
        }
        let Some(dialog) = self
            .settings
            .notification_dialog
            .as_mut()
            .filter(|d| d.visible())
        else {
            return false;
        };
        if dialog.closing.is_some() {
            return true;
        }
        if event.keystroke.modifiers.control && event.keystroke.key == "v" {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                if dialog.mode == "custom_mute" {
                    let digits = text
                        .chars()
                        .filter(char::is_ascii_digit)
                        .take(2)
                        .collect::<String>();
                    dialog.fields[dialog.field] = digits
                        .parse::<u16>()
                        .unwrap_or(0)
                        .min([31, 23, 59][dialog.field])
                        .to_string();
                    dialog.field_replace = true;
                    self.login.command(
                        &dialog.command("preview", &dialog.duration_seconds().to_string()),
                    );
                } else if dialog.mode == "candidates" {
                    dialog
                        .query
                        .push_str(&text.chars().filter(|c| !c.is_control()).collect::<String>());
                    while dialog.query.len() > 256 {
                        dialog.query.pop();
                    }
                    dialog.query_changed = Instant::now();
                    self.schedule_notification_query(cx);
                }
            }
            return true;
        }
        if dialog.mode == "custom_mute"
            && !matches!(event.keystroke.key.as_str(), "escape" | "enter")
        {
            match event.keystroke.key.as_str() {
                "tab" | "right" => {
                    dialog.field = (dialog.field
                        + if event.keystroke.modifiers.shift {
                            2
                        } else {
                            1
                        })
                        % 3;
                    dialog.field_replace = true;
                }
                "left" => {
                    dialog.field = (dialog.field + 2) % 3;
                    dialog.field_replace = true;
                }
                "backspace" => {
                    dialog.fields[dialog.field].pop();
                    dialog.field_replace = false;
                }
                "up" | "down" => {
                    let current = dialog.fields[dialog.field].parse::<i32>().unwrap_or(0);
                    let step = if dialog.field == 2 { 10 } else { 1 };
                    let direction = if event.keystroke.key == "up" { 1 } else { -1 };
                    dialog.fields[dialog.field] = (current + step * direction)
                        .clamp(0, [31, 23, 59][dialog.field])
                        .to_string();
                    dialog.field_replace = true;
                }
                _ => {
                    if let Some(ch) = event
                        .keystroke
                        .key_char
                        .as_ref()
                        .and_then(|s| s.chars().next())
                        .filter(char::is_ascii_digit)
                    {
                        let field = dialog.field;
                        let mut next = if dialog.field_replace {
                            String::new()
                        } else {
                            dialog.fields[field].clone()
                        };
                        next.push(ch);
                        if next.parse::<u16>().is_ok_and(|n| n <= [31, 23, 59][field]) {
                            dialog.fields[field] = next;
                            dialog.field_replace = false;
                        } else if field < 2 {
                            dialog.field += 1;
                            dialog.fields[dialog.field] = ch.to_string();
                            dialog.field_replace = false;
                        }
                    }
                }
            }
            self.login
                .command(&dialog.command("preview", &dialog.duration_seconds().to_string()));
            return true;
        }
        match event.keystroke.key.as_str() {
            "escape" => self.close_notification_dialog(false),
            "enter" if dialog.mode != "candidates" => self.close_notification_dialog(true),
            "up" | "down" if dialog.mode != "candidates" => {
                let ids = dialog
                    .rows
                    .iter()
                    .filter(|r| r.kind == Kind::Radio)
                    .map(|r| r.id.clone())
                    .collect::<Vec<_>>();
                if !ids.is_empty() {
                    let index = ids
                        .iter()
                        .position(|id| *id == dialog.selected)
                        .unwrap_or(0);
                    let next = if dialog.mode == "mute" {
                        if event.keystroke.key == "up" {
                            index.saturating_sub(1)
                        } else {
                            (index + 1).min(ids.len() - 1)
                        }
                    } else if event.keystroke.key == "up" {
                        (index + ids.len() - 1) % ids.len()
                    } else {
                        (index + 1) % ids.len()
                    };
                    let id = ids[next].clone();
                    dialog.select(&id);
                    if dialog.mode == "tone" {
                        self.login.command(&dialog.command("preview", &id));
                    }
                }
            }
            "backspace" if dialog.mode == "candidates" => {
                dialog.query.pop();
                dialog.query_changed = Instant::now();
            }
            _ if dialog.mode == "candidates" => {
                if let Some(text) = event
                    .keystroke
                    .key_char
                    .as_ref()
                    .filter(|s| !s.chars().any(char::is_control))
                {
                    if dialog.query.len() + text.len() <= 256 {
                        dialog.query.push_str(text);
                        dialog.query_changed = Instant::now();
                    }
                }
            }
            _ => {}
        }
        self.schedule_notification_query(cx);
        true
    }
    fn schedule_notification_query(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(dialog) =
            self.settings.notification_dialog.as_ref().filter(|d| {
                d.mode == "candidates" && d.closing.is_none() && d.query != d.query_sent
            })
        else {
            return;
        };
        let epoch = dialog.epoch;
        let changed = dialog.query_changed;
        cx.spawn(async move |entity, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = entity.update(cx, |v, cx| {
                if let Some(d) = v.settings.notification_dialog.as_mut().filter(|d| {
                    d.epoch == epoch
                        && d.query_changed == changed
                        && d.closing.is_none()
                        && d.query != d.query_sent
                }) {
                    d.query_sent = d.query.clone();
                    let hex = d
                        .query
                        .as_bytes()
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>();
                    v.login
                        .command(&format!("notification:query:{epoch}|{hex}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(epoch: u64, selected: &str) -> String {
        let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
        let mut data = format!(
            "epoch\tmeta\t{}\t\t0\t{}\t1\nscope\tmeta\t{}\t\t0\t\t1\n",
            hex(&epoch.to_string()),
            hex("tone"),
            hex("private")
        );
        for id in ["default", "none", "doc:42"] {
            data += &format!(
                "{id}\tradio\t{}\t\t{}\t\t1\n",
                hex(id),
                u8::from(id == selected)
            );
        }
        hex(&data)
    }
    #[test]
    fn snapshots_keep_draft_phase_and_closed_state_but_accept_new_upload_choice() {
        let mut dialog = Dialog::decode(&packet(7, "default"), None).unwrap();
        dialog.select("none");
        let phase = dialog.selected_at;
        let mut repeated = Dialog::decode(&packet(7, "default"), Some(&dialog)).unwrap();
        assert_eq!(repeated.selected, "none");
        assert_eq!(repeated.selected_at, phase);
        repeated.closing = Some(Instant::now());
        let closed = Dialog::decode(&packet(7, "default"), Some(&repeated)).unwrap();
        assert!(closed.closing.is_some());
        let uploaded = Dialog::decode(&packet(7, "doc:42"), Some(&dialog)).unwrap();
        assert_eq!(uploaded.selected, "doc:42");
        let reopened = Dialog::decode(&packet(8, "default"), Some(&closed)).unwrap();
        assert!(reopened.closing.is_none());
        assert_eq!(reopened.selected, "default");
    }
    #[test]
    fn custom_mute_duration_obeys_source_day_hour_minute_limits() {
        let mut dialog = Dialog::decode(&packet(7, "default"), None).unwrap();
        dialog.mode = "custom_mute".into();
        dialog.fields = ["0".into(), "8".into(), "0".into()];
        assert_eq!(dialog.duration_seconds(), 28800);
        dialog.fields = ["99".into(), "99".into(), "99".into()];
        assert_eq!(dialog.duration_seconds(), 31 * 86400 + 23 * 3600 + 59 * 60);
        dialog.fields = [String::new(), String::new(), String::new()];
        assert_eq!(dialog.duration_seconds(), 0);
        assert_eq!(dialog.command("save", "0"), "notification:dialog:7|save|0");
    }
    #[test]
    fn choices_only_accept_offered_ids_and_cancel_has_own_command() {
        let mut dialog = Dialog::decode(&packet(7, "default"), None).unwrap();
        dialog.select("doc:999");
        assert_eq!(dialog.selected, "default");
        dialog.select("none");
        assert_eq!(
            dialog.command("cancel", &dialog.selected),
            "notification:dialog:7|cancel|none"
        );
        assert_eq!(
            dialog.command("save", &dialog.selected),
            "notification:dialog:7|save|none"
        );
    }
}
