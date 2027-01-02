use crate::{
    backend::{Backend, Event},
    countries::{Country, countries},
    qr,
};
use gpui::{App, KeyDownEvent, RenderImage};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Page {
    Chats,
    Start,
    Qr,
    Phone,
    Countries,
    Code,
}

#[derive(Clone)]
pub struct Reply {
    pub peer: u64,
    pub id: i64,
    pub sender: String,
    pub text: String,
}

pub struct Login {
    pub inline_assets: Vec<String>,
    pub media_reveals: Vec<crate::ui::sending::MediaReveal>,
    pub pack_data: Vec<(bool, String)>,
    pub pack_sent: Option<String>,
    pub picker_data: Vec<(bool, String)>,
    pub picker_sent: Option<String>,
    pub search_data: Option<String>,
    pub search_option: Option<String>,
    pub profile_music: Option<crate::profile::playlist::List>,
    pub profile_music_covers:
        std::collections::BTreeMap<u64, Option<Arc<crate::ui::raster::Raster>>>,
    pub user_gifts: Option<crate::profile::gifts::Gifts>,
    pub gift_assets: std::collections::BTreeMap<u32, (char, Arc<[u8]>)>,
    pub user_profile: Option<crate::profile::Profile>,
    pub peer_status: Option<(u64, String, bool)>,
    pub notification_preferences: [Vec<crate::settings::preferences::Preference>; 3],
    pub notification_profile: Option<u64>,
    pub notification_session_reset: bool,
    pub notification_dialog_rows: Option<String>,
    pub reaction_preferences: Vec<crate::settings::preferences::Preference>,
    pub history_position: Option<(u64, i64, bool)>,
    pub preferences: Vec<crate::settings::preferences::Preference>,
    pub notice: Option<(Instant, String)>,
    pub media_data: Vec<String>,
    pub form_data: Option<String>,
    pub selected_messages: std::collections::BTreeSet<i64>,
    pub reply: Option<Reply>,
    pub pending_replies: std::collections::BTreeMap<u64, Reply>,
    pub context_data: Option<String>,
    pub loading_older: bool,
    pub chats: Vec<crate::chats::Chat>,
    pub loading_dialogs: bool,
    pub dialogs_shown: Instant,
    pub background: Option<Arc<gpui::RenderImage>>,
    pub selected_chat: Option<u64>,
    pub active_chat: Option<crate::chats::Chat>,
    pub folder_transition: Option<crate::chats::FolderTransition>,
    pub folder_cache: std::collections::BTreeMap<bool, Vec<crate::chats::Chat>>,
    pub folder_pending: bool,
    pub messages: Vec<crate::history::Message>,
    pub retired_images: Vec<Arc<gpui::RenderImage>>,
    pub round_acks: std::collections::BTreeMap<(u64, i64), (u64, std::time::Instant)>,
    pub round_sequences: std::collections::BTreeMap<(u64, i64), u64>,
    pub round_frames: std::collections::BTreeMap<(u64, i64), Arc<gpui::RenderImage>>,
    pub compose: String,
    pub can_send: bool,
    pub can_mute: bool,
    pub mute_label: String,
    pub filters: Vec<crate::folders::Folder>,
    pub active_filter: i32,
    pub known_chats: std::collections::BTreeMap<u64, crate::chats::Chat>,
    pub drafts: std::collections::BTreeMap<u64, String>,
    pub send_updates: Vec<crate::backend::SendUpdate>,
    pub revealed: std::collections::BTreeSet<i64>,
    pub menu_rows: Vec<(String, String)>,
    pub settings_rows: Vec<(String, String)>,
    pub illustration: Option<Arc<gpui::RenderImage>>,
    pub profile: Option<crate::menu::Profile>,
    pub menu: bool,
    pub night: bool,
    pub warning: Option<crate::ui::confirm::Confirm>,
    pub night_changed: Instant,
    pub palette: std::collections::BTreeMap<u32, u32>,
    pub palette_revision: u64,
    pub background_revision: u64,
    pub menu_changed: Instant,
    pub folder: bool,
    pub revision: u64,
    pub page: Page,
    pub pending: Option<Page>,
    pub native: Option<Backend>,
    pub native_visible: bool,
    pub qr: Option<Arc<RenderImage>>,
    pub countries: Vec<Country>,
    pub selected: usize,
    pub search: String,
    pub search_focused: bool,
    pub phone: String,
    pub code: String,
    pub length: usize,
    pub busy: bool,
    pub error: Option<&'static str>,
    pub changed: Instant,
    pub back: bool,
    pub cover_transition: bool,
    pub requested: Instant,
}

