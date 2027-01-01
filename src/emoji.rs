use gpui::{Bounds, Corners, Div, Pixels, RenderImage, Window, div, prelude::*, px};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, OnceLock, mpsc},
};

pub struct Entry {
    pub base: &'static str,
    pub postfix: bool,
    pub original: Option<u16>,
    pub variants: bool,
}
impl Entry {
    pub fn text(&self) -> String {
        if self.postfix {
            format!("{}\u{fe0f}", self.base)
        } else {
            self.base.into()
        }
    }
}
#[derive(Default)]
struct Node {
    next: BTreeMap<char, usize>,
    value: Option<u16>,
}
pub struct Catalog {
    pub entries: Vec<Entry>,
    pub sections: Vec<Vec<u16>>,
    nodes: Vec<Node>,
}
impl Catalog {
    fn new() -> Self {
        let entries = include_str!("../assets/emoji/catalog.tsv")
            .lines()
            .enumerate()
            .map(|(index, line)| {
                let f = line.split('\t').collect::<Vec<_>>();
                assert_eq!(f.len(), 5);
                assert_eq!(f[0].parse::<usize>().unwrap(), index);
                let original = f[1].parse::<u16>().unwrap();
                Entry {
                    base: f[4],
                    original: original.checked_sub(1),
                    postfix: f[2] == "1",
                    variants: f[3] == "1",
                }
            })
            .collect::<Vec<_>>();
        let sections = include_str!("../assets/emoji/sections.tsv")
            .lines()
            .map(|line| line.split(',').map(|v| v.parse().unwrap()).collect())
            .collect();
        let mut result = Self {
            entries,
            sections,
            nodes: vec![Node::default()],
        };
        for i in 0..result.entries.len() {
            let text = result.entries[i].text();
            let base = result.entries[i].base.to_owned();
            for value in [text.clone(), base, text.replace('\u{fe0f}', "")] {
                let mut node = 0;
                for ch in value.chars() {
                    node = if let Some(&next) = result.nodes[node].next.get(&ch) {
                        next
                    } else {
                        let next = result.nodes.len();
                        result.nodes.push(Node::default());
                        result.nodes[node].next.insert(ch, next);
                        next
                    };
                }
                result.nodes[node].value = Some(i as u16);
            }
        }
        result
    }
    pub fn find(&self, text: &str) -> Option<(u16, usize)> {
        let mut node = 0;
        let mut found = None;
        for (offset, ch) in text.char_indices() {
            let Some(&next) = self.nodes[node].next.get(&ch) else {
                break;
            };
            node = next;
            if let Some(id) = self.nodes[node].value {
                let length = offset + ch.len_utf8();
                if !text[length..].starts_with('\u{fe0e}') {
                    found = Some((id, length));
                }
            }
        }
        found
    }
    pub fn variants(&self, index: u16) -> Vec<u16> {
        let original = self.entries[index as usize].original.unwrap_or(index);
        std::iter::once(original)
            .chain(
                self.entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.original == Some(original))
                    .map(|(i, _)| i as u16),
            )
            .collect()
    }
}
pub fn catalog() -> &'static Catalog {
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(Catalog::new)
}
pub fn contains(text: &str) -> bool {
    text.char_indices()
        .any(|(i, _)| catalog().find(&text[i..]).is_some())
}
const SPRITES: [&[u8]; 8] = [
    include_bytes!("../assets/emoji/emoji_1.webp"),
    include_bytes!("../assets/emoji/emoji_2.webp"),
    include_bytes!("../assets/emoji/emoji_3.webp"),
    include_bytes!("../assets/emoji/emoji_4.webp"),
    include_bytes!("../assets/emoji/emoji_5.webp"),
    include_bytes!("../assets/emoji/emoji_6.webp"),
    include_bytes!("../assets/emoji/emoji_7.webp"),
    include_bytes!("../assets/emoji/emoji_8.webp"),
];
type Key = (u16, u16);
#[derive(Default)]
struct Cache {
    clock: u64,
    pixels: BTreeMap<Key, (u64, Arc<image::RgbaImage>)>,
    pending: BTreeSet<Key>,
}
struct Worker {
    cache: Arc<Mutex<Cache>>,
    sender: mpsc::SyncSender<Key>,
}
impl Worker {
    fn new() -> Self {
        let cache = Arc::new(Mutex::new(Cache::default()));
        let shared = cache.clone();
        let (sender, receiver) = mpsc::sync_channel::<Key>(256);
        std::thread::spawn(move || {
            let mut sprites = BTreeMap::<usize, (u64, image::RgbaImage)>::new();
            let mut clock = 0;
            while let Ok(key) = receiver.recv() {
                clock += 1;
                let index = key.0 as usize;
                let sprite = index / 512;
                if !sprites.contains_key(&sprite) {
                    if sprites.len() >= 2 {
                        let old = *sprites.iter().min_by_key(|(_, v)| v.0).unwrap().0;
                        sprites.remove(&old);
                    }
                    let pixels = image::load_from_memory(SPRITES[sprite])
                        .expect("Bundled Telegram emoji sprite")
                        .into_rgba8();
                    sprites.insert(sprite, (clock, pixels));
                }
                let (time, pixels) = sprites.get_mut(&sprite).unwrap();
                *time = clock;
                let x = (index % 32) * 72;
                let y = ((index / 32) % 16) * 72;
                let glyph =
                    image::imageops::crop_imm(pixels, x as u32, y as u32, 72, 72).to_image();
                let glyph = crate::ui::raster::resize(&glyph, u32::from(key.1), u32::from(key.1));
                let mut cache = shared.lock().unwrap();
                cache.clock += 1;
                let time = cache.clock;
                if cache.pixels.len() >= 512 {
                    let old = *cache.pixels.iter().min_by_key(|(_, v)| v.0).unwrap().0;
                    cache.pixels.remove(&old);
                }
                cache.pixels.insert(key, (time, Arc::new(glyph)));
                cache.pending.remove(&key);
            }
        });
        Self { cache, sender }
    }
    fn pixels(&self, key: Key) -> Option<Arc<image::RgbaImage>> {
        let mut cache = self.cache.lock().unwrap();
        cache.clock += 1;
        let clock = cache.clock;
        if let Some((time, pixels)) = cache.pixels.get_mut(&key) {
            *time = clock;
            return Some(pixels.clone());
        }
        if cache.pending.insert(key) && self.sender.try_send(key).is_err() {
            cache.pending.remove(&key);
        }
        None
    }
}
thread_local! {static IMAGES:RefCell<(u64,BTreeMap<Key,(u64,Arc<RenderImage>)>)>=RefCell::new((0,BTreeMap::new()));}
pub fn paint(id: u16, bounds: Bounds<Pixels>, window: &mut Window) {
    if usize::from(id) >= catalog().entries.len()
        || bounds.intersect(&window.content_mask().bounds).is_empty()
    {
        return;
    }
    static WORKER: OnceLock<Worker> = OnceLock::new();
    let edge = (f32::from(bounds.size.width) * f32::from(window.scale_factor()).max(2.))
        .ceil()
        .clamp(1., 72.) as u16;
    let key = (id, edge);
    let image = IMAGES.with(|images| {
        let mut images = images.borrow_mut();
        images.0 += 1;
        let clock = images.0;
        if let Some((time, image)) = images.1.get_mut(&key) {
            *time = clock;
            return Some(image.clone());
        }
        let pixels = WORKER.get_or_init(Worker::new).pixels(key)?;
        let mut pixels = (*pixels).clone();
        for p in pixels.pixels_mut() {
            p.0.swap(0, 2);
        }
        let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
        if images.1.len() >= 256 {
            let old = *images.1.iter().min_by_key(|(_, v)| v.0).unwrap().0;
            images.1.remove(&old);
        }
        images.1.insert(key, (clock, image.clone()));
        Some(image)
    });
    if let Some(image) = image {
        if window
            .paint_image(bounds, bounds, Corners::default(), image, 0, false)
            .is_err()
        {
            window.request_animation_frame();
        }
    } else {
        window.request_animation_frame();
        window.on_next_frame(|window, _| window.refresh());
    }
}
pub fn element(id: u16, edge: f32) -> Div {
    div().size(px(edge)).flex_shrink_0().child(
        gpui::canvas(
            |_, _, _| (),
            move |bounds, _, window, _| paint(id, bounds, window),
        )
        .size_full(),
    )
}
pub fn slot_fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    vec![
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-8.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-9.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-10.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-11.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-12.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-13.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-14.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-15.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-16.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-17.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-18.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-19.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-20.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-21.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-22.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-23.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-24.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-25.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-26.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-27.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-28.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-29.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-30.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-31.ttf").as_slice()),
        std::borrow::Cow::Borrowed(include_bytes!("../assets/emoji/slots-32.ttf").as_slice()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_catalog_and_sections_are_complete() {
        let c = catalog();
        assert_eq!(c.entries.len(), 3900);
        assert_eq!(
            c.sections.iter().map(Vec::len).collect::<Vec<_>>(),
            [482, 218, 130, 123, 131, 227, 562]
        );
        assert_eq!(c.entries[c.sections[0][0] as usize].text(), "😀");
        for section in &c.sections {
            assert!(section.iter().all(|i| usize::from(*i) < c.entries.len()));
        }
    }
    #[test]
    fn longest_match_keeps_zwj_flags_and_skin_tones() {
        for text in ["👩🏽‍💻", "🇷🇺", "❤️", "👍🏿", "👨‍👩‍👧‍👦", "1️⃣", "🙂‍↔️"]
        {
            let (_, length) = catalog().find(text).unwrap();
            assert_eq!(length, text.len(), "{text}");
        }
        assert!(catalog().find("abc").is_none());
        assert!(catalog().find("❤\u{fe0e}").is_none());
    }
    #[test]
    fn more_than_three_emoji_use_the_same_catalog() {
        let mut rest = "😀😃😄😁 🥹👍🏽";
        let mut count = 0;
        while !rest.is_empty() {
            if let Some((_, length)) = catalog().find(rest) {
                count += 1;
                rest = &rest[length..];
            } else {
                rest = &rest[rest.chars().next().unwrap().len_utf8()..];
            }
        }
        assert_eq!(count, 6);
    }
    #[test]
    fn sprite_dimensions_match_the_catalog() {
        for (i, bytes) in SPRITES.iter().enumerate() {
            let pixels = image::load_from_memory(bytes).unwrap();
            assert_eq!(pixels.width(), 2304);
            let rows = if i < 7 {
                16
            } else {
                (3900 - 7 * 512 + 31) / 32
            };
            assert_eq!(pixels.height(), rows * 72);
        }
    }
}
