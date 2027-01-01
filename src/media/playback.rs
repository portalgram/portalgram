use super::{
    Source,
    codec::{Decoder, Output},
    video::{Clock, Frame},
};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};
mod wave;

#[derive(Clone, Default)]
pub struct Status {
    pub closed: bool,
    pub position: Duration,
    pub duration: Duration,
    pub playing: bool,
    pub ended: bool,
    pub error: Option<String>,
    pub decoded: u64,
    pub presented: u64,
    pub dropped: u64,
    pub queued: usize,
}

struct Control {
    generation: u64,
    playing: bool,
    seek: Option<Duration>,
    closed: bool,
    muted: bool,
}

pub struct Player {
    control: Arc<(Mutex<Control>, Condvar)>,
    status: Arc<Mutex<Status>>,
    frame: Arc<Mutex<Option<(u64, Frame)>>>,
}

impl Player {
    pub fn new(source: Source, looping: bool, autoplay: bool, muted: bool) -> Self {
        let control = Arc::new((
            Mutex::new(Control {
                generation: 0,
                playing: autoplay,
                seek: None,
                closed: false,
                muted,
            }),
            Condvar::new(),
        ));
        let status = Arc::new(Mutex::new(Status::default()));
        let frame = Arc::new(Mutex::new(None));
        let player = Self {
            control: control.clone(),
            status: status.clone(),
            frame: frame.clone(),
        };
        std::thread::spawn(move || {
            if let Err(error) = run(source, looping, &control, &status, &frame) {
                let mut status = status.lock().unwrap();
                status.error = Some(error);
                status.playing = false;
            }
            status.lock().unwrap().closed = true;
        });
        player
    }

    pub fn take_frame(&self) -> Option<Frame> {
        let generation = self.control.0.lock().unwrap().generation;
        self.frame
            .lock()
            .unwrap()
            .take()
            .filter(|(serial, _)| *serial == generation)
            .map(|(_, frame)| frame)
    }
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
    pub fn toggle(&self) {
        let (mut control, ready) = (self.control.0.lock().unwrap(), &self.control.1);
        control.playing = !control.playing;
        if self.status().ended {
            control.generation = control.generation.wrapping_add(1);
            control.seek = Some(Duration::ZERO);
            control.playing = true;
        }
        ready.notify_one();
    }
    pub fn set_playing(&self, playing: bool) {
        self.control.0.lock().unwrap().playing = playing;
        self.control.1.notify_one();
    }
    pub fn seek(&self, position: Duration) {
        let mut state = self.control.0.lock().unwrap();
        state.generation = state.generation.wrapping_add(1);
        state.seek = Some(position);
        drop(state);
        self.control.1.notify_one();
    }
    pub fn stop(&self) {
        self.control.0.lock().unwrap().closed = true;
        self.control.1.notify_one();
    }
    pub fn mute(&self, muted: bool) {
        self.control.0.lock().unwrap().muted = muted;
        self.control.1.notify_one();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.control.0.lock().unwrap().closed = true;
        self.control.1.notify_one();
    }
}