impl Login {
    pub fn toggle_selection(&mut self, id: i64) {
        if id <= 0 || !self.messages.iter().any(|message| message.id == id) {
            return;
        }
        if !self.selected_messages.remove(&id) && self.selected_messages.len() < 100 {
            self.selected_messages.insert(id);
        }
    }
    pub fn new() -> Self {
        let countries = countries();
        let selected = countries.iter().position(|c| c.iso == "US").unwrap_or(0);
        Self {
            inline_assets: Vec::new(),
            media_reveals: Vec::new(),
            pack_data: Vec::new(),
            pack_sent: None,
            picker_data: Vec::new(),
            picker_sent: None,
            search_data: None,
            search_option: None,
            user_gifts: None,
            profile_music: None,
            profile_music_covers: std::collections::BTreeMap::new(),
            gift_assets: std::collections::BTreeMap::new(),
            user_profile: None,
            peer_status: None,
            notification_preferences: std::array::from_fn(|_| Vec::new()),
            notification_dialog_rows: None,
            notification_profile: None,
            notification_session_reset: false,
            reaction_preferences: Vec::new(),
            history_position: None,
            preferences: Vec::new(),
            notice: None,
            media_data: Vec::new(),
            form_data: None,
            selected_messages: std::collections::BTreeSet::new(),
            reply: None,
            pending_replies: std::collections::BTreeMap::new(),
            context_data: None,
            loading_older: false,
            chats: Vec::new(),
            loading_dialogs: true,
            dialogs_shown: Instant::now(),
            background: None,
            selected_chat: None,
            active_chat: None,
            folder_transition: None,
            folder_cache: std::collections::BTreeMap::new(),
            folder_pending: false,
            messages: Vec::new(),
            retired_images: Vec::new(),
            round_acks: std::collections::BTreeMap::new(),
            round_sequences: std::collections::BTreeMap::new(),
            round_frames: std::collections::BTreeMap::new(),
            compose: String::new(),
            can_send: false,
            can_mute: false,
            mute_label: String::new(),
            filters: Vec::new(),
            active_filter: 0,
            known_chats: std::collections::BTreeMap::new(),
            drafts: std::collections::BTreeMap::new(),
            send_updates: Vec::new(),
            revealed: std::collections::BTreeSet::new(),
            menu_rows: Vec::new(),
            settings_rows: Vec::new(),
            illustration: None,
            profile: None,
            menu: false,
            night: true,
            warning: None,
            night_changed: Instant::now(),
            palette: std::collections::BTreeMap::new(),
            palette_revision: 0,
            background_revision: 0,
            menu_changed: Instant::now(),
            folder: false,
            revision: 0,
            page: Page::Start,
            pending: None,
            native: None,
            native_visible: false,
            qr: None,
            countries,
            selected,
            search: String::new(),
            search_focused: true,
            phone: String::new(),
            code: String::new(),
            length: 0,
            busy: false,
            error: None,
            changed: Instant::now(),
            back: false,
            cover_transition: false,
            requested: Instant::now(),
        }
    }

    pub fn restore_text(&mut self, peer: u64, text: &str) {
        let destination = if self.selected_chat == Some(peer) {
            &mut self.compose
        } else {
            self.drafts.entry(peer).or_default()
        };
        let newer = std::mem::take(destination);
        *destination = text.to_owned();
        if !newer.is_empty() {
            destination.push('\n');
            destination.push_str(&newer);
        }
    }

