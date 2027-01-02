#[path = "backend/artwork.rs"]
mod artwork;
use std::{
    io::{self, BufRead, Write},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
};

pub enum SendUpdate {
    Accepted {
        nonce: u64,
        peer: u64,
        id: i64,
        animate: bool,
    },
    Mapped {
        nonce: u64,
        id: i64,
    },
    Rejected {
        nonce: u64,
        restore: bool,
    },
}

static PALETTE_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

struct BackgroundWork {
    pending: Option<(u64, String)>,
    closed: bool,
}

struct RoundWork {
    pending: std::collections::BTreeMap<(u64, i64), (u64, String)>,
    closed: bool,
}

fn decode_background(data: &str) -> Option<image::RgbaImage> {
    if data.is_empty() {
        return None;
    }
    let bytes = crate::codec::unhex_limited(data, 64_000_000)?;
    let mut image = image::load_from_memory(&bytes).ok()?.into_rgba8();
    if image.width() > 4096 || image.height() > 4096 {
        return None;
    }
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(image)
}

fn decode_round(data: &str) -> Option<image::RgbaImage> {
    let bytes = crate::codec::unhex_limited(data, 4_000_000)?;
    let mut image = image::load_from_memory(&bytes).ok()?.into_rgba8();
    if image.width() != image.height() || !(120..=960).contains(&image.width()) {
        return None;
    }
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(image)
}

pub enum Event {
    InlineAsset(String),
    StickerPack(String),
    PackAsset(String),
    PackSent(String),
    MediaSent(String),
    Picker(String),
    PickerAsset(String),
    PickerSent(String),
    Search(String),
    SearchOption(String),
    ProfileMusic(String),
    ProfileMusicCover(String),
    PeerGifts(String),
    GiftAsset(String),
    UserProfile(String),
    PeerStatus(String),
    Notice(String),
    Preferences(String),
    HistoryPosition(u64, i64, bool),
    Media(String),
    Artwork(u64, i64, u32, u32, String),
    ArtworkShared(u64, i64, u32, u32, String, u32, u32, u32),
    Form(String),
    Select(i64),
    Confirm(String),
    Reply(String),
    Context(String),
    Sending(SendUpdate),
    Settings(String),
    ChatState(String),
    Illustration(String),
    Filters(String),
    Filter(i32),
    Palette(u64, String),
    Night(bool),
    NightWarning(String),
    Round(u64, i64, u64, String),
    RoundDecoded(u64, i64, u64, Option<image::RgbaImage>),
    Folder(bool),
    Menu(String),
    Profile(String),
    Action,
    Sent,
    Session,
    DialogsReady,
    Background(String),
    BackgroundDecoded(u64, Option<image::RgbaImage>),
    History(String),
    Chats(String),
    Qr,
    Frame(String),
    Phone,
    Code(usize),
    Error,
    Native,
    Closed,
}

