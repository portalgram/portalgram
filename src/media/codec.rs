use std::{
    ffi::{CStr, c_void},
    fs::File,
    io::{Cursor, Read, Seek, SeekFrom},
    marker::PhantomData,
    rc::Rc,
    sync::{Arc, OnceLock},
    time::Duration,
};

pub use super::Source;

enum Input {
    File(File),
    Bytes(Cursor<Arc<[u8]>>),
}

#[repr(C)]
#[derive(Default)]
struct NativeInfo {
    width: u32,
    height: u32,
    duration_us: i64,
    audio: u32,
    rotation: i32,
}

#[repr(C)]
struct NativeFrame {
    kind: u32,
    width: u32,
    height: u32,
    length: u32,
    timestamp_us: i64,
    duration_us: i64,
    data: *const u8,
}

type Open = unsafe extern "C" fn(
    *mut c_void,
    unsafe extern "C" fn(*mut c_void, *mut u8, i32) -> i32,
    unsafe extern "C" fn(*mut c_void, i64, i32) -> i64,
    *mut NativeInfo,
    *mut i8,
    usize,
) -> *mut c_void;
struct Api {
    _module: usize,
    open: Open,
    next: unsafe extern "C" fn(*mut c_void, *mut NativeFrame) -> i32,
    seek: unsafe extern "C" fn(*mut c_void, i64) -> i32,
    close: unsafe extern "C" fn(*mut c_void),
    error: unsafe extern "C" fn(*mut c_void, *mut i8, usize),
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

impl Api {
    fn load() -> Result<&'static Self, String> {
        static API: OnceLock<Result<Api, String>> = OnceLock::new();
        API.get_or_init(|| {
            use std::os::windows::ffi::OsStrExt;
            let path = std::env::current_exe()
                .map_err(|_| "Cannot locate the media module.")?
                .with_file_name("PortalMedia.dll");
            let path = path
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            let module = unsafe { LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), 0x1100) };
            if module.is_null() {
                return Err("PortalMedia.dll is missing or cannot be loaded.".into());
            }
            macro_rules! function {
                ($name:literal,$ty:ty) => {{
                    let pointer = unsafe { GetProcAddress(module, concat!($name, "\0").as_ptr()) };
                    if pointer.is_null() {
                        return Err("The media module has an incompatible interface.".into());
                    }
                    unsafe { std::mem::transmute::<*mut c_void, $ty>(pointer) }
                }};
            }
            let version = function!("pg_media_version", unsafe extern "C" fn() -> u32);
            if unsafe { version() } != 1 {
                return Err("The media module has an incompatible interface.".into());
            }
            Ok(Api {
                _module: module as usize,
                open: function!("pg_media_open", Open),
                next: function!(
                    "pg_media_next",
                    unsafe extern "C" fn(*mut c_void, *mut NativeFrame) -> i32
                ),
                seek: function!(
                    "pg_media_seek",
                    unsafe extern "C" fn(*mut c_void, i64) -> i32
                ),
                close: function!("pg_media_close", unsafe extern "C" fn(*mut c_void)),
                error: function!(
                    "pg_media_error",
                    unsafe extern "C" fn(*mut c_void, *mut i8, usize)
                ),
            })
        })
        .as_ref()
        .map_err(Clone::clone)
    }
}

unsafe extern "C" fn read(input: *mut c_void, output: *mut u8, capacity: i32) -> i32 {
    if input.is_null() || output.is_null() || capacity <= 0 {
        return -22;
    }
    let input = unsafe { &mut *input.cast::<Input>() };
    let output = unsafe { std::slice::from_raw_parts_mut(output, capacity as usize) };
    let result = match input {
        Input::File(file) => file.read(output),
        Input::Bytes(bytes) => bytes.read(output),
    };
    match result {
        Ok(0) => -541478725,
        Ok(count) => count as i32,
        Err(_) => -5,
    }
}

unsafe extern "C" fn seek(input: *mut c_void, offset: i64, origin: i32) -> i64 {
    if input.is_null() {
        return -22;
    }
    let input = unsafe { &mut *input.cast::<Input>() };
    if origin & 0x10000 != 0 {
        let length = match input {
            Input::File(file) => file.metadata().map(|meta| meta.len()),
            Input::Bytes(bytes) => Ok(bytes.get_ref().len() as u64),
        };
        return length
            .ok()
            .and_then(|length| i64::try_from(length).ok())
            .unwrap_or(-5);
    }
    let position = match origin & !0x20000 {
        0 if offset >= 0 => SeekFrom::Start(offset as u64),
        1 => SeekFrom::Current(offset),
        2 => SeekFrom::End(offset),
        _ => return -22,
    };
    let result = match input {
        Input::File(file) => file.seek(position),
        Input::Bytes(bytes) => bytes.seek(position),
    };
    result
        .ok()
        .and_then(|position| i64::try_from(position).ok())
        .unwrap_or(-5)
}