    pub fn open_chat(&mut self, chat: crate::chats::Chat) {
        self.loading_older = false;
        if self.selected_chat == Some(chat.id) {
            return;
        }
        self.reply = None;
        self.selected_messages.clear();
        if let Some(old) = self.selected_chat {
            self.drafts.insert(old, std::mem::take(&mut self.compose));
        }
        let id = chat.id;
        self.compose = self.drafts.remove(&id).unwrap_or_default();
        self.active_chat = Some(chat);
        self.selected_chat = Some(id);
        self.can_send = false;
        self.can_mute = false;
        self.search_focused = false;
        self.messages.clear();
        self.command(&format!("open:{id}"));
    }

    pub fn resume(&mut self) {
        let directory = profile_directory();
        let initialized = directory.join("ui_session").is_file()
            || directory.join("tdata/key_datas").is_file()
            || directory.join("tdata/key_data").is_file();
        if !initialized {
            return;
        }
        match Backend::start() {
            Ok(backend) => {
                self.native = Some(backend);
                self.page = Page::Chats;
                self.loading_dialogs = true;
            }
            Err(_) => self.error = Some("Could not start PortalBackend.exe"),
        }
    }

    fn require_login(&mut self) {
        self.profile_music = None;
        self.profile_music_covers.clear();
        self.user_gifts = None;
        self.gift_assets.clear();
        self.user_profile = None;
        self.peer_status = None;
        self.preferences.clear();
        self.reaction_preferences.clear();
        self.notice = None;
        self.selected_messages.clear();
        self.reply = None;
        self.pending_replies.clear();
        let hint = profile_directory().join("ui_session");
        if hint.is_file() {
            let _ = std::fs::remove_file(hint);
        }
        self.loading_dialogs = true;
        self.chats.clear();
        self.can_send = false;
        self.can_mute = false;
        self.known_chats.clear();
        self.drafts.clear();
        self.filters.clear();
        self.messages.clear();
        self.selected_chat = None;
        self.active_chat = None;
        self.profile = None;
        self.menu = false;
        self.folder = false;
        self.folder_transition = None;
        self.folder_cache.clear();
        self.folder_pending = false;
        self.round_frames.clear();
        self.round_sequences.clear();
        self.round_acks.clear();
    }

    pub fn folder_animating(&self) -> bool {
        self.folder_transition
            .as_ref()
            .is_some_and(|s| !s.ready || s.started.elapsed().as_secs_f32() < 0.24)
    }

    pub fn show(&mut self, page: Page, back: bool) {
        self.cover_transition = (self.page == Page::Start && page == Page::Qr)
            || (self.page == Page::Qr && page == Page::Start);
        self.changed = Instant::now();
        self.back = back;
        self.page = page;
        if page != Page::Qr {
            self.qr = None;
        }
        if page != Page::Code {
            self.code.clear();
        }
        self.error = None;
        self.busy = false;
        self.search.clear();
    }

    pub fn start(&mut self) {
        if self.native.is_none() {
            self.pending = Some(Page::Qr);
            match Backend::start() {
                Ok(child) => self.native = Some(child),
                Err(_) => {
                    self.error = Some("Could not start PortalBackend.exe");
                    return;
                }
            }
        }
        self.show(Page::Qr, false);
    }

    pub fn command(&mut self, command: &str) {
        if self.busy && self.page != Page::Chats {
            return;
        }
        if let Some(bridge) = self.native.as_mut() {
            if bridge.send(command).is_ok() {
                self.pending = match command {
                    "phone" => Some(Page::Phone),
                    "qr" => Some(Page::Qr),
                    _ => None,
                };
                self.busy = true;
                self.error = None;
                self.requested = Instant::now();
                return;
            }
        }
        self.error = Some("Connection to the login service was lost.");
        self.busy = false;
    }