fn parse(line: &str) -> Option<Event> {
    if let Some(data) = line.strip_prefix("PG:MEDIA:") {
        return (data.len() <= 2 * portalgram::media::decode::MAX_BYTES + 1024)
            .then(|| Event::Media(data.to_owned()));
    }
    if let Some(data) = line.strip_prefix("PG:ARTWORK_SHARED:") {
        let mut fields = data.split('|');
        return Some(Event::ArtworkShared(
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.to_owned(),
            fields.next()?.parse().ok()?,
            fields
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|v| (1..=3).contains(v))
                .unwrap_or(2),
            fields
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|v| *v <= 100)
                .unwrap_or(0),
        ));
    }
    if let Some(data) = line.strip_prefix("PG:ARTWORK:") {
        let mut fields = data.splitn(5, '|');
        return Some(Event::Artwork(
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.to_owned(),
        ));
    }
    if let Some(data) = line.strip_prefix("PG:ROUND:") {
        let mut fields = data.splitn(4, ':');
        return Some(Event::Round(
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.parse().ok()?,
            fields.next()?.to_owned(),
        ));
    }
    for (prefix, kind) in [
        ("PG:SEND_ACCEPTED:", 0),
        ("PG:SEND_ID:", 1),
        ("PG:SEND_REJECTED:", 2),
    ] {
        if let Some(data) = line.strip_prefix(prefix) {
            let mut fields = data.split('|');
            let nonce = fields.next()?.parse().ok()?;
            return Some(Event::Sending(match kind {
                0 => SendUpdate::Accepted {
                    nonce,
                    peer: fields.next()?.parse().ok()?,
                    id: fields.next()?.parse().ok()?,
                    animate: fields.next()? == "1",
                },
                1 => SendUpdate::Mapped {
                    nonce,
                    id: fields.next()?.parse().ok()?,
                },
                _ => SendUpdate::Rejected {
                    nonce,
                    restore: fields.next()? == "1",
                },
            }));
        }
    }
    Some(match line {
        _ if line.starts_with("PG:MEDIA_SENT:") => Event::MediaSent(line[14..].to_owned()),
        _ if line.starts_with("PG:STICKER_PACK:") => Event::StickerPack(line[16..].to_owned()),
        _ if line.starts_with("PG:PACK_ASSET:") => Event::PackAsset(line[14..].to_owned()),
        _ if line.starts_with("PG:PACK_SENT:") => Event::PackSent(line[13..].to_owned()),
        _ if line.starts_with("PG:INLINE_ASSET:") => Event::InlineAsset(line[16..].to_owned()),
        _ if line.starts_with("PG:SEARCH_OPTION:") => Event::SearchOption(line[17..].to_owned()),
        _ if line.starts_with("PG:PICKER_SENT:") => Event::PickerSent(line[15..].to_owned()),
        _ if line.starts_with("PG:PICKER_ASSET:") => Event::PickerAsset(line[16..].to_owned()),
        _ if line.starts_with("PG:PICKER:") => Event::Picker(line[10..].to_owned()),
        _ if line.starts_with("PG:SEARCH:") => Event::Search(line[10..].to_owned()),
        _ if line.starts_with("PG:PROFILE_MUSIC:") => Event::ProfileMusic(line[17..].to_owned()),
        _ if line.starts_with("PG:PROFILE_MUSIC_COVER:") => {
            Event::ProfileMusicCover(line[23..].to_owned())
        }
        _ if line.starts_with("PG:PEER_GIFTS:") => Event::PeerGifts(line[14..].to_owned()),
        _ if line.starts_with("PG:GIFT_ASSET:") => Event::GiftAsset(line[14..].to_owned()),
        _ if line.starts_with("PG:PEER_PROFILE:") => Event::UserProfile(line[16..].to_owned()),
        _ if line.starts_with("PG:PEER_STATUS:") => Event::PeerStatus(line[15..].to_owned()),
        _ if line.starts_with("PG:HISTORY_POSITION:") => {
            let mut f = line[20..].split('|');
            Event::HistoryPosition(
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
                f.next()? == "1",
            )
        }
        _ if line.starts_with("PG:PREFERENCES:") => Event::Preferences(line[15..].to_owned()),
        _ if line.starts_with("PG:NOTICE:") => Event::Notice(line[10..].to_owned()),
        _ if line.starts_with("PG:FORM:") => Event::Form(line[8..].to_owned()),
        _ if line.starts_with("PG:SELECT:") => Event::Select(line[10..].parse().ok()?),
        _ if line.starts_with("PG:CONFIRM:") => Event::Confirm(line[11..].to_owned()),
        _ if line.starts_with("PG:COMPOSE_REPLY:") => Event::Reply(line[17..].to_owned()),
        _ if line.starts_with("PG:CONTEXT:") => Event::Context(line[11..].to_owned()),
        _ if line.starts_with("PG:ILLUSTRATION:") => Event::Illustration(line[16..].to_owned()),
        _ if line.starts_with("PG:CHAT_STATE:") => Event::ChatState(line[14..].to_owned()),
        _ if line.starts_with("PG:FILTERS:") => Event::Filters(line[11..].to_owned()),
        _ if line.starts_with("PG:FILTER:") => Event::Filter(line[10..].parse().ok()?),
        _ if line.starts_with("PG:HISTORY:") => Event::History(line[11..].to_owned()),
        _ if line.starts_with("PG:PALETTE:") => Event::Palette(0, line[11..].to_owned()),
        _ if line.starts_with("PG:NIGHT_WARNING:") => Event::NightWarning(line[17..].to_owned()),
        "PG:NIGHT:1" => Event::Night(true),
        "PG:NIGHT:0" => Event::Night(false),
        _ if line.starts_with("PG:SETTINGS:") => Event::Settings(line[12..].to_owned()),
        _ if line.starts_with("PG:MENU:") => Event::Menu(line[8..].to_owned()),
        _ if line.starts_with("PG:PROFILE:") => Event::Profile(line[11..].to_owned()),
        "PG:FOLDER:1" => Event::Folder(true),
        "PG:FOLDER:0" => Event::Folder(false),
        "PG:ACTION_OK" => Event::Action,
        "PG:SEND_OK" => Event::Sent,
        "PG:SESSION" => Event::Session,
        "PG:DIALOGS_READY" => Event::DialogsReady,
        _ if line.starts_with("PG:BACKGROUND:") => Event::Background(line[14..].to_owned()),
        _ if line.starts_with("PG:CHATS:") => Event::Chats(line[9..].to_owned()),
        "PG:QR" => Event::Qr,
        "PG:PHONE" => Event::Phone,
        "PG:ERROR" => Event::Error,
        "PG:NATIVE" => Event::Native,
        _ if line.starts_with("PG:IMAGE:") => Event::Frame(line[9..].to_owned()),
        _ => Event::Code(
            line.strip_prefix("PG:CODE:")?
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=12).contains(n))?,
        ),
    })
}

