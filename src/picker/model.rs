use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone)]
pub struct Item {
    pub id: u64,
    pub kind: u8,
    pub width: u32,
    pub height: u32,
    pub locked: bool,
    pub emoji: String,
}
#[derive(Clone)]
pub struct Section {
    pub id: u64,
    pub title: String,
    pub installed: bool,
    pub items: Vec<Item>,
}
#[derive(Clone)]
pub struct Snapshot {
    pub epoch: u64,
    pub tab: u8,
    pub loading: bool,
    pub more: bool,
    pub sections: Vec<Section>,
    pub recent: Vec<String>,
    pub variants: Vec<(String, String)>,
    pub matches: Vec<String>,
    pub labels: BTreeMap<String, String>,
}
fn text(value: &str, limit: usize) -> Option<String> {
    String::from_utf8(crate::codec::unhex_limited(value, limit)?).ok()
}
fn flag(value: &str) -> Option<bool> {
    match value {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}
impl Snapshot {
    pub fn decode(data: &str) -> Option<Self> {
        if data.len() > 8 * 1024 * 1024 {
            return None;
        }
        let f = data.split('|').collect::<Vec<_>>();
        if f.len() != 4 {
            return None;
        }
        let mut result = Self {
            epoch: f[0].parse().ok()?,
            tab: f[1].parse().ok()?,
            loading: flag(f[2])?,
            more: false,
            sections: Vec::new(),
            recent: Vec::new(),
            variants: Vec::new(),
            matches: Vec::new(),
            labels: BTreeMap::new(),
        };
        if result.tab > 2 {
            return None;
        }
        let rows = text(f[3], 4 * 1024 * 1024)?;
        let mut documents = 0;
        let mut sets = BTreeSet::new();
        for row in rows.lines() {
            let f = row.split('\t').collect::<Vec<_>>();
            match f.as_slice() {
                ["L", key, value] => {
                    if key.len() > 64 {
                        return None;
                    }
                    result.labels.insert((*key).into(), text(value, 4096)?);
                }
                ["N", more] => result.more = flag(more)?,
                ["V", base, variant] => {
                    if result.variants.len() >= 4096 {
                        return None;
                    }
                    result
                        .variants
                        .push((text(base, 128)?, text(variant, 128)?));
                }
                ["R", value] => {
                    if result.recent.len() >= 256 {
                        return None;
                    }
                    result.recent.push(text(value, 128)?);
                }
                ["Q", value] => {
                    if result.matches.len() >= 4096 {
                        return None;
                    }
                    result.matches.push(text(value, 128)?);
                }
                ["S", id, title, installed] => {
                    let id = id.parse().ok()?;
                    if !sets.insert(id) || result.sections.len() >= 256 {
                        return None;
                    }
                    result.sections.push(Section {
                        id,
                        title: text(title, 4096)?,
                        installed: flag(installed)?,
                        items: Vec::new(),
                    });
                }
                ["I", id, kind, width, height, locked, emoji] => {
                    documents += 1;
                    if documents > 8192 {
                        return None;
                    }
                    let item = Item {
                        id: id.parse().ok()?,
                        kind: kind.parse().ok()?,
                        width: width.parse().ok()?,
                        height: height.parse().ok()?,
                        locked: flag(locked)?,
                        emoji: text(emoji, 128)?,
                    };
                    if item.id == 0 || item.kind > 3 || item.width > 8192 || item.height > 8192 {
                        return None;
                    }
                    result.sections.last_mut()?.items.push(item);
                }
                _ => return None,
            }
        }
        Some(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn packet(rows: &str) -> String {
        let h = rows
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        format!("3|1|0|{h}")
    }
    #[test]
    fn maintains_native_order_and_full_document_ids() {
        let snapshot=Snapshot::decode(&packet("S\t42\t5061636b\t1\nI\t9007199254740993\t1\t512\t512\t0\tf09f9880\nI\t7\t0\t128\t128\t0\t\n")).unwrap();
        assert_eq!(snapshot.sections[0].items[0].id, 9007199254740993);
        assert_eq!(snapshot.sections[0].items[1].id, 7);
        assert_eq!(snapshot.sections[0].items[0].emoji, "😀");
    }
    #[test]
    fn rejects_unscoped_items_invalid_flags_and_duplicates() {
        for rows in [
            "I\t1\t0\t10\t10\t0\t\n",
            "S\t1\t\t2\n",
            "S\t1\t\t1\nS\t1\t\t1\n",
            "S\t1\t\t1\nI\t1\t9\t10\t10\t0\t\n",
        ] {
            assert!(Snapshot::decode(&packet(rows)).is_none());
        }
        assert!(Snapshot::decode("1|7|0|").is_none());
    }
}