fn run(
    source: Source,
    looping: bool,
    control: &(Mutex<Control>, Condvar),
    status: &Mutex<Status>,
    shown: &Mutex<Option<(u64, Frame)>>,
) -> Result<(), String> {
    let mut decoder = Decoder::open(source.clone())?;
    let mut audio = if decoder.info.audio {
        Some(wave::Output::new()?)
    } else {
        None
    };
    status.lock().unwrap().duration = decoder.info.duration;
    let mut clock = Clock::default();
    let mut frames = VecDeque::<Frame>::new();
    let mut target = Duration::ZERO;
    let mut last_end = Duration::ZERO;
    let mut eof = false;
    let mut playing = false;
    let mut preview = true;
    let mut origin = None;
    let mut synced = None;
    loop {
        let (requested, seek, closed, muted, generation) = {
            let mut state = control.0.lock().unwrap();
            (
                state.playing,
                state.seek.take(),
                state.closed,
                state.muted,
                state.generation,
            )
        };
        if closed {
            return Ok(());
        }
        if let Some(position) = seek {
            target = position.min(if decoder.info.duration.is_zero() {
                position
            } else {
                decoder
                    .info
                    .duration
                    .saturating_sub(Duration::from_micros(1))
            });
            decoder.seek(target)?;
            frames.clear();
            shown.lock().unwrap().take();
            if let Some(audio) = &mut audio {
                audio.reset()?;
                audio.pause(!playing)?;
            }
            origin = None;
            synced = None;
            clock.seek(target);
            eof = false;
            preview = true;
            last_end = target;
            let mut state = status.lock().unwrap();
            state.position = target;
            state.ended = false;
        }
        if requested != playing {
            playing = requested;
            if playing {
                clock.play();
            } else {
                clock.pause();
            }
            if let Some(audio) = &mut audio {
                audio.pause(!playing)?;
            }
            status.lock().unwrap().playing = playing;
        }
        if let Some(audio) = &mut audio {
            audio.reap()?;
        }
        let position = match (&audio, origin) {
            (Some(audio), Some(origin)) => {
                let position = origin + audio.position()?;
                if synced.is_none_or(|old| position > old) {
                    clock.seek(position);
                    synced = Some(position);
                }
                if audio.buffered() > 0 {
                    position
                } else {
                    clock.position().max(position)
                }
            }
            _ => clock.position(),
        };
        let mut selected = None;
        while frames
            .front()
            .is_some_and(|frame| preview || playing && frame.timestamp <= position)
        {
            let frame = frames.pop_front().unwrap();
            if selected.replace(frame).is_some() {
                status.lock().unwrap().dropped += 1;
            }
            if preview {
                preview = false;
                break;
            }
        }
        if let Some(frame) = selected {
            last_end = last_end.max(frame.timestamp + frame.duration.max(Duration::from_millis(1)));
            *shown.lock().unwrap() = Some((generation, frame));
            status.lock().unwrap().presented += 1;
        }
        {
            let mut state = status.lock().unwrap();
            if playing {
                state.position = state
                    .position
                    .max(position)
                    .min(if state.duration.is_zero() {
                        position
                    } else {
                        state.duration
                    });
            }
            state.queued = frames.len();
        }
        let drained = audio.as_ref().is_none_or(|audio| audio.buffered() == 0);
        if eof && frames.is_empty() && drained && playing && position >= last_end {
            if looping {
                if decoder.seek(Duration::ZERO).is_err() {
                    decoder = Decoder::open(source.clone())?;
                }
                if let Some(audio) = &mut audio {
                    audio.reset()?;
                    audio.pause(false)?;
                }
                clock.seek(Duration::ZERO);
                target = Duration::ZERO;
                last_end = Duration::ZERO;
                eof = false;
                preview = true;
                origin = None;
                synced = None;
                status.lock().unwrap().position = Duration::ZERO;
                continue;
            }
            control.0.lock().unwrap().playing = false;
            let mut state = status.lock().unwrap();
            state.ended = true;
            state.playing = false;
        }
        let can_decode = !eof
            && (playing || preview)
            && frames.len() < 3
            && audio.as_ref().is_none_or(|audio| audio.buffered() < 8);
        if can_decode {
            match decoder.next()? {
                Some(Output::Video(frame)) => {
                    status.lock().unwrap().decoded += 1;
                    if frame.timestamp + frame.duration < target {
                        continue;
                    }
                    last_end = last_end.max(frame.timestamp + frame.duration);
                    frames.push_back(frame);
                }
                Some(Output::Audio {
                    mut bytes,
                    timestamp,
                    duration,
                }) => {
                    if timestamp + duration <= target {
                        continue;
                    }
                    let mut timestamp = timestamp;
                    if timestamp < target {
                        let skip =
                            ((target - timestamp).as_micros() * 48000 / 1000000) as usize * 4;
                        let skip = skip.min(bytes.len());
                        bytes.drain(..skip);
                        timestamp += Duration::from_secs_f64(skip as f64 / 4. / 48000.);
                    }
                    if let Some(audio) = &mut audio {
                        if audio.buffered() == 0
                            && timestamp > clock.position() + Duration::from_millis(40)
                        {
                            let position = clock.position();
                            audio.reset()?;
                            audio.pause(!playing)?;
                            origin = Some(position);
                            synced = None;
                            let gap = (timestamp - position).as_micros() * 48000 / 1000000;
                            if gap > 48000 * 10 {
                                return Err(
                                    "The audio gap exceeds the supported buffer size.".into()
                                );
                            }
                            audio.push(vec![0; gap as usize * 4])?;
                        }
                        if origin.is_none() {
                            origin = Some(timestamp);
                        }
                        if muted {
                            bytes.fill(0);
                        }
                        if !bytes.is_empty() {
                            audio.push(bytes)?;
                        }
                    }
                }
                None => {
                    eof = true;
                }
            }
            continue;
        }
        let state = control.0.lock().unwrap();
        if state.closed {
            return Ok(());
        }
        let result = control
            .1
            .wait_timeout(
                state,
                if playing {
                    Duration::from_millis(3)
                } else {
                    Duration::from_millis(100)
                },
            )
            .unwrap();
        drop(result);
    }
}
