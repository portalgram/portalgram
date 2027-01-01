use gpui::{RenderImage, div, img, prelude::*, px};
use std::{
    cell::Cell,
    ffi::c_void,
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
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
impl Renderer {
    fn new(json: &[u8]) -> Option<Self> {
        if json.len() > 5 * 1024 * 1024 {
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
    fn frame(&mut self, elapsed: f64, edge: u32) -> Option<image::RgbaImage> {
        if !(1..=768).contains(&edge) {
            return None;
        }
        let frame = ((elapsed * self.rate).floor() as usize) % self.frames;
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
        let mut bytes = Vec::with_capacity((edge * edge * 4) as usize);
        for value in &self.pixels {
            let [b, g, r, a] = value.to_le_bytes();
            let unpremultiply = |v: u8| {
                if a == 0 {
                    0
                } else {
                    ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
                }
            };
            bytes.extend_from_slice(&[unpremultiply(b), unpremultiply(g), unpremultiply(r), a]);
        }
        image::RgbaImage::from_raw(edge, edge, bytes)
    }
}
pub(crate) struct Animation {
    data: Arc<[u8]>,
    kind: char,
    renderer: Arc<Mutex<Option<Renderer>>>,
    frame: Option<Arc<RenderImage>>,
    started: Instant,
    pending: bool,
    failed: bool,
    visible: Rc<Cell<bool>>,
    scheduled: Rc<Cell<bool>>,
    edge: f32,
    paused: Option<Instant>,
    error: String,
}
impl Animation {
    pub fn new(
        kind: char,
        data: Arc<[u8]>,
        edge: f32,
        error: String,
        cx: &mut gpui::Context<Self>,
    ) -> Self {
        cx.on_release(|view: &mut Self, cx| {
            if let Some(frame) = view.frame.take() {
                cx.drop_image(frame, None);
            }
        })
        .detach();
        Self {
            data,
            kind,
            renderer: Arc::new(Mutex::new(None)),
            frame: None,
            started: Instant::now(),
            pending: false,
            failed: false,
            visible: Rc::new(Cell::new(false)),
            scheduled: Rc::new(Cell::new(false)),
            edge,
            paused: None,
            error,
        }
    }
    pub fn set_active(&mut self, active: bool, cx: &mut gpui::Context<Self>) {
        if active {
            if let Some(paused) = self.paused.take() {
                self.started += paused.elapsed();
                cx.notify();
            }
        } else if self.paused.is_none() {
            self.paused = Some(Instant::now());
            cx.notify();
        }
    }
}
impl gpui::Render for Animation {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        if self.visible.get()
            && self.paused.is_none()
            && !self.pending
            && !self.failed
            && (self.kind == 'j' || self.frame.is_none())
        {
            self.pending = true;
            let (renderer, data, kind, started, edge) = (
                self.renderer.clone(),
                self.data.clone(),
                self.kind,
                self.started,
                (self.edge * window.scale_factor()).round().clamp(1., 768.) as u32,
            );
            cx.spawn(async move |entity, cx| {
                let pixels = cx
                    .background_executor()
                    .spawn(async move {
                        if kind == 'j' {
                            let mut renderer = renderer.lock().ok()?;
                            if renderer.is_none() {
                                *renderer = Renderer::new(&data);
                            }
                            renderer
                                .as_mut()?
                                .frame(started.elapsed().as_secs_f64(), edge)
                        } else {
                            let mut reader = image::ImageReader::new(std::io::Cursor::new(&*data))
                                .with_guessed_format()
                                .ok()?;
                            let mut limits = image::Limits::default();
                            limits.max_image_width = Some(1024);
                            limits.max_image_height = Some(1024);
                            limits.max_alloc = Some(16 * 1024 * 1024);
                            reader.limits(limits);
                            let mut pixels = reader.decode().ok()?.into_rgba8();
                            for pixel in pixels.pixels_mut() {
                                pixel.0.swap(0, 2);
                            }
                            Some(pixels)
                        }
                    })
                    .await;
                let _ = entity.update(cx, |view, cx| {
                    view.pending = false;
                    if let Some(pixels) = pixels {
                        if let Some(old) = view
                            .frame
                            .replace(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
                        {
                            cx.drop_image(old, None);
                        }
                    } else {
                        view.failed = true;
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let mut body = div().relative().size(px(self.edge)).flex_shrink_0();
        if let Some(frame) = &self.frame {
            body = body.child(img(frame.clone()).size_full());
        }
        if self.failed {
            body = body.child(div().text_size(px(11.)).child(self.error.clone()));
        }
        let visible = self.visible.clone();
        let measured = self.visible.clone();
        let scheduled = self.scheduled.clone();
        let entity = cx.entity().downgrade();
        let moving = self.kind == 'j' && self.paused.is_none();
        body.child(
            gpui::canvas(
                move |bounds, window, _| {
                    let intersection = bounds.intersect(&window.content_mask().bounds);
                    measured
                        .set(intersection.size.width > px(0.) && intersection.size.height > px(0.));
                },
                move |_, _, window, _| {
                    if visible.get() && !scheduled.replace(true) {
                        let scheduled = scheduled.clone();
                        window.on_next_frame(move |_, cx| {
                            scheduled.set(false);
                            let _ = entity.update(cx, |view, cx| {
                                if view.visible.get()
                                    && (moving || view.frame.is_none())
                                    && !view.failed
                                {
                                    cx.notify();
                                }
                            });
                        });
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}
