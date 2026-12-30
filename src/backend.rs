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
    EmojiIcon(String),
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
        _ if line.starts_with("PG:EMOJI_ICON:") => Event::EmojiIcon(line[14..].to_owned()),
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

pub struct Backend {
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
            for line in io::BufReader::new(output).lines().map_while(Result::ok) {
                if let Some(event) = parse(&line) {
                    if let Event::Palette(_, data) = event {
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
            child,
            frame,
            illustration,
            input: commands,
            events,
        })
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
