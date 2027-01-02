use gpui::RenderImage;
use std::{
    collections::BTreeMap,
    ffi::c_void,
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
type New = unsafe extern "C" fn(*const u8, usize, *const c_void, usize, i32) -> *mut c_void;
struct Api {
    new: New,
    drop: unsafe extern "C" fn(*mut c_void),
    info: unsafe extern "C" fn(*mut c_void, *mut usize, *mut usize, *mut f64, *mut usize) -> i32,
    render: unsafe extern "C" fn(*mut c_void, usize, *mut u32, usize, usize, usize) -> i32,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}
impl Api {
    fn load() -> Option<&'static Self> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(|| {
            use std::os::windows::ffi::OsStrExt;
            let path = std::env::current_exe()
                .ok()?
                .with_file_name("PortalLottie.dll");
            let path = path
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            let module = unsafe { LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), 0x1100) };
            if module.is_null() {
                return None;
            }
            macro_rules! function {
                ($name:literal,$ty:ty) => {{
                    let pointer = unsafe { GetProcAddress(module, concat!($name, "\0").as_ptr()) };
                    if pointer.is_null() {
                        return None;
                    }
                    unsafe { std::mem::transmute::<*mut c_void, $ty>(pointer) }
                }};
            }
            Some(Api {
                new: function!("pg_lottie_new", New),
                drop: function!("pg_lottie_drop", unsafe extern "C" fn(*mut c_void)),
                info: function!(
                    "pg_lottie_info",
                    unsafe extern "C" fn(
                        *mut c_void,
                        *mut usize,
                        *mut usize,
                        *mut f64,
                        *mut usize,
                    ) -> i32
                ),
                render: function!(
                    "pg_lottie_render",
                    unsafe extern "C" fn(*mut c_void, usize, *mut u32, usize, usize, usize) -> i32
                ),
            })
        })
        .as_ref()
    }
}
struct Renderer {
    api: &'static Api,
    handle: usize,
    rate: f64,
    frames: usize,
    pixels: Vec<u32>,
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe { (self.api.drop)(self.handle as *mut c_void) }
    }
}
fn json_content(data: &[u8]) -> Option<std::borrow::Cow<'_, [u8]>> {
    const LIMIT: usize = 5 * 1024 * 1024;
    if data.len() > LIMIT {
        return None;
    }
    if data.starts_with(&[0x1f, 0x8b]) {
        use std::io::Read;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(data)
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > LIMIT {
            return None;
        }
        return Some(std::borrow::Cow::Owned(bytes));
    }
    let data = data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(data);
    Some(std::borrow::Cow::Borrowed(data))
}
fn vector_composition(json: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(json) else {
        return false;
    };
    if !value.get("layers").is_some_and(|v| v.is_array()) {
        return false;
    }
    if let Some(assets) = value.get("assets") {
        let Some(assets) = assets.as_array() else {
            return false;
        };
        if assets.iter().any(|asset| {
            asset.get("p").is_some() || asset.get("u").is_some_and(|v| v.as_str() != Some(""))
        }) {
            return false;
        }
    }
    true
}
impl Renderer {
    fn new(json: &[u8]) -> Option<Self> {
        let json = json_content(json)?;
        if !vector_composition(&json) {
            return None;
        }
        let api = Api::load()?;
        let handle = unsafe { (api.new)(json.as_ptr(), json.len(), std::ptr::null(), 0, 0) };
        if handle.is_null() {
            return None;
        }
        let (mut width, mut height, mut rate, mut frames) = (0, 0, 0., 0);
        if unsafe { (api.info)(handle, &mut width, &mut height, &mut rate, &mut frames) } == 0
            || width == 0
            || height == 0
            || frames == 0
            || !rate.is_finite()
            || !(1. ..=240.).contains(&rate)
        {
            unsafe { (api.drop)(handle) };
            return None;
        }
        Some(Self {
            api,
            handle: handle as usize,
            rate,
            frames,
            pixels: Vec::new(),
        })
    }
    fn frame(&mut self, frame: usize, edge: u32, color: Option<u32>) -> Option<image::RgbaImage> {
        if !(1..=768).contains(&edge) {
            return None;
        }
        self.pixels.resize((edge * edge) as usize, 0);
        self.pixels.fill(0);
        if unsafe {
            (self.api.render)(
                self.handle as *mut c_void,
                frame,
                self.pixels.as_mut_ptr(),
                edge as usize,
                edge as usize,
                edge as usize * 4,
            )
        } == 0
        {
            return None;
        }
        let table = unpremultiply_table();
        let mut bytes = vec![0; (edge * edge * 4) as usize];
        for (pixel, value) in bytes.chunks_exact_mut(4).zip(&self.pixels) {
            let [b, g, r, a] = value.to_le_bytes();
            let channels = if let Some(color) = color {
                [color as u8, (color >> 8) as u8, (color >> 16) as u8, a]
            } else if a == 255 {
                [b, g, r, a]
            } else {
                let base = usize::from(a) * 256;
                [
                    table[base + usize::from(b)],
                    table[base + usize::from(g)],
                    table[base + usize::from(r)],
                    a,
                ]
            };
            pixel.copy_from_slice(&channels);
        }
        image::RgbaImage::from_raw(edge, edge, bytes)
    }
}

