#[cfg(windows)]
fn main() -> Result<(), String> {
    use portalgram::media::{
        Source,
        codec::{Decoder, Output},
        playback::Player,
    };
    use std::{
        collections::BTreeSet,
        hash::{Hash, Hasher},
        time::{Duration, Instant},
    };
    let path = std::env::args_os()
        .nth(1)
        .ok_or("A local test media path is required.")?;
    let looping = std::env::args().any(|arg| arg == "--loop");
    let long = std::env::args().any(|arg| arg == "--long");
    let timed_gif = std::env::args().any(|arg| arg == "--timed-gif");
    let source = if std::env::args().any(|arg| arg == "--bytes") {
        Source::Bytes(
            std::fs::read(path)
                .map_err(|_| "Cannot read the test media.")?
                .into(),
        )
    } else {
        Source::File(path.into())
    };
    let mut decoder = Decoder::open(source.clone())?;
    let mut videos = 0;
    let mut pcm = 0;
    let mut unique = BTreeSet::new();
    let mut times = Vec::new();
    let mut previous = None;
    let mut gif_time = Duration::ZERO;
    for _ in 0..300 {
        let started = Instant::now();
        let Some(frame) = decoder.next()? else { break };
        let elapsed = started.elapsed().as_secs_f64() * 1000.;
        match frame {
            Output::Video(frame) => {
                if timed_gif {
                    let delay = Duration::from_millis(if videos % 2 == 0 { 20 } else { 70 });
                    if frame.duration != delay || frame.timestamp != gif_time {
                        return Err("The GIF decoder changed the source frame delays.".into());
                    }
                    gif_time += delay;
                }
                if previous.is_some_and(|old| frame.timestamp < old) {
                    return Err("Decoder timestamps moved backwards.".into());
                }
                previous = Some(frame.timestamp);
                videos += 1;
                times.push(elapsed);
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                frame.pixels.as_raw().hash(&mut hash);
                unique.insert(hash.finish());
            }
            Output::Audio { bytes, .. } => pcm += bytes.len(),
        }
    }
    if timed_gif && (videos != 40 || gif_time != Duration::from_millis(1800)) {
        return Err("The complete timed GIF was not decoded.".into());
    }
    decoder.seek(Duration::ZERO)?;
    let first = decoder.next()?.ok_or("No sample after seek.")?;
    let first_time = match first {
        Output::Video(frame) => frame.timestamp,
        Output::Audio { timestamp, .. } => timestamp,
    };
    if first_time > Duration::from_secs(1) {
        return Err("Seek did not return to the start.".into());
    }
    drop(decoder);
    let player = Player::new(source, looping, true, true);
    let start = Instant::now();
    let mut paused = false;
    let mut paused_position = None;
    let mut paused_seek = false;
    let mut seek_position = None;
    let mut sought = false;
    let mut frames = 0;
    let mut previous = None;
    let mut cycles = 0;
    while start.elapsed()
        < Duration::from_millis(if long {
            6500
        } else if looping {
            3500
        } else {
            1500
        })
    {
        let status = player.status();
        if let Some(error) = status.error {
            player.stop();
            return Err(error);
        }
        if status.queued > 3 {
            player.stop();
            return Err("The video queue exceeded its budget.".into());
        }
        if let Some(frame) = player.take_frame() {
            if looping && previous.is_some_and(|old| frame.timestamp < old) {
                cycles += 1;
            }
            if !looping && previous.is_some_and(|old| frame.timestamp < old) {
                player.stop();
                return Err("Presented frames moved backwards.".into());
            }
            previous = Some(frame.timestamp);
            frames += 1;
        }
        let elapsed = start.elapsed().as_millis();
        if elapsed >= 300 && !paused {
            player.set_playing(false);
            paused = true;
        }
        if (400..500).contains(&elapsed) {
            if let Some(position) = paused_position {
                if status.position != position {
                    player.stop();
                    return Err("The paused clock advanced.".into());
                }
            } else {
                paused_position = Some(status.position);
            }
        }
        if elapsed >= 500 && !paused_seek {
            player.seek(Duration::from_millis(100));
            previous = None;
            paused_seek = true;
        }
        if (650..750).contains(&elapsed) {
            if status.playing {
                player.stop();
                return Err("A paused seek resumed playback.".into());
            }
            if let Some(position) = seek_position {
                if status.position != position {
                    player.stop();
                    return Err("The paused seek clock advanced.".into());
                }
            } else {
                if status.position.abs_diff(Duration::from_millis(100)) > Duration::from_millis(5) {
                    player.stop();
                    return Err("The paused seek did not reach its target.".into());
                }
                seek_position = Some(status.position);
            }
        }
        if elapsed >= 800 && !sought {
            player.set_playing(true);
            sought = true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let status = player.status();
    if long && !looping && !status.ended {
        player.stop();
        return Err("Playback did not reach the end.".into());
    }
    player.stop();
    let close = Instant::now();
    while !player.status().closed && close.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(2));
    }
    if !player.status().closed {
        return Err("The media worker did not close.".into());
    }
    if videos > 0 && frames < 2 {
        return Err("No sequence reached the presentation queue.".into());
    }
    times.sort_by(f64::total_cmp);
    let p95 = times
        .get(times.len().saturating_sub(1) * 95 / 100)
        .copied()
        .unwrap_or(0.);
    println!(
        "video_frames={videos} distinct={} pcm_bytes={pcm} decode_p95_ms={p95:.2} presented={frames} dropped={} loopbacks={cycles} closed=true",
        unique.len(),
        status.dropped
    );
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The Windows playback probe is unavailable on this platform.");
    std::process::exit(1);
}
