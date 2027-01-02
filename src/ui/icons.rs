use gpui::Img;
use std::cell::Cell;
use std::sync::Arc;
#[derive(Clone)]
pub struct Icon {
    raster: super::raster::Monochrome,
    original: u32,
    current: u32,
    width: f32,
    height: f32,
    density: Cell<f32>,
}
impl Icon {
    fn new(bytes: [&'static [u8]; 3]) -> Self {
        let buffer = image::load_from_memory(bytes[0]).unwrap().into_rgba8();
        let rgba = buffer.get_pixel(0, 0).0;
        let color = u32::from_be_bytes([0, rgba[0], rgba[1], rgba[2]]);
        Self {
            original: color,
            current: color,
            raster: super::raster::Monochrome::decode(bytes[2]),
            width: u32::from_be_bytes(bytes[0][16..20].try_into().unwrap()) as f32,
            height: u32::from_be_bytes(bytes[0][20..24].try_into().unwrap()) as f32,
            density: Cell::new(1.),
        }
    }
    fn tint(&mut self, palette: &std::collections::BTreeMap<u32, u32>) {
        let color = palette
            .get(&self.original)
            .copied()
            .unwrap_or(self.original);
        if color == self.current || self.original == 0xffffff {
            return;
        }
        self.current = color;
    }

    pub(crate) fn foreground(&self) -> u32 {
        self.current
    }
    pub fn render(&self) -> Img {
        self.raster
            .render(self.width, self.height, self.density.get(), self.current)
    }
    pub(crate) fn render_tinted(&self, color: u32) -> Img {
        self.raster
            .render(self.width, self.height, self.density.get(), color)
    }
    pub(crate) fn dimensions(&self) -> (f32, f32) {
        (self.width, self.height)
    }
    pub(crate) fn set_density(&self, scale: f32) {
        self.density.set(scale);
    }
}
pub struct Icons {
    pub folder_icons: Vec<[Icon; 2]>,
    pub shadow: Icon,
    pub kit: std::collections::BTreeMap<&'static str, Icon>,
    pub(crate) minimize: Icon,
    pub(crate) maximize: Icon,
    pub(crate) restore: Icon,
    pub close: Icon,
    pub back: Icon,
    pub menu: Icon,
    pub send: Icon,
    pub transcribe: Icon,
    pub rows: Vec<Icon>,
    pub received: Icon,
    pub round_mute: Icon,
    pub inverted_receipts: Vec<Icon>,
    pub sent: Icon,
    pub sending: Icon,
    pub attach: Icon,
    pub emoji: Icon,
    pub record: Icon,
    pub play: Icon,
    pub pause: Icon,
    pub tail_in: Icon,
    pub tail_out: Icon,
    pub dropdown: Icon,
}

impl Icons {
    pub fn new() -> Self {
        macro_rules! mask {
            ($name:literal) => {
                Icon::new([
                    include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".png")),
                    include_bytes!(concat!(env!("OUT_DIR"), "/", $name, "@2x.png")),
                    include_bytes!(concat!(env!("OUT_DIR"), "/", $name, "@3x.png")),
                ])
            };
        }
        let mut result = Self {
            folder_icons: include!(concat!(env!("OUT_DIR"), "/filter_icons.rs")),
            kit: [
                ("file_download", mask!("history_file_download")),
                ("file_cancel", mask!("history_file_cancel")),
                ("file_document", mask!("history_file_document")),
                ("file_image", mask!("history_file_image")),
                ("viewer_download", mask!("viewer_download")),
                ("viewer_share", mask!("viewer_share")),
                ("viewer_rotate", mask!("viewer_rotate")),
                ("viewer_next", mask!("viewer_next")),
                ("viewer_previous", mask!("viewer_previous")),
                ("viewer_close", mask!("viewer_close")),
                ("viewer_more", mask!("viewer_more")),
                ("viewer_play", mask!("viewer_play")),
                ("viewer_pause", mask!("viewer_pause")),
                ("viewer_volume_off", mask!("viewer_volume_off")),
                ("viewer_volume_on", mask!("viewer_volume_on")),
                ("profile", mask!("kit_profile")),
                ("dock_bounce", mask!("kit_dock_bounce")),
                ("invite", mask!("kit_invite")),
                ("pin", mask!("kit_pin")),
                ("calls_receive", mask!("kit_calls_receive")),
                ("group_reactions", mask!("kit_group_reactions")),
                ("mark_unread", mask!("kit_mark_unread")),
                ("create_poll", mask!("kit_create_poll")),
                ("profile_message", mask!("kit_profile_message")),
                ("profile_mute", mask!("kit_profile_mute")),
                ("profile_unmute", mask!("kit_profile_unmute")),
                ("profile_music_arrow", mask!("kit_profile_music_arrow")),
                ("profile_song_play", mask!("kit_profile_song_play")),
                ("profile_song_pause", mask!("kit_profile_song_pause")),
                ("profile_song_download", mask!("kit_profile_song_download")),
                ("profile_song_cancel", mask!("kit_profile_song_cancel")),
                (
                    "profile_song_corner_download",
                    mask!("kit_profile_song_corner_download"),
                ),
                (
                    "profile_song_corner_cancel",
                    mask!("kit_profile_song_corner_cancel"),
                ),
                ("profile_set_photo", mask!("kit_profile_set_photo")),
                ("profile_add_story", mask!("kit_profile_add_story")),
                ("profile_edit_info", mask!("kit_profile_edit_info")),
                ("profile_call", mask!("kit_profile_call")),
                ("profile_more", mask!("kit_profile_more")),
                ("profile_close", mask!("kit_profile_close")),
                ("notify_sound", mask!("kit_notify_sound")),
                ("notify_monitor", mask!("kit_notify_monitor")),
                ("notify_check", mask!("kit_notify_check")),
                ("profile_edit", mask!("kit_profile_edit")),
                ("profile_delete", mask!("kit_profile_delete")),
                ("profile_block", mask!("kit_profile_block")),
                ("profile_gifts", mask!("kit_profile_gifts")),
                ("profile_posts", mask!("kit_profile_posts")),
                ("rating_gifts", mask!("kit_rating_gifts")),
                ("rating_users", mask!("kit_rating_users")),
                ("rating_refund", mask!("kit_rating_refund")),
                ("rating_crown", mask!("kit_rating_crown")),
                ("rating_warning", mask!("kit_rating_warning")),
                ("media_photos", mask!("kit_media_photos")),
                ("media_videos", mask!("kit_media_videos")),
                ("media_files", mask!("kit_media_files")),
                ("media_music", mask!("kit_media_music")),
                ("media_voice", mask!("kit_media_voice")),
                ("media_links", mask!("kit_media_links")),
                ("media_gif", mask!("kit_media_gif")),
                ("gift_star", mask!("kit_gift_star")),
                ("history_down", mask!("kit_history_down")),
                ("dialog_sent", mask!("kit_dialog_sent")),
                ("dialog_received", mask!("kit_dialog_received")),
                ("dialog_sending", mask!("kit_dialog_sending")),
                ("dialog_sent_active", mask!("kit_dialog_sent_active")),
                (
                    "dialog_received_active",
                    mask!("kit_dialog_received_active"),
                ),
                ("dialog_sending_active", mask!("kit_dialog_sending_active")),
                ("name_show", mask!("kit_name_show")),
                ("phone", mask!("kit_phone")),
                ("saved_messages", mask!("kit_saved_messages")),
                ("news-24x24", mask!("kit_news-24x24")),
                ("wallet-24x24", mask!("kit_wallet-24x24")),
                ("info_notifications", mask!("kit_info_notifications")),
                ("lock", mask!("kit_lock")),
                ("chat_bubble", mask!("kit_chat_bubble")),
                ("show_in_folder", mask!("kit_show_in_folder")),
                ("manage", mask!("kit_manage")),
                ("unmute", mask!("kit_unmute")),
                ("power_usage", mask!("kit_power_usage")),
                ("translate", mask!("kit_translate")),
                ("show_in_chat", mask!("kit_show_in_chat")),
                ("premium", mask!("kit_premium")),
                ("star", mask!("kit_star")),
                ("gift_premium", mask!("kit_gift_premium")),
                ("shop", mask!("kit_shop")),
                ("faq", mask!("kit_faq")),
                ("emoji_objects", mask!("kit_emoji_objects")),
                ("settings", mask!("kit_settings")),
                ("colors", mask!("kit_colors")),
                ("channel", mask!("kit_channel")),
                ("groups", mask!("kit_groups")),
                ("signed", mask!("kit_signed")),
                ("night_mode", mask!("kit_night_mode")),
                ("add_account", mask!("kit_add_account")),
                ("sidebar_menu", mask!("kit_sidebar_menu")),
                ("settings_add", mask!("kit_settings_add")),
                ("submenu_arrow", mask!("kit_submenu_arrow")),
                ("reply", mask!("kit_reply")),
                ("compose_reply", mask!("kit_compose_reply")),
                ("reply_cancel", mask!("reply_cancel")),
                ("edit", mask!("kit_edit")),
                ("leave", mask!("kit_leave")),
                ("info_back", mask!("kit_info_back")),
                ("info_close", mask!("kit_info_close")),
                ("top_bar_search", mask!("kit_top_bar_search")),
                ("title_menu_dots", mask!("kit_title_menu_dots")),
                ("picker_stickers", mask!("kit_picker_stickers")),
                ("picker_lock", mask!("kit_picker_lock")),
                ("picker_recent", mask!("kit_picker_recent")),
                ("picker_people", mask!("kit_picker_people")),
                ("picker_nature", mask!("kit_picker_nature")),
                ("picker_food", mask!("kit_picker_food")),
                ("picker_activity", mask!("kit_picker_activity")),
                ("picker_travel", mask!("kit_picker_travel")),
                ("picker_objects", mask!("kit_picker_objects")),
                ("picker_symbols", mask!("kit_picker_symbols")),
                ("picker_settings", mask!("kit_picker_settings")),
                ("picker_search", mask!("kit_picker_search")),
            ]
            .into(),
            shadow: mask!("slide_shadow"),
            minimize: mask!("title_button_minimize"),
            maximize: mask!("title_button_maximize"),
            restore: mask!("title_button_restore"),
            close: mask!("title_button_close"),
            back: mask!("box_button_back"),
            menu: mask!("dialogs_menu"),
            send: mask!("input_send"),
            transcribe: mask!("voice_to_text"),
            rows: vec![
                mask!("row_profile"),
                mask!("row_groups"),
                mask!("row_channel"),
                mask!("row_name_show"),
                mask!("row_phone"),
                mask!("row_saved_messages"),
                mask!("row_settings"),
            ],
            received: mask!("history_received"),
            round_mute: mask!("round_mute"),
            inverted_receipts: vec![
                mask!("white_sending"),
                mask!("white_sent"),
                mask!("white_received"),
            ],
            sent: mask!("history_sent"),
            sending: mask!("receipt_sending"),
            attach: mask!("input_attach"),
            emoji: mask!("input_smile_face"),
            record: mask!("input_record"),
            play: mask!("history_file_play"),
            pause: mask!("history_file_pause"),
            tail_in: mask!("bubble_tail_in"),
            tail_out: mask!("bubble_tail_out"),
            dropdown: mask!("intro_country_dropdown"),
        };
        result
            .kit
            .extend(include!(concat!(env!("OUT_DIR"), "/level_icons.rs")));
        result
    }
}

