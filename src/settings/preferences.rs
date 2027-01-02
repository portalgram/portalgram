use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Group,
    End,
    Action,
    Peer,
    Number,
    Meta,
    Sample,
    Check,
    Position,
    Count,
    Select,
    Account,
    Radio,
    Toggle,
    Split,
    Slider,
    Choice,
}

#[derive(Clone)]
pub struct Options {
    pub title: String,
    pub accept: String,
    pub cancel: String,
    pub items: Vec<(u16, String)>,
}
impl Options {
    fn decode(data: &str) -> Option<Self> {
        let text = String::from_utf8(crate::codec::unhex_limited(data, 16384)?).ok()?;
        let mut lines = text.lines();
        let mut header = lines.next()?.split('\t');
        let decode =
            |field: &str| String::from_utf8(crate::codec::unhex_limited(field, 8192)?).ok();
        let title = decode(header.next()?)?;
        let accept = decode(header.next()?)?;
        let cancel = decode(header.next()?)?;
        let items = lines
            .take(128)
            .map(|line| {
                let (value, label) = line.split_once('\t')?;
                Some((value.parse::<u16>().ok()?, decode(label)?))
            })
            .collect::<Option<Vec<_>>>()?;
        if items.is_empty() {
            return None;
        }
        Some(Self {
            title,
            accept,
            cancel,
            items,
        })
    }
}

pub struct Preference {
    pub options: Option<Options>,
    pub avatar: Option<crate::ui::raster::Raster>,
    pub avatar_key: String,
    pub previous_value: u16,
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub icon: String,
    pub value: u16,
    pub details: String,
    pub enabled: bool,
    pub previous: f32,
    pub changed: Instant,
}

impl Preference {
    pub fn progress(&self) -> f32 {
        let duration = if self.kind == Kind::Check {
            0.2
        } else if self.kind == Kind::Group {
            0.15
        } else {
            0.18
        };
        let t = (self.changed.elapsed().as_secs_f32() / duration).min(1.);
        let phase = if matches!(self.kind, Kind::Check | Kind::Group) {
            t
        } else {
            1. - (1. - t).powi(3)
        };
        self.previous + (self.value.min(1) as f32 - self.previous) * phase
    }
    pub fn set(&mut self, value: u16) {
        self.previous_value = self.value;
        self.previous = self.progress();
        self.value = value;
        self.changed = Instant::now();
    }
}

pub fn requires_confirmation(rows: &[Preference], id: &str) -> bool {
    matches!(id, "private" | "groups" | "channels")
        && rows.iter().any(|row| {
            row.id == format!("exceptions:{id}")
                && row.title.parse::<usize>().is_ok_and(|count| count > 0)
        })
}