    pub fn poll(&mut self) -> bool {
        while let Some(event) = self.native.as_ref().and_then(|b| b.events.try_recv().ok()) {
            self.revision = self.revision.wrapping_add(1);
            match event {
                Event::InlineAsset(data) => {
                    if self.inline_assets.iter().map(|s| s.len()).sum::<usize>() + data.len()
                        <= 24 * 1024 * 1024
                    {
                        self.inline_assets.push(data);
                    }
                }
                Event::StickerPack(data) => {
                    if self.pack_data.len() < 64 {
                        self.pack_data.push((false, data));
                    }
                }
                Event::PackAsset(data) => {
                    if self.pack_data.len() < 64 {
                        self.pack_data.push((true, data));
                    }
                }
                Event::MediaSent(data) => {
                    if let Some(reveal) =
                        crate::ui::sending::MediaReveal::decode(&data, &self.messages)
                    {
                        self.media_reveals.retain(|r| !r.expired());
                        if self.media_reveals.len() < 16 {
                            self.media_reveals.push(reveal);
                        }
                    }
                }
                Event::PackSent(data) => self.pack_sent = Some(data),
                Event::PickerSent(data) => self.picker_sent = Some(data),
                Event::Picker(data) => {
                    if self.picker_data.len() < 64 {
                        self.picker_data.push((false, data));
                    }
                }
                Event::PickerAsset(data) => {
                    if self.picker_data.len() < 64 {
                        self.picker_data.push((true, data));
                    }
                }
                Event::SearchOption(data) => self.search_option = Some(data),
                Event::Search(data) => self.search_data = Some(data),
                Event::Media(data) => self.media_data.push(data),
                Event::Form(data) => self.form_data = Some(data),
                Event::Select(id) => {
                    self.toggle_selection(id);
                }
                Event::Confirm(data) => {
                    self.warning = crate::ui::confirm::Confirm::decode_action(&data)
                }
                Event::Reply(data) => {
                    let mut fields = data.split('|');
                    let peer = fields.next().and_then(|value| value.parse::<u64>().ok());
                    let id = fields.next().and_then(|value| value.parse::<i64>().ok());
                    let sender = fields
                        .next()
                        .and_then(crate::chats::unhex)
                        .and_then(|value| String::from_utf8(value).ok());
                    let text = fields
                        .next()
                        .and_then(crate::chats::unhex)
                        .and_then(|value| String::from_utf8(value).ok());
                    if let (Some(peer), Some(id), Some(sender), Some(text)) =
                        (peer, id, sender, text)
                    {
                        if self.selected_chat == Some(peer) && id > 0 {
                            self.reply = Some(Reply {
                                peer,
                                id,
                                sender,
                                text,
                            });
                        }
                    }
                }
                Event::Context(data) => self.context_data = Some(data),
                Event::Filters(data) => {
                    if let Some(filters) = crate::folders::decode(&data) {
                        self.filters = filters;
                    }
                }
                Event::Filter(id) => {
                    self.active_filter = id;
                    self.folder = false;
                    self.folder_cache.clear();
                    self.folder_transition = None;
                    self.loading_dialogs = true;
                    self.chats.clear();
                    self.search.clear();
                    self.busy = false;
                }
                Event::ChatState(data) => {
                    let mut fields = data.split('|');
                    if fields.next().and_then(|value| value.parse::<u64>().ok())
                        == self.selected_chat
                    {
                        self.can_send = fields.next() == Some("1");
                        self.can_mute = fields.next() == Some("1");
                        self.mute_label = fields
                            .next()
                            .and_then(crate::chats::unhex)
                            .and_then(|bytes| String::from_utf8(bytes).ok())
                            .unwrap_or_default();
                    }
                }
                Event::Sending(update) => {
                    self.send_updates.push(update);
                }
                Event::History(data) => {
                    if let Some((peer, mut messages)) = crate::history::decode(&data) {
                        if self.selected_chat == Some(peer) {
                            for message in &mut messages {
                                if let Some(old) =
                                    self.messages.iter().find(|old| old.id == message.id)
                                {
                                    if old.round_playing == message.round_playing
                                        && old.round_audio == message.round_audio
                                    {
                                        message.round_state_changed = old.round_state_changed;
                                    }
                                    if old.round_progress == message.round_progress {
                                        message.round_observed = old.round_observed;
                                        message.round_from = old.round_from;
                                    } else if old.playback_epoch == message.playback_epoch
                                        && message.round_audio
                                        && old.round_audio
                                        && message.round_progress > 0.
                                    {
                                        message.round_progress =
                                            message.round_progress.max(old.round_progress);
                                        message.round_from =
                                            old.round_value().min(message.round_progress);
                                    } else {
                                        message.round_from = message.round_progress;
                                    }
                                } else {
                                    message.round_from = message.round_progress;
                                }
                                if let Some(voice) = message.voice.as_mut() {
                                    voice.epoch = message.playback_epoch;
                                    if let Some(old) = self
                                        .messages
                                        .iter()
                                        .find(|old| old.id == message.id)
                                        .and_then(|old| old.voice.as_ref())
                                    {
                                        voice.reconcile(old);
                                    }
                                }
                            }
                            self.messages = messages;
                            self.busy = false;
                        }
                    }
                }
                Event::ArtworkShared(_, _, _, _, _, _, _, _)
                | Event::Artwork(_, _, _, _, _)
                | Event::Round(_, _, _, _)
                | Event::Illustration(_) => {}
                Event::RoundDecoded(peer, id, serial, image) => {
                    if Some(peer) == self.selected_chat {
                        if let Some(image) = image {
                            self.round_sequences.insert((peer, id), serial);
                            let frame =
                                Arc::new(gpui::RenderImage::new([image::Frame::new(image)]));
                            if let Some(old) = self.round_frames.insert((peer, id), frame) {
                                self.retired_images.push(old);
                            }
                            self.revision = self.revision.wrapping_add(1);
                        }
                    }
                }
                Event::Folder(folder) => {
                    if self.folder != folder {
                        self.folder_transition = Some(crate::chats::FolderTransition {
                            chats: self.chats.clone(),
                            folder: self.folder,
                            ready: true,
                            started: Instant::now(),
                        });
                        self.folder_cache.insert(self.folder, self.chats.clone());
                        self.chats = self.folder_cache.get(&folder).cloned().unwrap_or_default();
                        self.folder_pending = true;
                    }
                    self.folder = folder;
                    self.search_focused = false;
                    self.busy = false;
                    self.search.clear();
                }

                Event::NightWarning(data) => {
                    self.warning = crate::ui::confirm::Confirm::decode(&data);
                    self.busy = false;
                }
                Event::Night(value) => {
                    if self.night != value {
                        self.night_changed = Instant::now();
                    }
                    self.night = value;
                    self.busy = false;
                }
                Event::Palette(revision, data) => {
                    self.palette_revision = revision;
                    if let Some(old) = self.background.take() {
                        self.retired_images.push(old);
                    }
                    self.palette = data
                        .split(',')
                        .filter_map(|pair| {
                            let (from, to) = pair.split_once('=')?;
                            Some((
                                u32::from_str_radix(from, 16).ok()?,
                                u32::from_str_radix(to, 16).ok()?,
                            ))
                        })
                        .collect();
                }
                Event::Settings(data) => {
                    if let Some(rows) = crate::menu::decode_rows(&data) {
                        self.settings_rows = rows;
                    }
                }
                Event::Notice(data) => {
                    if let Some(text) = crate::codec::unhex_limited(&data, 4096)
                        .and_then(|bytes| String::from_utf8(bytes).ok())
                    {
                        self.notice = Some((Instant::now(), text));
                    }
                }
                Event::Preferences(data) => {
                    let (section, data) = data
                        .split_once('|')
                        .unwrap_or(("notifications", data.as_str()));
                    if section == "notification_profile" {
                        self.notification_profile = data.parse().ok();
                        continue;
                    }
                    if section == "notification_dialog" {
                        self.notification_dialog_rows = Some(data.to_owned());
                        continue;
                    }
                    let current = match section {
                        "notifications" => &mut self.preferences,
                        "reactions" => &mut self.reaction_preferences,
                        "private" => &mut self.notification_preferences[0],
                        "groups" => &mut self.notification_preferences[1],
                        "channels" => &mut self.notification_preferences[2],
                        _ => continue,
                    };
                    if let Some(rows) = crate::settings::preferences::decode(data, current) {
                        *current = rows;
                    }
                }
                Event::ProfileMusic(data) => {
                    if let Some(list) = crate::profile::playlist::List::decode(&data) {
                        if self.profile_music.as_ref().is_none_or(|old| {
                            old.peer != list.peer || old.generation != list.generation
                        }) {
                            self.profile_music_covers.clear();
                        }
                        self.profile_music = Some(list);
                    }
                }
                Event::ProfileMusicCover(data) => {
                    let parsed = (|| {
                        let mut fields = data.splitn(4, '|');
                        Some((
                            fields.next()?.parse::<u64>().ok()?,
                            fields.next()?.parse::<u64>().ok()?,
                            fields.next()?.parse::<u64>().ok()?,
                            fields.next()?,
                        ))
                    })();
                    if let Some((peer, generation, id, bytes)) = parsed {
                        if self.profile_music.as_ref().is_some_and(|list| {
                            list.peer == peer
                                && list.generation == generation
                                && list
                                    .tracks
                                    .iter()
                                    .any(|track| track.id == id && track.cover)
                        }) {
                            let cover = crate::profile::playlist::decode_cover(bytes).map(Arc::new);
                            while self.profile_music_covers.len() >= 32 {
                                self.profile_music_covers.pop_first();
                            }
                            self.profile_music_covers.insert(id, cover);
                        }
                    }
                }
                Event::UserProfile(data) => {
                    if let Some(profile) =
                        crate::profile::Profile::decode(&data, self.user_profile.as_ref())
                    {
                        self.user_profile = Some(profile);
                    }
                }
                Event::PeerGifts(data) => {
                    if let Some(gifts) = crate::profile::gifts::Gifts::decode(&data) {
                        if self.user_gifts.as_ref().is_none_or(|old| {
                            old.peer != gifts.peer || old.generation != gifts.generation
                        }) {
                            self.gift_assets.clear();
                        }
                        self.user_gifts = Some(gifts);
                    }
                }
                Event::GiftAsset(data) => {
                    let parsed = (|| {
                        let mut f = data.splitn(5, '|');
                        let (peer, generation, index) = (
                            f.next()?.parse::<u64>().ok()?,
                            f.next()?.parse::<u64>().ok()?,
                            f.next()?.parse::<u32>().ok()?,
                        );
                        let kind = match f.next()? {
                            "j" => 'j',
                            "p" => 'p',
                            "e" => 'e',
                            _ => return None,
                        };
                        let bytes = crate::codec::unhex_limited(f.next()?, 5 * 1024 * 1024)?;
                        Some((peer, generation, index, kind, Arc::<[u8]>::from(bytes)))
                    })();
                    if let Some((peer, generation, index, kind, bytes)) = parsed {
                        if self.user_gifts.as_ref().is_some_and(|gifts| {
                            gifts.peer == peer
                                && gifts.generation == generation
                                && gifts.entries.iter().any(|gift| gift.index == index)
                        }) {
                            while self.gift_assets.len() >= 16 {
                                self.gift_assets.pop_first();
                            }
                            self.gift_assets.insert(index, (kind, bytes));
                        }
                    }
                }
                Event::PeerStatus(data) => {
                    self.peer_status = (|| {
                        let mut fields = data.split('|');
                        Some((
                            fields.next()?.parse().ok()?,
                            String::from_utf8(crate::codec::unhex_limited(fields.next()?, 8192)?)
                                .ok()?,
                            fields.next()? == "1",
                        ))
                    })();
                }
                Event::HistoryPosition(peer, id, found) => {
                    self.history_position = Some((peer, id, found))
                }
                Event::Menu(data) => {
                    if let Some(rows) = crate::menu::decode_rows(&data) {
                        self.menu_rows = rows;
                    }
                }
                Event::Profile(data) => {
                    if let Some(profile) = crate::menu::decode_profile(&data) {
                        self.profile = Some(profile);
                    }
                }
                Event::Action => {
                    self.busy = false;
                }
                Event::Sent => {
                    self.compose.clear();
                    self.busy = false;
                }
                Event::Session => {
                    self.notification_session_reset = true;
                    self.notification_preferences = std::array::from_fn(|_| Vec::new());
                    self.notification_dialog_rows = None;
                    self.notification_profile = None;
                    self.preferences.clear();
                    self.reaction_preferences.clear();
                    self.native_visible = false;
                    let _ = std::fs::write(profile_directory().join("ui_session"), "1");
                    self.loading_dialogs = true;
                    self.show(Page::Chats, false);
                }
                Event::DialogsReady => {
                    if self.loading_dialogs {
                        self.loading_dialogs = false;
                        self.dialogs_shown = Instant::now();
                    }
                }
                Event::Background(_) => {}
                Event::BackgroundDecoded(revision, image) => {
                    if revision != self.palette_revision {
                        continue;
                    }
                    self.background_revision = self.background_revision.wrapping_add(1);
                    if let Some(old) = self.background.take() {
                        self.retired_images.push(old);
                    }
                    self.background = image.map(|pixels| {
                        Arc::new(gpui::RenderImage::new([image::Frame::new(pixels)]))
                    });
                }
                Event::Chats(data) => {
                    if let Some(chats) = crate::chats::decode(&data, &self.chats) {
                        if let Some(transition) =
                            self.folder_transition.as_mut().filter(|s| !s.ready)
                        {
                            transition.ready = true;
                            transition.started = Instant::now();
                        }
                        if let Some(chat) = chats
                            .iter()
                            .find(|chat| Some(chat.id) == self.selected_chat)
                        {
                            self.active_chat = Some(chat.clone());
                        }
                        for chat in &chats {
                            if chat.id != 0 {
                                self.known_chats.insert(chat.id, chat.clone());
                            }
                        }
                        self.folder_cache.insert(self.folder, chats.clone());
                        self.folder_pending = false;
                        self.chats = chats;
                    }
                }
                Event::Qr => {
                    if self.page == Page::Chats {
                        self.require_login();
                        self.show(Page::Qr, false);
                    }
                    if self.pending == Some(Page::Qr) && self.page == Page::Phone {
                        self.show(Page::Qr, true);
                        self.pending = None;
                    }
                }
                Event::Frame(frame) => {
                    if self.page == Page::Qr {
                        if let Some(image) = qr::decode(&frame) {
                            self.qr = Some(Arc::new(image));
                        }
                    }
                }
                Event::Phone => {
                    self.require_login();
                    self.pending = None;
                    self.show(Page::Phone, false)
                }
                Event::Code(length) => {
                    self.require_login();
                    self.length = length;
                    self.code.clear();
                    self.show(Page::Code, false);
                }
                Event::Error => {
                    self.busy = false;
                    self.error = Some(match self.page {
                        Page::Phone => "Check the phone number and try again.",
                        Page::Code => "Please check the confirmation code.",
                        _ => "Unable to connect. Please try again.",
                    });
                }
                Event::Native => {
                    self.native_visible = true;
                    return true;
                }
                Event::Closed => {
                    self.native = None;
                    self.show(Page::Start, true);
                    self.error = Some("The login service closed.");
                }
            }
        }
        if self.native.as_mut().is_some_and(Backend::stopped) {
            self.native = None;
            self.busy = false;
            self.error = Some("The login service stopped.");
        }
        if self.busy && self.requested.elapsed() > Duration::from_secs(12) {
            self.busy = false;
            self.revision = self.revision.wrapping_add(1);
            self.error = Some("No response yet. Check your connection.");
        }
        if self.page == Page::Qr {
            let frame = self
                .native
                .as_ref()
                .and_then(|b| b.frame.lock().ok()?.take());
            if let Some(frame) = frame {
                if let Some(image) = qr::decode(&frame) {
                    if let Some(old) = self.qr.replace(Arc::new(image)) {
                        self.retired_images.push(old);
                    }
                    self.revision = self.revision.wrapping_add(1);
                }
            }
        }
        if let Some(data) = self
            .native
            .as_ref()
            .and_then(|backend| backend.illustration.lock().ok()?.take())
        {
            if let Some(image) = crate::ui::icons::decode(&data) {
                if let Some(old) = self.illustration.replace(image) {
                    self.retired_images.push(old);
                }
                self.revision = self.revision.wrapping_add(1);
            }
        }
        false
    }

