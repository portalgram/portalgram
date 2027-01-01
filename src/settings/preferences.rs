use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Heading,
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
            .take(16)
            .map(|line| {
                let (value, label) = line.split_once('\t')?;
                Some((value.parse::<u16>().ok()?, decode(label)?))
            })
            .collect::<Option<Vec<_>>>()?;
        if items.is_empty() || items.iter().any(|(value, _)| *value > 2) {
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
        let t = (self.changed.elapsed().as_secs_f32() / 0.18).min(1.);
        self.previous + (self.value.min(1) as f32 - self.previous) * (1. - (1. - t).powi(3))
    }
    pub fn set(&mut self, value: u16) {
        self.previous = self.progress();
        self.value = value;
        self.changed = Instant::now();
    }
}

pub fn decode(data: &str, old: &[Preference]) -> Option<Vec<Preference>> {
    let bytes = crate::codec::unhex_limited(data, 128 * 1024)?;
    let text = String::from_utf8(bytes).ok()?;
    text.lines()
        .take(128)
        .map(|line| {
            let mut fields = line.split('\t');
            let id = fields.next()?.to_owned();
            let kind = match fields.next()? {
                "heading" => Kind::Heading,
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
            if (kind == Kind::Toggle || kind == Kind::Split) && value > 1
                || kind == Kind::Slider && value > 100
                || kind == Kind::Choice && value > 2
            {
                return None;
            }
            let details =
                String::from_utf8(crate::codec::unhex_limited(fields.next()?, 8192)?).ok()?;
            let enabled = fields.next()? == "1";
            let options = if kind == Kind::Choice {
                Some(Options::decode(fields.next()?)?)
            } else {
                None
            };
            let previous = old.iter().find(|row| row.id == id);
            let mut row = Preference {
                options,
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
                row.previous = old.previous;
                row.changed = old.changed;
                if old.value != row.value {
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
