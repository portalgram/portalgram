#[allow(dead_code)]
#[path = "../src/backend.rs"]
mod backend;
#[path = "../src/codec.rs"]
mod codec;
use backend::{Backend, Event, SendUpdate};
use std::{
    collections::BTreeSet,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn unhex(data: &str) -> Option<String> {
    let bytes = data
        .as_bytes()
        .chunks_exact(2)
        .map(|p| {
            Some(char::from(p[0]).to_digit(16)? as u8 * 16 + char::from(p[1]).to_digit(16)? as u8)
        })
        .collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}

fn run(client: &mut Backend, send: bool, media: bool) -> Result<(), String> {
    let started = Instant::now();
    let mut saved = None;
    let mut before = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut submitted = None;
    let mut accepted = None;
    loop {
        if client.stopped() {
            return Err("The backend stopped".to_owned());
        }
        if started.elapsed() > Duration::from_secs(30) {
            return Err("Timed out without a verified result".to_owned());
        }
        let event = match client.events.recv_timeout(Duration::from_millis(100)) {
            Ok(event) => event,
            Err(_) => continue,
        };
        match event {
            Event::Chats(data) if saved.is_none() => {
                let payload = unhex(&data).ok_or("Invalid dialog payload")?;
                let candidates = payload
                    .lines()
                    .filter_map(|line| {
                        let fields = line.split('\t').collect::<Vec<_>>();
                        (fields.get(5) == Some(&"1"))
                            .then(|| fields[0].parse::<u64>().ok())
                            .flatten()
                    })
                    .collect::<Vec<_>>();
                if candidates.is_empty() {
                    continue;
                }
                if candidates.len() != 1 {
                    return Err("Expected one Saved Messages recipient; no message sent".to_owned());
                }
                saved = Some(candidates[0]);
                client
                    .send(&format!("open:{}", candidates[0]))
                    .map_err(|e| e.to_string())?;
            }
            Event::History(data) => {
                let payload = unhex(&data).ok_or("Invalid history payload")?;
                let mut lines = payload.lines();
                if lines.next().and_then(|s| s.parse::<u64>().ok()) != saved {
                    continue;
                }
                let rows = lines
                    .filter_map(|line| {
                        let fields = line.split('\t').collect::<Vec<_>>();
                        Some((
                            fields.first()?.parse::<i64>().ok()?,
                            fields.get(1)? == &"1",
                            unhex(fields.get(3)?)?,
                        ))
                    })
                    .collect::<Vec<_>>();
                if media {
                    match playback(client, saved.unwrap(), &payload) {
                        Err(error)
                            if started.elapsed() < Duration::from_secs(10)
                                && matches!(
                                    error.as_str(),
                                    "No voice test in Saved Messages"
                                        | "No long round-video test in Saved Messages"
                                ) =>
                        {
                            continue;
                        }
                        result => return result,
                    }
                }
                if submitted.is_none() {
                    before = rows.iter().map(|(id, _, _)| *id).collect();
                    if !send {
                        println!("Read-only probe: Saved Messages and history verified");
                        return Ok(());
                    }
                    submitted = Some(Instant::now());
                    client
                        .send("send2:19001|313233")
                        .map_err(|e| e.to_string())?;
                } else if rows.iter().any(|(id, out, text)| {
                    ids.contains(id) && !before.contains(id) && *out && text == "123"
                }) {
                    println!(
                        "Saved test verified: accepted_ms={}, history_ms={}",
                        accepted.unwrap_or(-1),
                        submitted.unwrap().elapsed().as_millis()
                    );
                    return Ok(());
                }
            }
            Event::Sending(SendUpdate::Accepted {
                nonce: 19001,
                peer,
                id,
                animate,
            }) => {
                if Some(peer) != saved || !animate {
                    return Err("Unexpected sending acceptance".to_owned());
                }
                ids.insert(id);
                accepted = Some(submitted.unwrap().elapsed().as_millis() as i64);
            }
            Event::Sending(SendUpdate::Mapped { nonce: 19001, id }) => {
                ids.insert(id);
            }
            Event::Sending(SendUpdate::Rejected { nonce: 19001, .. }) => {
                return Err("The backend rejected the saved test".to_owned());
            }
            Event::Qr | Event::Phone | Event::Code(_) => {
                return Err("The profile requires manual sign-in; no message sent".to_owned());
            }
            Event::Closed | Event::Error => {
                return Err("The backend stopped or reported an error".to_owned());
            }
            _ => {}
        }
    }
}

fn playback(client: &mut Backend, peer: u64, history: &str) -> Result<(), String> {
    let mut voice = None;
    let mut round = None;
    for line in history.lines().skip(1) {
        let fields = line.split('\t').collect::<Vec<_>>();
        let id = fields[0].parse::<i64>().map_err(|_| "Invalid media id")?;
        let is_voice = fields.get(5) == Some(&"1");
        if is_voice {
            voice = Some(id);
        }
        if fields.get(if is_voice { 16 } else { 12 }) == Some(&"1") {
            let index = if is_voice { 17 } else { 13 };
            if fields
                .get(index)
                .and_then(|v| v.parse::<i64>().ok())
                .is_some_and(|v| v >= 10000)
            {
                round = Some(id);
            }
        }
    }
    let voice = voice.ok_or("No voice test in Saved Messages")?;
    let round = round.ok_or("No long round-video test in Saved Messages")?;
    let mut regressions = 0;
    let mut samples = 0;
    client
        .send(&format!("play:{voice}"))
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut previous = None;
    while start.elapsed() < Duration::from_secs(3) {
        if let Ok(Event::History(data)) = client.events.recv_timeout(Duration::from_millis(8)) {
            let payload = unhex(&data).ok_or("Invalid voice state")?;
            for line in payload.lines().skip(1) {
                let f = line.split('\t').collect::<Vec<_>>();
                if f.first().and_then(|v| v.parse::<i64>().ok()) != Some(voice)
                    || f.get(5) != Some(&"1")
                {
                    continue;
                }
                if f.get(8) == Some(&"1") {
                    let progress = f
                        .get(9)
                        .and_then(|v| v.parse::<u32>().ok())
                        .ok_or("Invalid voice progress")?;
                    if previous.is_some_and(|old| progress < old) {
                        regressions += 1;
                    }
                    previous = Some(progress);
                    samples += 1;
                }
            }
        }
    }
    if samples == 0 {
        return Err("Voice did not enter playback".to_owned());
    }
    println!("Voice transport: samples={samples}, backward_steps={regressions}");
    client
        .send(&format!("round_seen:{peer}|{round}|0"))
        .map_err(|e| e.to_string())?;
    client
        .send(&format!("play:{round}"))
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut intervals = Vec::new();
    let mut last_time = None;
    let mut last_serial = 0;
    let mut stale = 0;
    let mut decoded = 0;
    while start.elapsed() < Duration::from_secs(7) {
        if let Ok(Event::RoundDecoded(frame_peer, id, serial, image)) =
            client.events.recv_timeout(Duration::from_millis(8))
        {
            if frame_peer != peer || id != round {
                continue;
            }
            let at = Instant::now();
            if serial <= last_serial {
                stale += 1;
            }
            last_serial = serial;
            if let Some(last) = last_time {
                intervals.push(at.duration_since(last).as_secs_f64() * 1000.);
            }
            last_time = Some(at);
            image.ok_or("Invalid round PNG")?;
            decoded += 1;
            client
                .send(&format!("round_seen:{peer}|{round}|{serial}"))
                .map_err(|e| e.to_string())?;
        }
    }
    if intervals.is_empty() {
        return Err("No round frames received".to_owned());
    }
    intervals.sort_by(f64::total_cmp);
    let p95 = intervals[(intervals.len() - 1) * 95 / 100];
    println!(
        "Round transport: decoded={decoded}, stale={stale}, p95_ms={p95:.1}, max_ms={:.1}",
        intervals.last().unwrap()
    );
    if regressions != 0 || stale != 0 {
        return Err("Non-monotonic media state".to_owned());
    }
    Ok(())
}

fn main() {
    let send = std::env::args().skip(1).any(|s| s == "--send-saved-test");
    let mut client = match Backend::start() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
    let media = std::env::args().skip(1).any(|s| s == "--play-saved-media");
    let result = run(&mut client, send, media);
    let directory = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let quit = Command::new(directory.join("PortalBackend.exe"))
        .arg("-quit")
        .arg("-workdir")
        .arg(directory.join("PortalGramProfile"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if quit.is_err() {
        eprintln!("Could not request backend shutdown");
    }
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
