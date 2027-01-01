use super::{Key, decode};
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};

pub struct Decoded {
    pub source: Option<super::Source>,
    pub key: Key,
    pub full: bool,
    pub image: Result<image::RgbaImage, String>,
    pub rotation: Option<u8>,
}

enum Request {
    Source(String),
    Rotate(Key, u8),
}

pub struct Worker {
    requests: SyncSender<Request>,
    pub results: Receiver<Decoded>,
}

fn unhex(data: &str, limit: usize) -> Option<Vec<u8>> {
    if data.len() > limit * 2 || data.len() % 2 != 0 {
        return None;
    }
    data.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            Some((char::from(pair[0]).to_digit(16)? * 16 + char::from(pair[1]).to_digit(16)?) as u8)
        })
        .collect()
}

impl Default for Worker {
    fn default() -> Self {
        let (requests, jobs) = mpsc::sync_channel::<Request>(8);
        let (output, results) = mpsc::sync_channel(4);
        thread::spawn(move || {
            let mut sources = std::collections::BTreeMap::<Key, (bool, Vec<u8>)>::new();
            while let Ok(job) = jobs.recv() {
                let job = match job {
                    Request::Source(job) => job,
                    Request::Rotate(key, rotation) => {
                        let image = sources
                            .get(&key)
                            .ok_or_else(|| {
                                "Please reopen this photo before rotating it.".to_owned()
                            })
                            .and_then(|(_, bytes)| decode::photo(bytes))
                            .map(|image| match rotation % 4 {
                                1 => image::imageops::rotate90(&image),
                                2 => image::imageops::rotate180(&image),
                                3 => image::imageops::rotate270(&image),
                                _ => image,
                            });
                        if output
                            .send(Decoded {
                                source: None,
                                key,
                                full: true,
                                image,
                                rotation: Some(rotation),
                            })
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                };
                let mut fields = job.splitn(5, '|');
                let Some(key) = fields
                    .next()
                    .and_then(|peer| peer.parse().ok())
                    .zip(fields.next().and_then(|id| id.parse().ok()))
                else {
                    continue;
                };
                let full = fields.next() == Some("1");
                let kind = fields.next().unwrap_or_default();
                let value = fields.next().unwrap_or_default();
                let mut source = None;
                let image = match kind {
                    "p" | "i" | "j" => (if kind == "j" {
                        unhex(value, 32768)
                            .and_then(|bytes| String::from_utf8(bytes).ok())
                            .ok_or_else(|| "Invalid image location.".to_owned())
                            .and_then(|path| {
                                let file = std::fs::File::open(path)
                                    .map_err(|_| "Cannot read this image file.".to_owned())?;
                                if file
                                    .metadata()
                                    .map_err(|_| "Cannot read image metadata.")?
                                    .len()
                                    > decode::MAX_BYTES as u64
                                {
                                    return Err("The image exceeds the supported size.".into());
                                }
                                use std::io::Read;
                                let mut bytes = Vec::new();
                                file.take(decode::MAX_BYTES as u64 + 1)
                                    .read_to_end(&mut bytes)
                                    .map_err(|_| "Cannot read this image file.")?;
                                Ok(bytes)
                            })
                    } else {
                        unhex(value, decode::MAX_BYTES)
                            .ok_or_else(|| "Invalid image data.".to_owned())
                    })
                    .and_then(|bytes| {
                        let image = decode::photo(&bytes)?;
                        if sources
                            .get(&key)
                            .is_none_or(|(old_full, _)| full || !old_full)
                        {
                            sources.insert(key, (full, bytes));
                        }
                        while sources.len() > 16
                            || sources
                                .values()
                                .map(|(_, bytes)| bytes.len())
                                .sum::<usize>()
                                > 64 * 1024 * 1024
                        {
                            let victim = sources.keys().find(|old| **old != key).copied();
                            let Some(victim) = victim else { break };
                            sources.remove(&victim);
                        }
                        Ok(image)
                    }),
                    "e" => Err(unhex(value, 2048)
                        .and_then(|bytes| String::from_utf8(bytes).ok())
                        .unwrap_or_else(|| "Media is unavailable.".into())),
                    #[cfg(windows)]
                    "v" => unhex(value, decode::MAX_BYTES)
                        .ok_or_else(|| "Invalid video data.".to_owned())
                        .and_then(|bytes| {
                            let input = super::Source::Bytes(bytes.into());
                            let image = poster(input.clone())?;
                            source = Some(input);
                            Ok(image)
                        }),
                    #[cfg(windows)]
                    "f" => unhex(value, 32768)
                        .and_then(|bytes| String::from_utf8(bytes).ok())
                        .ok_or_else(|| "Invalid media location.".to_owned())
                        .and_then(|path| {
                            let input = super::Source::File(path.into());
                            let image = poster(input.clone())?;
                            source = Some(input);
                            Ok(image)
                        }),
                    _ => Err("This media format is not supported yet.".into()),
                };
                if output
                    .send(Decoded {
                        source,
                        key,
                        full,
                        image,
                        rotation: None,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self { requests, results }
    }
}

#[cfg(windows)]
fn poster(source: super::Source) -> Result<image::RgbaImage, String> {
    let mut decoder = super::codec::Decoder::open(source)?;
    while let Some(frame) = decoder.next()? {
        if let super::codec::Output::Video(frame) = frame {
            return Ok(frame.pixels);
        }
    }
    Err("This media has no video frames.".into())
}

impl Worker {
    pub fn submit(&self, data: String) -> bool {
        self.requests.try_send(Request::Source(data)).is_ok()
    }

    pub fn rotate(&self, key: Key, rotation: u8) -> bool {
        self.requests
            .try_send(Request::Rotate(key, rotation))
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_from_original_bytes_without_changing_the_chat_image() {
        let worker = Worker::default();
        let image = image::RgbImage::from_pixel(17, 29, image::Rgb([220, 40, 10]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let encoded = bytes
            .get_ref()
            .iter()
            .map(|value| format!("{value:02x}"))
            .collect::<String>();
        assert!(worker.submit(format!("7|9|1|p|{encoded}")));
        let original = worker
            .results
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        assert!(original.rotation.is_none());
        assert_eq!(original.image.unwrap().dimensions(), (17, 29));
        assert!(worker.rotate((7, 9), 1));
        let rotated = worker
            .results
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        assert_eq!(rotated.rotation, Some(1));
        assert_eq!(rotated.image.unwrap().dimensions(), (29, 17));
        assert!(worker.rotate((7, 9), 0));
        let restored = worker
            .results
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        assert_eq!(restored.image.unwrap().dimensions(), (17, 29));
    }
}