pub struct Info {
    pub size: (u32, u32),
    pub duration: Duration,
    pub audio: bool,
    pub rotation: u16,
}

pub enum Output {
    Video(super::video::Frame),
    Audio {
        bytes: Vec<u8>,
        timestamp: Duration,
        duration: Duration,
    },
}

pub struct Decoder {
    api: &'static Api,
    handle: *mut c_void,
    pub info: Info,
    _input: Box<Input>,
    _thread: PhantomData<Rc<()>>,
}

impl Decoder {
    pub fn open(source: Source) -> Result<Self, String> {
        let api = Api::load()?;
        let mut input = Box::new(match source {
            Source::File(path) => {
                Input::File(File::open(path).map_err(|_| "Cannot read this media file.")?)
            }
            Source::Bytes(bytes) => Input::Bytes(Cursor::new(bytes)),
        });
        let mut info = NativeInfo::default();
        let mut error = [0i8; 256];
        let handle = unsafe {
            (api.open)(
                (&mut *input as *mut Input).cast(),
                read,
                seek,
                &mut info,
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if handle.is_null() {
            return Err(format!(
                "Cannot open this media: {}",
                unsafe { CStr::from_ptr(error.as_ptr()) }.to_string_lossy()
            ));
        }
        Ok(Self {
            api,
            handle,
            info: Info {
                size: (info.width, info.height),
                duration: Duration::from_micros(info.duration_us.max(0) as u64),
                audio: info.audio != 0,
                rotation: info.rotation as u16,
            },
            _input: input,
            _thread: PhantomData,
        })
    }

    fn error(&self) -> String {
        let mut buffer = [0i8; 256];
        unsafe {
            (self.api.error)(self.handle, buffer.as_mut_ptr(), buffer.len());
        }
        format!(
            "Media decoding failed: {}",
            unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy()
        )
    }

    pub fn seek(&mut self, position: Duration) -> Result<(), String> {
        if unsafe {
            (self.api.seek)(
                self.handle,
                position.as_micros().min(i64::MAX as u128) as i64,
            )
        } < 0
        {
            Err(self.error())
        } else {
            Ok(())
        }
    }

    pub fn next(&mut self) -> Result<Option<Output>, String> {
        let mut frame = NativeFrame {
            kind: 0,
            width: 0,
            height: 0,
            length: 0,
            timestamp_us: 0,
            duration_us: 0,
            data: std::ptr::null(),
        };
        let result = unsafe { (self.api.next)(self.handle, &mut frame) };
        if result < 0 {
            return Err(self.error());
        }
        if result == 0 {
            return Ok(None);
        }
        if frame.data.is_null() || frame.length as usize > 256 * 1024 * 1024 {
            return Err("Invalid media frame.".into());
        }
        let timestamp = Duration::from_micros(frame.timestamp_us.max(0) as u64);
        let bytes = unsafe { std::slice::from_raw_parts(frame.data, frame.length as usize) };
        match frame.kind {
            1 => {
                if frame.width == 0
                    || frame.height == 0
                    || u64::from(frame.width) * u64::from(frame.height) * 4
                        != u64::from(frame.length)
                {
                    return Err("Invalid video dimensions.".into());
                }
                let pixels = image::RgbaImage::from_raw(frame.width, frame.height, bytes.to_vec())
                    .ok_or("Invalid video frame.")?;
                let pixels = match self.info.rotation {
                    90 => image::imageops::rotate90(&pixels),
                    180 => image::imageops::rotate180(&pixels),
                    270 => image::imageops::rotate270(&pixels),
                    _ => pixels,
                };
                Ok(Some(Output::Video(super::video::Frame {
                    pixels,
                    timestamp,
                    duration: Duration::from_micros(frame.duration_us.max(0) as u64),
                })))
            }
            2 if frame.length % 4 == 0 => Ok(Some(Output::Audio {
                bytes: bytes.to_vec(),
                timestamp,
                duration: Duration::from_micros(frame.duration_us.max(0) as u64),
            })),
            _ => Err("Invalid media stream.".into()),
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe {
            (self.api.close)(self.handle);
        }
    }
}