    pub fn select(&mut self, index: usize) {
        if index >= self.countries.len() {
            return;
        }
        self.selected = index;
        self.show(Page::Phone, true);
    }

    pub fn next(&mut self) {
        if self.busy && self.page != Page::Chats {
            return;
        }
        match self.page {
            Page::Chats if self.can_send && !self.compose.trim().is_empty() => {
                let encoded = self
                    .compose
                    .as_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                self.command(&format!("send:{encoded}"));
            }
            Page::Start => self.start(),
            Page::Phone => {
                let country = &self.countries[self.selected];
                if self.phone.is_empty() || self.phone.len() + country.prefix.len() > 15 {
                    self.error = Some("Invalid phone number. Please try again.");
                } else {
                    self.command(&format!(
                        "number:{}|{}|{}",
                        country.iso, country.prefix, self.phone
                    ));
                }
            }
            Page::Countries => {
                if let Some(index) = self.countries.iter().position(|c| c.matches(&self.search)) {
                    self.select(index)
                }
            }
            Page::Code if self.code.len() == self.length => {
                self.command(&format!("code:{}", self.code))
            }
            _ => {}
        }
    }

    pub fn key(&mut self, event: &KeyDownEvent, cx: &mut App) {
        let key = &event.keystroke;
        if key.key == "escape" {
            match self.page {
                Page::Countries => self.show(Page::Phone, true),
                Page::Phone => self.command("qr"),
                Page::Qr => self.show(Page::Start, true),
                Page::Code => self.command("native"),
                Page::Chats => {
                    self.selected_chat = None;
                    self.messages.clear();
                    self.compose.clear();
                }
                Page::Start => {}
            }
            return;
        }
        if self.busy && self.page != Page::Chats {
            return;
        }
        if key.key == "enter" {
            self.next();
            return;
        }
        let text = if key.modifiers.control && key.key == "v" {
            cx.read_from_clipboard()
                .and_then(|c| c.text())
                .unwrap_or_default()
        } else {
            key.key_char.clone().unwrap_or_else(|| key.key.clone())
        };
        let field = match self.page {
            Page::Chats if self.search_focused => &mut self.search,
            Page::Chats if self.can_send => &mut self.compose,
            Page::Countries => &mut self.search,
            Page::Chats if self.selected_chat.is_none() => &mut self.search,
            Page::Phone => &mut self.phone,
            Page::Code => &mut self.code,
            _ => return,
        };
        if key.key == "backspace" {
            field.pop();
            self.error = None;
            return;
        }
        if key.key_char.is_none() && key.key.len() > 1 && !key.modifiers.control {
            return;
        }
        let limit = match self.page {
            Page::Chats if self.selected_chat.is_some() => 16384,
            Page::Countries | Page::Chats => 64,
            Page::Phone => 15,
            _ => self.length,
        };
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        for ch in text.chars() {
            if field.len() >= limit {
                break;
            }
            if ch.is_ascii_digit()
                || (matches!(self.page, Page::Countries | Page::Chats) && !ch.is_control())
                || (self.page == Page::Chats && self.selected_chat.is_some() && ch == '\n')
            {
                field.push(ch);
            }
        }
        self.error = None;
        if self.page == Page::Code && self.code.len() == self.length && self.length > 0 {
            self.next();
        }
    }
}

fn profile_directory() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .join("PortalGramProfile")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_text_returns_to_its_peer_and_preserves_new_typing() {
        let mut login = Login::new();
        login.selected_chat = Some(2);
        login.compose = "new draft".to_owned();
        login.restore_text(1, "failed message");
        assert_eq!(login.compose, "new draft");
        assert_eq!(login.drafts[&1], "failed message");
        login.restore_text(2, "earlier message");
        assert_eq!(login.compose, "earlier message\nnew draft");
    }

    #[test]
    fn phone_navigation_does_not_restart_the_welcome_cover() {
        let mut login = Login::new();
        login.show(Page::Qr, false);
        assert!(login.cover_transition);
        login.show(Page::Phone, false);
        assert!(!login.cover_transition);
        login.show(Page::Qr, true);
        assert!(!login.cover_transition);
        login.show(Page::Start, true);
        assert!(login.cover_transition);
    }
}
