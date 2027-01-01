#[cfg(windows)]
use portalgram::media::video::Decoder;
#[cfg(windows)]
use std::{
    collections::BTreeSet,
    hash::{Hash, Hasher},
    time::{Duration, Instant},
};

#[cfg(windows)]
fn main() -> Result<(), String> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("A local video path is required.")?;
    let started = Instant::now();
    let mut decoder = Decoder::open(std::path::Path::new(&path))?;
    let mut previous = None;
    let mut unique = BTreeSet::new();
    let mut count = 0;
    let mut dimensions = (0, 0);
    for _ in 0..90 {
        let Some(frame) = decoder.next_frame()? else {
            break;
        };
        if previous.is_some_and(|timestamp| timestamp > frame.timestamp) {
            return Err("Video timestamps moved backwards.".into());
        }
        previous = Some(frame.timestamp);
        dimensions = frame.pixels.dimensions();
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        frame.pixels.as_raw().hash(&mut hash);
        unique.insert(hash.finish());
        count += 1;
    }
    if count < 2 {
        return Err("No sequence of frames was decoded.".into());
    }
    decoder.seek(Duration::ZERO)?;
    let first = decoder.next_frame()?.ok_or("No frame after rewind.")?;
    if first.timestamp > Duration::from_secs(1) {
        return Err("Rewind did not reach the start.".into());
    }
    let bytes = std::fs::read(path).map_err(|_| "Cannot read the local test video.")?;
    if bytes.len() <= portalgram::media::decode::MAX_BYTES {
        let mut memory = Decoder::from_bytes(&bytes)?;
        let memory = memory.next_frame()?.ok_or("No frame from memory.")?;
        if memory.pixels != first.pixels {
            return Err("File and memory decoding differ.".into());
        }
    }
    println!(
        "frames={count} distinct={} dimensions={}x{} rewind_ms={} decode_ms={:.1}",
        unique.len(),
        dimensions.0,
        dimensions.1,
        first.timestamp.as_millis(),
        started.elapsed().as_secs_f64() * 1000.
    );
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The Windows decoder probe is unavailable on this platform.");
    std::process::exit(1);
}
