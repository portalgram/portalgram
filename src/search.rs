mod editor;
mod view;
use crate::{
    Welcome,
    chats::{Chat, unhex_limited},
    ui::{metrics as st, raster::Raster},
};
use gpui::{Context, Div, FontWeight, KeyDownEvent, div, prelude::*, px, rgb};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
    sync::Arc,
    time::Instant,
};

#[derive(Clone)]
pub struct Row {
    pub kind: u8,
    pub peer: u64,
    pub message: i64,
    pub name: String,
    pub preview: String,
    pub avatar: Option<Arc<Raster>>,
    avatar_data: Arc<str>,
    pub date: String,
    pub sponsored: String,
    pub info: String,
}
impl Row {
    fn chat(&self, own: Option<u64>) -> Option<Chat> {
        Some(Chat {
            id: self.peer,
            saved: own == Some(self.peer),
            date: String::new(),
            date_width: 0.,
            receipt: 0,
            name: self.name.clone(),
            preview: self.preview.clone(),
            unread: 0,
            avatar: self.avatar.clone()?,
            avatar_data: self.avatar_data.to_string(),
        })
    }
}
fn text(value: &str, limit: usize) -> Option<String> {
    String::from_utf8(unhex_limited(value, limit)?).ok()
}
fn hex(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub struct Snapshot {
    epoch: u64,
    pub loading: bool,
    pub full: bool,
    query: String,
    pub rows: Vec<Row>,
}
impl Snapshot {
    fn decode(data: &str, previous: &[Row]) -> Option<Self> {
        let fields = data.split('|').collect::<Vec<_>>();
        if fields.len() != 5 {
            return None;
        }
        let flag = |value: &str| match value {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        };
        let payload = text(fields[4], 32_000_000)?;
        let mut rows: Vec<Row> = Vec::new();
        for line in payload.lines() {
            if rows.len() >= 4096 {
                return None;
            }
            let f = line.split('\t').collect::<Vec<_>>();
            if f.len() != 9 {
                return None;
            }
            let kind = f[0].parse::<u8>().ok()?;
            if !matches!(kind, 0..=9) {
                return None;
            }
            let peer = f[1].parse::<u64>().ok()?;
            let message = f[2].parse::<i64>().ok()?;
            if (kind <= 4 && peer == 0) || (matches!(kind, 2 | 3) && message <= 0) {
                return None;
            }
            let mut avatar_data: Arc<str> = f[5].into();
            let avatar = if matches!(kind, 5 | 6 | 9) || (kind == 7 && f[5].is_empty()) {
                None
            } else if f[5] == "=" {
                let old = rows
                    .iter()
                    .rev()
                    .find(|row| row.peer == peer && row.avatar.is_some())?;
                avatar_data = old.avatar_data.clone();
                old.avatar.clone()
            } else if let Some(old) = previous
                .iter()
                .find(|old| old.peer == peer && old.avatar_data == avatar_data)
            {
                avatar_data = old.avatar_data.clone();
                old.avatar.clone()
            } else {
                Some(Arc::new(Raster::decode(&unhex_limited(f[5], 256_000)?)?))
            };
            if f[7].len() > 1024 || unhex_limited(f[7], 512).is_none() {
                return None;
            }
            rows.push(Row {
                kind,
                peer,
                message,
                name: text(f[3], 4096)?,
                preview: text(f[4], 16384)?,
                avatar,
                avatar_data,
                date: text(f[6], 128)?,
                sponsored: f[7].into(),
                info: text(f[8], 16384)?,
            });
        }
        Some(Self {
            epoch: fields[0].parse().ok()?,
            loading: flag(fields[1])?,
            full: flag(fields[2])?,
            query: text(fields[3], 512)?,
            rows,
        })
    }
}

#[derive(Default)]
pub struct State {
    epoch: u64,
    folder: bool,
    requested: Option<String>,
    pub scope: u64,
    pub tab: u8,
    pub filter: u8,
    pub category: u8,
    tabs_scroll: gpui::ScrollHandle,
    pub exclude_archive: bool,
    cursor: usize,
    select_all: bool,
    query_was_empty: bool,
    selected: Option<usize>,
    snapshot: Option<Snapshot>,
    scroll: gpui::ScrollHandle,
    more: Rc<Cell<Option<Instant>>>,
    viewed: Rc<RefCell<BTreeSet<String>>>,
}
impl State {
    pub fn active(&self, query: &str) -> bool {
        !query.is_empty() || self.scope != 0 || self.tab != 0 || self.category != 0
    }
}
impl Welcome {
    pub(crate) fn search_active(&self) -> bool {
        self.search.active(&self.login.search)
    }
    pub(crate) fn dialog_search_scroll(&self) -> gpui::ScrollHandle {
        self.search.scroll.clone()
    }

    pub(crate) fn sync_search(&mut self) {
        if self.login.page != crate::Page::Chats {
            return;
        }
        if self.search.folder != self.login.folder {
            self.search = State {
                folder: self.login.folder,
                ..Default::default()
            };
        }
        let empty = self.login.search.is_empty();
        if empty != self.search.query_was_empty {
            self.search.filter = 0;
            self.search.exclude_archive = false;
            self.search.query_was_empty = empty;
        }
        if let Some(data) = self.login.search_option.take() {
            if let Some((epoch, value)) = data.split_once('|') {
                if epoch.parse::<u64>().ok() == Some(self.search.epoch) {
                    match value.parse::<i8>().ok() {
                        Some(-1) => self.search.exclude_archive = !self.search.exclude_archive,
                        Some(value @ 0..=3) => self.search.filter = value as u8,
                        _ => {}
                    }
                }
            }
        }
        if !self.login.search.is_char_boundary(self.search.cursor) {
            self.search.cursor = self.login.search.len();
        }
        self.search.cursor = self.search.cursor.min(self.login.search.len());
        let request = format!(
            "{}|{}|{}|{}|{}|{}",
            hex(&self.login.search),
            self.search.scope,
            self.search.tab,
            self.search.filter,
            u8::from(!self.search.exclude_archive),
            self.search.category
        );
        if self.search.requested.as_ref() != Some(&request) {
            self.search.epoch = self.search.epoch.wrapping_add(1);
            self.search.requested = Some(request.clone());
            self.search.snapshot = None;
            self.search.selected = None;
            self.search.more.set(None);
            self.search.viewed.borrow_mut().clear();
            self.search.scroll.set_offset(gpui::point(px(0.), px(0.)));
            self.login
                .command(&format!("search:{}|{request}", self.search.epoch));
        }
        if let Some(data) = self.login.search_data.take() {
            let previous = self
                .search
                .snapshot
                .as_ref()
                .map(|s| s.rows.as_slice())
                .unwrap_or_default();
            if let Some(snapshot) = Snapshot::decode(&data, previous)
                .filter(|s| s.epoch == self.search.epoch && s.query == self.login.search)
            {
                self.search.snapshot = Some(snapshot);
            }
        }
    }
    pub(crate) fn begin_archive_search(&mut self) {
        self.search.scope = 0;
        self.search.tab = 4;
        self.search.filter = 0;
        self.search.exclude_archive = false;
        self.login.search_focused = true;
        self.search.cursor = self.login.search.len();
    }
    pub(crate) fn begin_chat_search(&mut self) {
        self.search.filter = 0;
        self.search.exclude_archive = false;
        self.search.category = 0;
        self.search.scope = self.login.selected_chat.unwrap_or(0);
        self.search.tab = if self.search.scope != 0 {
            2
        } else if self.login.folder {
            4
        } else {
            0
        };
        self.login.search_focused = true;
        self.search.cursor = self.login.search.len();
    }
    pub(crate) fn clear_dialog_search(&mut self) {
        self.login.search.clear();
        self.search.category = 0;
        self.search.scope = 0;
        self.search.tab = 0;
        self.search.filter = 0;
        self.search.exclude_archive = false;
        self.search.cursor = 0;
        self.search.select_all = false;
    }
    fn choose_search_row(&mut self, index: usize) {
        let Some(row) = self
            .search
            .snapshot
            .as_ref()
            .and_then(|s| s.rows.get(index))
            .cloned()
        else {
            return;
        };
        if row.kind == 7 {
            self.login.command(&format!(
                "search_posts:{}|{}",
                self.search.epoch, row.message
            ));
            return;
        }
        if row.kind == 8 {
            self.login.command(&format!(
                "search_download:{}|{}|{}",
                self.search.epoch, row.peer, row.message
            ));
            return;
        }
        if row.kind == 5 {
            self.login.search = format!("#{}", row.name.trim_start_matches('#'));
            self.search.cursor = self.login.search.len();
            return;
        }
        let own = self.login.profile.as_ref().and_then(|p| p.peer);
        if let Some(chat) = row.chat(own) {
            if row.kind == 4 {
                self.login.command(&format!(
                    "search_click:{}|{}",
                    self.search.epoch, row.sponsored
                ));
            }
            self.search.selected = Some(index);
            if row.message > 0 {
                self.login
                    .command(&format!("search_chosen:{}", self.search.epoch));
                self.open_search_message(chat, row.message);
            } else {
                self.login.open_chat(chat);
            }
            self.login.search_focused = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_decoder_rejects_bad_epochs_flags_and_rows() {
        let row = format!("9\t0\t0\t{}\t\t\t\t\t\n", hex("Global search"));
        let packet = format!("9007199254740993|1|0|{}|{}", hex("@test"), hex(&row));
        let result = Snapshot::decode(&packet, &[]).unwrap();
        assert_eq!(result.epoch, 9007199254740993);
        assert_eq!(result.query, "@test");
        assert_eq!(result.rows[0].name, "Global search");
        assert!(Snapshot::decode(&packet.replace("|1|0|", "|2|0|"), &[]).is_none());
        assert!(
            Snapshot::decode(
                &format!("1|0|1|{}|{}", hex("a"), hex("2\t0\t-1\t\t\t\t\t\t\n")),
                &[]
            )
            .is_none()
        );
        assert!(Snapshot::decode("1|0|1|ff|", &[]).is_none());
    }
    #[test]
    fn search_shares_repeated_avatars_and_accepts_posts_intro_without_images() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let image = png
            .get_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let rows = format!(
            "1\t42\t0\t{}\t\t{image}\t\t\t\n2\t42\t1\t{}\t\t=\t\t\t\n",
            hex("Test"),
            hex("Test")
        );
        let packet = format!("1|0|1|{}|{}", hex("test"), hex(&rows));
        let snapshot = Snapshot::decode(&packet, &[]).unwrap();
        assert!(Arc::ptr_eq(
            snapshot.rows[0].avatar.as_ref().unwrap(),
            snapshot.rows[1].avatar.as_ref().unwrap()
        ));
        assert!(Arc::ptr_eq(
            &snapshot.rows[0].avatar_data,
            &snapshot.rows[1].avatar_data
        ));
        let invalid = format!(
            "1|0|1|{}|{}",
            hex("test"),
            hex(&format!("1\t42\t0\t{}\t\t=\t\t\t\n", hex("Test")))
        );
        assert!(Snapshot::decode(&invalid, &[]).is_none());
        let intro = format!(
            "6\t0\t0\t{}\t{}\t\t\t\t{}\n7\t0\t-1\t{}\t\t\t\t\t\n",
            hex("Search Posts"),
            hex("Description"),
            hex("Footer"),
            hex("Subscribe")
        );
        let packet = format!("2|0|1|{}|{}", hex("test"), hex(&intro));
        let snapshot = Snapshot::decode(&packet, &[]).unwrap();
        assert_eq!(snapshot.rows.len(), 2);
        assert_eq!(snapshot.rows[1].message, -1);
    }
}