fn unpremultiply_table() -> &'static [u8] {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..65536)
            .map(|i| {
                let a = i / 256;
                let value = i % 256;
                if a == 0 {
                    0
                } else {
                    ((value * 255 + a / 2) / a).min(255) as u8
                }
            })
            .collect()
    })
}
pub(crate) fn frame_index(elapsed: f64, rate: f64, count: usize) -> usize {
    if count == 0 || !elapsed.is_finite() || !rate.is_finite() || elapsed < 0. || rate <= 0. {
        return 0;
    }
    ((elapsed * rate).floor() as usize) % count
}
fn latest_prepared(
    sequence: usize,
    count: usize,
    available: impl Iterator<Item = usize>,
    previous: Option<usize>,
) -> Option<(usize, usize)> {
    if count == 0 {
        return None;
    }
    let target = sequence % count;
    available
        .filter_map(|index| {
            let distance = if index <= target {
                target - index
            } else {
                count - (index - target)
            };
            let at = sequence.checked_sub(distance)?;
            previous
                .is_none_or(|previous| at > previous)
                .then_some((index, at))
        })
        .max_by_key(|(_, at)| *at)
}
struct Control {
    active_until: Instant,
    sampled: Instant,
    elapsed: f64,
    edge: u32,
    rate: f64,
    count: usize,
    prepared: BTreeMap<(usize, u32), (u64, Arc<RenderImage>)>,
    clock: u64,
    presented: Option<(usize, u32)>,
    presented_sequence: Option<usize>,
    failed: bool,
}
struct Shared {
    state: Mutex<Control>,
    wake: Condvar,
    alive: AtomicBool,
}
pub(crate) struct Player {
    shared: Arc<Shared>,
}
impl Drop for Player {
    fn drop(&mut self) {
        let _state = self.shared.state.lock().unwrap();
        self.shared.alive.store(false, Ordering::Release);
        self.shared.wake.notify_one();
    }
}
impl Player {
    pub(crate) fn new(data: Arc<[u8]>, edge: u32) -> Self {
        Self::colored(data, edge, None)
    }
    pub(crate) fn colored(data: Arc<[u8]>, edge: u32, color: Option<u32>) -> Self {
        let now = Instant::now();
        let shared = Arc::new(Shared {
            state: Mutex::new(Control {
                active_until: now,
                sampled: now,
                elapsed: 0.,
                edge,
                rate: 0.,
                count: 0,
                prepared: BTreeMap::new(),
                clock: 0,
                presented: None,
                presented_sequence: None,
                failed: false,
            }),
            wake: Condvar::new(),
            alive: AtomicBool::new(true),
        });
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("lottie-frames".into())
            .spawn(move || {
                let mut renderer = None;
                while worker.alive.load(Ordering::Acquire) {
                    let control = worker.state.lock().unwrap();
                    if !worker.alive.load(Ordering::Acquire) {
                        break;
                    }
                    if control.active_until <= Instant::now() || control.failed {
                        if control.failed
                            || Instant::now().saturating_duration_since(control.active_until)
                                >= Duration::from_secs(1)
                        {
                            let mut control = control;
                            let presented = control.presented;
                            control.prepared.retain(|key, _| Some(*key) == presented);
                            drop(worker.wake.wait(control).unwrap());
                        } else {
                            drop(
                                worker
                                    .wake
                                    .wait_timeout(control, Duration::from_secs(1))
                                    .unwrap()
                                    .0,
                            );
                        }
                        continue;
                    }

                    drop(control);
                    if renderer.is_none() {
                        renderer = Renderer::new(&data);
                    }
                    let Some(renderer) = renderer.as_mut() else {
                        worker.state.lock().unwrap().failed = true;
                        continue;
                    };
                    let (elapsed, edge) = {
                        let mut state = worker.state.lock().unwrap();
                        state.rate = renderer.rate;
                        state.count = renderer.frames;
                        (
                            state.elapsed + state.sampled.elapsed().as_secs_f64(),
                            state.edge,
                        )
                    };
                    let began = Instant::now();
                    for ahead in 0..=2 {
                        if ahead > 0 && began.elapsed().as_secs_f64() >= 1. / renderer.rate {
                            break;
                        }
                        let key = (
                            frame_index(
                                elapsed + (ahead as f64) / renderer.rate,
                                renderer.rate,
                                renderer.frames,
                            ),
                            edge,
                        );
                        let cached = {
                            let mut state = worker.state.lock().unwrap();
                            state.clock += 1;
                            let clock = state.clock;
                            if let Some((at, _)) = state.prepared.get_mut(&key) {
                                *at = clock;
                                true
                            } else {
                                false
                            }
                        };
                        if cached {
                            continue;
                        }
                        let pixels = renderer
                            .frame(key.0, edge, color)
                            .map(|pixels| Arc::new(RenderImage::new([image::Frame::new(pixels)])));
                        let mut state = worker.state.lock().unwrap();
                        if state.edge != edge {
                            continue;
                        }
                        if let Some(pixels) = pixels {
                            let capacity = (4 * 1024 * 1024
                                / (edge as usize * edge as usize * 4).max(1))
                            .clamp(3, 256);
                            if state.prepared.len() >= capacity {
                                let old =
                                    *state.prepared.iter().min_by_key(|(_, v)| v.0).unwrap().0;
                                state.prepared.remove(&old);
                            }
                            state.clock += 1;
                            let clock = state.clock;
                            state.prepared.insert(key, (clock, pixels));
                        } else {
                            state.failed = true;
                            break;
                        }
                    }
                    let control = worker.state.lock().unwrap();
                    if !worker.alive.load(Ordering::Acquire) {
                        break;
                    }
                    let current = control.elapsed + control.sampled.elapsed().as_secs_f64();
                    let next = ((current * renderer.rate).floor() + 1.) / renderer.rate;
                    drop(
                        worker
                            .wake
                            .wait_timeout(
                                control,
                                Duration::from_secs_f64((next - current).clamp(0.001, 0.1)),
                            )
                            .unwrap()
                            .0,
                    );
                }
            })
            .expect("Lottie frame worker");
        Self { shared }
    }
    pub(crate) fn tick(&self, elapsed: f64, edge: u32) {
        let mut state = self.shared.state.lock().unwrap();
        let now = Instant::now();
        let wake = state.active_until <= now || state.edge != edge;
        if state.edge != edge {
            state.prepared.clear();
            state.presented = None;
            state.presented_sequence = None;
        }
        state.sampled = now;
        state.elapsed = elapsed;
        state.edge = edge;
        state.active_until = now + Duration::from_millis(150);
        if wake {
            self.shared.wake.notify_one();
        }
    }
    pub(crate) fn take(&self) -> Option<Arc<RenderImage>> {
        let mut state = self.shared.state.lock().unwrap();
        let elapsed = state.elapsed + state.sampled.elapsed().as_secs_f64();
        let sequence = (elapsed * state.rate).max(0.).floor() as usize;
        if state.count == 0
            || state
                .presented_sequence
                .is_some_and(|last| last >= sequence)
        {
            return None;
        }
        let target = sequence % state.count;
        let (index, sequence) = if state.prepared.contains_key(&(target, state.edge)) {
            (target, sequence)
        } else {
            latest_prepared(
                sequence,
                state.count,
                state
                    .prepared
                    .keys()
                    .filter(|(_, edge)| *edge == state.edge)
                    .map(|(index, _)| *index),
                state.presented_sequence,
            )?
        };
        let key = (index, state.edge);
        state.presented_sequence = Some(sequence);
        if state.presented == Some(key) {
            return None;
        }
        let pixels = state.prepared.get(&key)?.1.clone();
        state.presented = Some(key);
        Some(pixels)
    }
    pub(crate) fn failed(&self) -> bool {
        self.shared.state.lock().unwrap().failed
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn accepts_real_gzip_tgs_and_rejects_bad_crc_and_oversized_content() {
        use std::io::Write;
        let json = br#"{"fr":60,"ip":0,"op":180,"w":512,"h":512,"layers":[]}"#;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(json).unwrap();
        let mut data = encoder.finish().unwrap();
        assert_eq!(&*super::json_content(&data).unwrap(), json);
        let crc = data.len() - 8;
        data[crc] ^= 1;
        assert!(super::json_content(&data).is_none());
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(&vec![0; 5 * 1024 * 1024 + 1]).unwrap();
        assert!(super::json_content(&encoder.finish().unwrap()).is_none());
    }

    #[test]
    fn rejects_external_and_embedded_raster_assets_before_native_loading() {
        assert!(super::vector_composition(
            br#"{"layers":[],"assets":[{"id":"shape","layers":[]}]}"#
        ));
        assert!(!super::vector_composition(
            br#"{"layers":[],"assets":[{"p":"private.png","u":"../"}]}"#
        ));
        assert!(!super::vector_composition(
            br#"{"layers":[],"assets":[{"p":"data:image/png;base64,AA","e":1}]}"#
        ));
        assert!(!super::vector_composition(b"not json"));
        assert!(!super::vector_composition(br#"{"layers":{}}"#));
    }

    #[test]
    fn dropping_an_idle_player_releases_its_worker() {
        let player = super::Player::new(std::sync::Arc::from(&b"invalid"[..]), 32);
        let shared = std::sync::Arc::downgrade(&player.shared);
        drop(player);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while shared.upgrade().is_some() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(shared.upgrade().is_none());
    }

    #[test]
    fn late_frames_never_rewind_or_show_prefetched_frames_early() {
        assert_eq!(
            super::latest_prepared(10, 120, [7, 9, 11].into_iter(), Some(8)),
            Some((9, 9))
        );
        assert_eq!(
            super::latest_prepared(10, 120, [7, 9, 11].into_iter(), Some(9)),
            None
        );
        assert_eq!(
            super::latest_prepared(121, 120, [119, 0, 2].into_iter(), Some(118)),
            Some((0, 120))
        );
        assert_eq!(
            super::latest_prepared(0, 120, [1, 2].into_iter(), None),
            None
        );
        assert_eq!(super::latest_prepared(10, 0, [0].into_iter(), None), None);
    }

    #[test]
    fn frames_follow_source_time_and_skip_late_work() {
        assert_eq!(super::frame_index(0.5, 60., 120), 30);
        assert_eq!(super::frame_index(0.5, 30., 120), 15);
        assert_eq!(super::frame_index(2.1, 60., 120), 6);
        assert_eq!(super::frame_index(f64::NAN, 60., 120), 0);
    }
    #[test]
    fn alpha_conversion_keeps_opaque_and_transparent_pixels() {
        let table = super::unpremultiply_table();
        assert_eq!(table[128 * 256 + 64], 128);
        assert_eq!(table[255 * 256 + 123], 123);
        assert_eq!(table[200], 0);
    }
}