pub(crate) type ArtworkFrames =
    Arc<Mutex<std::collections::BTreeMap<(u64, i64), (image::RgbaImage, f32, f32)>>>;

fn decode_artwork(width: u32, height: u32, data: &str) -> Option<image::RgbaImage> {
    if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
        return None;
    }
    let bytes = crate::codec::unhex_limited(data, 4_194_304)?;
    image::RgbaImage::from_raw(width, height, bytes)
}

pub struct Backend {
    pub artwork: ArtworkFrames,
    child: Child,
    input: SyncSender<Vec<u8>>,
    pub events: Receiver<Event>,
    pub frame: Arc<Mutex<Option<String>>>,
    pub illustration: Arc<Mutex<Option<String>>>,
}

impl Backend {
    pub fn start() -> io::Result<Self> {
        let path = std::env::current_exe()?;
        let dir = path
            .parent()
            .ok_or_else(|| io::Error::other("Missing executable directory"))?;
        let profile = dir.join("PortalGramProfile");
        std::fs::create_dir_all(&profile)?;
        let mut child = Command::new(dir.join("PortalBackend.exe"))
            .current_dir(dir)
            .env("PORTALGRAM_START_QR", "1")
            .env("PORTALGRAM_PIPE", "1")
            .env("PORTALGRAM_CHAT_PREVIEW", "1")
            .args(["-noupdate", "-workdir"])
            .arg(profile)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("Missing input pipe"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("Missing output pipe"))?;
        let (sender, events) = mpsc::channel();
        let (commands, writer) = mpsc::sync_channel::<Vec<u8>>(64);
        let write_events = sender.clone();
        std::thread::spawn(move || {
            for mut bytes in writer {
                let result = input.write_all(&bytes);
                bytes.fill(0);
                if result.is_err() {
                    let _ = write_events.send(Event::Error);
                    break;
                }
            }
        });
        let frame = Arc::new(Mutex::new(None));
        let latest = frame.clone();
        let illustration = Arc::new(Mutex::new(None));
        let latest_illustration = illustration.clone();
        let artwork: ArtworkFrames = Arc::new(Mutex::new(std::collections::BTreeMap::new()));
        let latest_artwork = artwork.clone();
        let rounds = Arc::new((
            Mutex::new(RoundWork {
                pending: std::collections::BTreeMap::new(),
                closed: false,
            }),
            std::sync::Condvar::new(),
        ));
        let round_work = rounds.clone();
        let round_events = sender.clone();
        std::thread::spawn(move || {
            loop {
                let request = {
                    let (lock, ready) = &*round_work;
                    let mut state = lock.lock().unwrap();
                    while state.pending.is_empty() && !state.closed {
                        state = ready.wait(state).unwrap();
                    }
                    if state.closed {
                        return;
                    }
                    {
                        let ((peer, id), (serial, data)) = state.pending.pop_first().unwrap();
                        (peer, id, serial, data)
                    }
                };
                let image = decode_round(&request.3);
                if round_events
                    .send(Event::RoundDecoded(request.0, request.1, request.2, image))
                    .is_err()
                {
                    return;
                }
            }
        });
        let background = Arc::new((
            Mutex::new(BackgroundWork {
                pending: None,
                closed: false,
            }),
            std::sync::Condvar::new(),
        ));
        let work = background.clone();
        let decoded_events = sender.clone();
        std::thread::spawn(move || {
            loop {
                let request = {
                    let (lock, ready) = &*work;
                    let mut state = lock.lock().unwrap();
                    while state.pending.is_none() && !state.closed {
                        state = ready.wait(state).unwrap();
                    }
                    if state.closed {
                        return;
                    }
                    state.pending.take().unwrap()
                };
                let image = decode_background(&request.1);
                if decoded_events
                    .send(Event::BackgroundDecoded(request.0, image))
                    .is_err()
                {
                    return;
                }
            }
        });
        std::thread::spawn(move || {
            let mut palette = 0;
            let mut shared_artwork = artwork::Reader::default();
            for line in io::BufReader::new(output).lines().map_while(Result::ok) {
                if let Some(event) = parse(&line) {
                    if let Event::ArtworkShared(
                        peer,
                        id,
                        width,
                        height,
                        name,
                        sequence,
                        dpr,
                        bottom,
                    ) = event
                    {
                        if (1..=1024).contains(&width) && (1..=1024).contains(&height) {
                            if let Some(pixels) =
                                shared_artwork.read(&name, sequence, (width * height * 4) as usize)
                            {
                                if let Some(image) =
                                    image::RgbaImage::from_raw(width, height, pixels)
                                {
                                    let mut frames = latest_artwork.lock().unwrap();
                                    frames.retain(|(old_peer, _), _| *old_peer == peer);
                                    frames.insert((peer, id), (image, dpr as f32, bottom as f32));
                                    while frames.len() > 8 {
                                        frames.pop_first();
                                    }
                                }
                            }
                        }
                    } else if let Event::Artwork(peer, id, width, height, data) = event {
                        if let Some(image) = decode_artwork(width, height, &data) {
                            let mut frames = latest_artwork.lock().unwrap();
                            frames.retain(|(old_peer, _), _| *old_peer == peer);
                            frames.insert((peer, id), (image, 2., 0.));
                            while frames.len() > 8 {
                                frames.pop_first();
                            }
                        }
                    } else if let Event::Palette(_, data) = event {
                        palette =
                            PALETTE_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if sender.send(Event::Palette(palette, data)).is_err() {
                            break;
                        }
                    } else if let Event::Background(data) = event {
                        let (lock, ready) = &*background;
                        lock.lock().unwrap().pending = Some((palette, data));
                        ready.notify_one();
                    } else if let Event::Illustration(data) = event {
                        *latest_illustration.lock().unwrap() = Some(data);
                    } else if let Event::Frame(image) = event {
                        *latest.lock().unwrap() = Some(image);
                    } else if let Event::Round(peer, id, serial, png) = event {
                        let (lock, ready) = &*rounds;
                        let mut state = lock.lock().unwrap();
                        state.pending.retain(|(old_peer, _), _| *old_peer == peer);
                        state.pending.insert((peer, id), (serial, png));
                        while state.pending.len() > 60 {
                            state.pending.pop_first();
                        }
                        ready.notify_one();
                    } else if sender.send(event).is_err() {
                        break;
                    }
                }
            }
            let (lock, ready) = &*background;
            let mut state = lock.lock().unwrap();
            state.closed = true;
            state.pending = None;
            ready.notify_one();
            let (lock, ready) = &*rounds;
            let mut state = lock.lock().unwrap();
            state.closed = true;
            state.pending.clear();
            ready.notify_one();
            let _ = sender.send(Event::Closed);
        });
        Ok(Self {
            artwork,
            child,
            frame,
            illustration,
            input: commands,
            events,
        })
    }