impl Icons {
    pub fn set_palette(&mut self, colors: &std::collections::BTreeMap<u32, u32>, active: bool) {
        let mut palette = colors.clone();
        if active {
            if let Some(color) = palette.get(&0x576674).copied() {
                palette.insert(0x576673, color);
            }
        }
        for icon in [
            &mut self.minimize,
            &mut self.maximize,
            &mut self.restore,
            &mut self.close,
            &mut self.back,
            &mut self.menu,
            &mut self.send,
            &mut self.transcribe,
            &mut self.received,
            &mut self.round_mute,
            &mut self.sent,
            &mut self.sending,
            &mut self.attach,
            &mut self.emoji,
            &mut self.record,
            &mut self.play,
            &mut self.pause,
            &mut self.tail_in,
            &mut self.tail_out,
            &mut self.dropdown,
        ] {
            icon.tint(&palette);
        }
        for icon in self
            .rows
            .iter_mut()
            .chain(self.inverted_receipts.iter_mut())
            .chain(self.kit.values_mut())
            .chain(self.folder_icons.iter_mut().flatten())
        {
            icon.tint(&palette);
        }
    }

    pub fn set_scale(&self, scale: f32) {
        let density = scale;
        for icon in [
            &self.shadow,
            &self.minimize,
            &self.maximize,
            &self.restore,
            &self.close,
            &self.back,
            &self.menu,
            &self.send,
            &self.transcribe,
            &self.received,
            &self.round_mute,
            &self.sent,
            &self.sending,
            &self.attach,
            &self.emoji,
            &self.record,
            &self.play,
            &self.pause,
            &self.tail_in,
            &self.tail_out,
            &self.dropdown,
        ] {
            icon.density.set(density);
        }
        for icon in self
            .rows
            .iter()
            .chain(self.inverted_receipts.iter())
            .chain(self.kit.values())
            .chain(self.folder_icons.iter().flatten())
        {
            icon.density.set(density);
        }
    }

    pub fn receipt(&self, state: u8) -> Icon {
        match state {
            1 | 4 => self.sending.clone(),
            2 => self.sent.clone(),
            _ => self.received.clone(),
        }
    }
}

pub fn decode(data: &str) -> Option<Arc<gpui::RenderImage>> {
    let bytes = crate::chats::unhex(data)?;
    let mut buffer = image::load_from_memory(&bytes).ok()?.into_rgba8();
    if buffer.width() > 1024 || buffer.height() > 1024 {
        return None;
    }
    for pixel in buffer.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(gpui::RenderImage::new([image::Frame::new(
        buffer,
    )])))
}