pub fn decode(data: &str, old: &[Preference]) -> Option<Vec<Preference>> {
    let bytes = crate::codec::unhex_limited(data, 4 * 1024 * 1024)?;
    let text = String::from_utf8(bytes).ok()?;
    text.lines()
        .take(4096)
        .map(|line| {
            let mut fields = line.split('\t');
            let id = fields.next()?.to_owned();
            let kind = match fields.next()? {
                "heading" => Kind::Heading,
                "group" => Kind::Group,
                "end" => Kind::End,
                "action" => Kind::Action,
                "peer" => Kind::Peer,
                "number" => Kind::Number,
                "meta" => Kind::Meta,
                "sample" => Kind::Sample,
                "check" => Kind::Check,
                "position" => Kind::Position,
                "count" => Kind::Count,
                "select" => Kind::Select,
                "account" => Kind::Account,
                "radio" => Kind::Radio,
                "toggle" => Kind::Toggle,
                "split" => Kind::Split,
                "slider" => Kind::Slider,
                "choice" => Kind::Choice,
                _ => return None,
            };
            let title =
                String::from_utf8(crate::codec::unhex_limited(fields.next()?, 8192)?).ok()?;
            let icon = fields.next()?.to_owned();
            let value = fields.next()?.parse::<u16>().ok()?;
            if matches!(
                kind,
                Kind::Toggle
                    | Kind::Split
                    | Kind::Check
                    | Kind::Account
                    | Kind::Radio
                    | Kind::Group
            ) && value > 1
                || kind == Kind::Slider && value > 100
                || kind == Kind::Choice && value > 2
                || kind == Kind::Position && value > 3
                || kind == Kind::Count && !(1..=5).contains(&value)
            {
                return None;
            }
            let details =
                String::from_utf8(crate::codec::unhex_limited(fields.next()?, 8192)?).ok()?;
            let enabled = fields.next()? == "1";
            let options = if matches!(kind, Kind::Choice | Kind::Select) {
                Some(Options::decode(fields.next()?)?)
            } else {
                None
            };
            let previous = old.iter().find(|row| row.id == id);
            let avatar_key = if matches!(kind, Kind::Account | Kind::Peer) {
                fields.next().unwrap_or("").to_owned()
            } else {
                String::new()
            };
            let avatar = if let Some(previous) = previous.filter(|p| p.avatar_key == avatar_key) {
                previous.avatar.clone()
            } else {
                crate::codec::unhex_limited(&avatar_key, 256 * 1024)
                    .and_then(|b| crate::ui::raster::Raster::decode(&b))
            };
            let mut row = Preference {
                options,
                avatar,
                avatar_key,
                previous_value: value,
                id,
                kind,
                title,
                icon,
                value,
                details,
                enabled,
                previous: value.min(1) as f32,
                changed: Instant::now() - std::time::Duration::from_secs(1),
            };
            if let Some(old) = previous {
                row.previous_value = old.previous_value;
                row.previous = old.previous;
                row.changed = old.changed;
                if old.value != row.value {
                    row.previous_value = old.value;
                    row.previous = old.progress();
                    row.changed = Instant::now();
                }
            }
            Some(row)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|value| format!("{value:02x}")).collect()
    }
    #[test]
    fn category_with_exceptions_waits_for_confirmation_without_optimistic_flip() {
        let data = hex(
            b"private\tsplit\t50726976617465\t\t1\t\t1\nexceptions:private\tmeta\t32\t\t0\t\t1",
        );
        let rows = decode(&data, &[]).unwrap();
        assert!(requires_confirmation(&rows, "private"));
        assert!(!requires_confirmation(&rows, "groups"));
        assert!(!requires_confirmation(&rows, "desktop"));
    }
    #[test]
    fn notification_count_corner_and_radio_ranges_are_checked() {
        assert!(decode(&hex(b"corner\tposition\t\t\t4\t\t1"), &[]).is_none());
        assert!(decode(&hex(b"notify_count\tcount\t\t\t0\t\t1"), &[]).is_none());
        assert!(decode(&hex(b"monitor:1\tradio\t446973706c6179\t\t2\t\t1"), &[]).is_none());
        assert!(decode(&hex(b"notify_count\tcount\t\t\t5\t\t1"), &[]).is_some());
    }

    #[test]
    fn repeated_snapshot_preserves_toggle_animation_and_rejects_bad_values() {
        let data = hex(b"desktop\ttoggle\t53686f77\tinfo_notifications\t1\t\t1");
        let mut rows = decode(&data, &[]).unwrap();
        rows[0].set(0);
        let changed = rows[0].changed;
        let data = hex(b"desktop\ttoggle\t53686f77\tinfo_notifications\t0\t\t1");
        let again = decode(&data, &rows).unwrap();
        assert_eq!(again[0].changed, changed);
        assert!(decode(&hex(b"x\ttoggle\t78\t\t9\t\t1"), &[]).is_none());
    }
    #[test]
    fn choice_metadata_keeps_source_labels_and_rejects_missing_options() {
        let options = hex(b"46726f6d\t4f4b\t43616e63656c\n2\t416c6c\n1\t436f6e7461637473");
        let row = hex(format!(
            "reaction_messages\tchoice\t4d65737361676573\tmark_unread\t2\t416c6c\t1\t{options}"
        )
        .as_bytes());
        let rows = decode(&row, &[]).unwrap();
        let options = rows[0].options.as_ref().unwrap();
        assert_eq!(options.title, "From");
        assert_eq!(
            options.items,
            vec![(2, "All".into()), (1, "Contacts".into())]
        );
        assert_eq!(rows[0].progress(), 1.);
        assert!(decode(&hex(b"x\tchoice\t78\t\t2\t\t1"), &[]).is_none());
    }
}