    pub(crate) fn artwork_requests(&self) -> SyncSender<Vec<u8>> {
        self.input.clone()
    }

    pub fn send(&mut self, command: &str) -> io::Result<()> {
        if command.contains(['\r', '\n']) || command.len() > 32832 {
            return Err(io::Error::other("Invalid bridge command"));
        }
        let mut bytes = command.as_bytes().to_vec();
        bytes.push(b'\n');
        self.input.try_send(bytes).map_err(|error| match error {
            TrySendError::Full(_) => {
                io::Error::new(io::ErrorKind::WouldBlock, "Command queue is full")
            }
            TrySendError::Disconnected(_) => {
                io::Error::new(io::ErrorKind::BrokenPipe, "Command writer closed")
            }
        })
    }

    pub fn stopped(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_artwork_requires_exact_dimensions_and_preserves_alpha() {
        let image = super::decode_artwork(1, 1, "ff000080").unwrap();
        assert_eq!(image.as_raw(), &[255, 0, 0, 128]);
        assert!(super::decode_artwork(0, 1, "").is_none());
        assert!(super::decode_artwork(1025, 1, "").is_none());
        assert!(super::decode_artwork(2, 1, "ff000080").is_none());
    }

    #[test]
    fn only_known_events_are_accepted() {
        assert!(matches!(parse("PG:CODE:5"), Some(Event::Code(5))));
        assert!(parse("PG:CODE:100").is_none());
        assert!(parse("unexpected").is_none());
        assert!(matches!(
            parse("PG:SEND_ACCEPTED:7|42|-19|1"),
            Some(Event::Sending(SendUpdate::Accepted {
                nonce: 7,
                peer: 42,
                id: -19,
                animate: true
            }))
        ));
        assert!(matches!(
            parse("PG:SEND_ID:7|103"),
            Some(Event::Sending(SendUpdate::Mapped { nonce: 7, id: 103 }))
        ));
        assert!(matches!(
            parse("PG:SEND_REJECTED:7|1"),
            Some(Event::Sending(SendUpdate::Rejected {
                nonce: 7,
                restore: true
            }))
        ));
        assert!(parse("PG:SEND_ACCEPTED:7|42|invalid|1").is_none());
    }
}
