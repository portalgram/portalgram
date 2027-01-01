use std::time::{Duration, Instant};

pub struct Frame {
    pub pixels: image::RgbaImage,
    pub timestamp: Duration,
    pub duration: Duration,
}

pub struct Clock {
    position: Duration,
    started: Option<Instant>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            position: Duration::ZERO,
            started: None,
        }
    }
}

impl Clock {
    pub fn position(&self) -> Duration {
        self.position
            + self
                .started
                .map(|start| start.elapsed())
                .unwrap_or_default()
    }

    pub fn play(&mut self) {
        self.started.get_or_insert_with(Instant::now);
    }

    pub fn pause(&mut self) {
        self.position = self.position();
        self.started = None;
    }

    pub fn seek(&mut self, position: Duration) {
        self.position = position;
        if self.started.is_some() {
            self.started = Some(Instant::now());
        }
    }
}

#[cfg(windows)]
pub use windows_decoder::Decoder;

#[cfg(windows)]
mod windows_decoder {
    use super::*;
    use std::{marker::PhantomData, path::Path, rc::Rc};
    use windows::{
        Win32::{
            Media::MediaFoundation::*,
            System::Com::StructuredStorage::{CreateStreamOnHGlobal, PROPVARIANT},
            System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, STREAM_SEEK_SET},
        },
        core::{GUID, PCWSTR},
    };

    struct Runtime;

    impl Runtime {
        fn new() -> windows::core::Result<Self> {
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                    CoUninitialize();
                    return Err(error);
                }
            }
            Ok(Self)
        }
    }

    impl Drop for Runtime {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }

    pub struct Decoder {
        reader: IMFSourceReader,
        width: u32,
        height: u32,
        stride: i32,
        _runtime: Runtime,
        _thread: PhantomData<Rc<()>>,
    }

    impl Decoder {
        pub fn open(path: &Path) -> Result<Self, String> {
            Self::open_inner(path)
                .map_err(|error| format!("Cannot open this video ({:?}).", error.code()))
        }

        pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
            if bytes.is_empty() || bytes.len() > crate::media::decode::MAX_BYTES {
                return Err("The cached video exceeds the supported size.".into());
            }
            Self::bytes_inner(bytes)
                .map_err(|error| format!("Cannot open the cached video ({:?}).", error.code()))
        }

        fn bytes_inner(bytes: &[u8]) -> windows::core::Result<Self> {
            let runtime = Runtime::new()?;
            unsafe {
                let stream = CreateStreamOnHGlobal(Default::default(), true)?;
                let mut written = 0;
                stream
                    .Write(
                        bytes.as_ptr().cast(),
                        bytes.len() as u32,
                        Some(&mut written),
                    )
                    .ok()?;
                if written as usize != bytes.len() {
                    return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                        0x80004005u32 as i32,
                    )));
                }
                stream.Seek(0, STREAM_SEEK_SET, None)?;
                let stream = MFCreateMFByteStreamOnStream(&stream)?;
                let mut attributes = None;
                MFCreateAttributes(&mut attributes, 2)?;
                let attributes = attributes.unwrap();
                attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                let reader = MFCreateSourceReaderFromByteStream(&stream, &attributes)?;
                Self::configure(reader, runtime)
            }
        }

        fn open_inner(path: &Path) -> windows::core::Result<Self> {
            use std::os::windows::ffi::OsStrExt;
            let runtime = Runtime::new()?;
            let path = path
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            unsafe {
                let mut attributes = None;
                MFCreateAttributes(&mut attributes, 2)?;
                let attributes = attributes.unwrap();
                attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                let reader = MFCreateSourceReaderFromURL(PCWSTR(path.as_ptr()), &attributes)?;
                Self::configure(reader, runtime)
            }
        }

        fn configure(reader: IMFSourceReader, runtime: Runtime) -> windows::core::Result<Self> {
            unsafe {
                reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
                let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
                reader.SetStreamSelection(stream, true)?;
                let output = MFCreateMediaType()?;
                output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                output.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                reader.SetCurrentMediaType(stream, None, &output)?;
                let actual = reader.GetCurrentMediaType(stream)?;
                let dimensions = actual.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let width = (dimensions >> 32) as u32;
                let height = dimensions as u32;
                if width == 0
                    || height == 0
                    || u64::from(width) * u64::from(height) > 40 * 1024 * 1024
                {
                    return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                        0x80070057u32 as i32,
                    )));
                }
                let stride = actual
                    .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                    .map(|stride| stride as i32)
                    .unwrap_or(width as i32 * 4);
                Ok(Self {
                    reader,
                    width,
                    height,
                    stride,
                    _runtime: runtime,
                    _thread: PhantomData,
                })
            }
        }

        pub fn seek(&mut self, position: Duration) -> Result<(), String> {
            let ticks = position
                .as_nanos()
                .saturating_div(100)
                .min(i64::MAX as u128) as i64;
            let variant = PROPVARIANT::from(ticks);
            unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &variant) }
                .map_err(|_| "Cannot seek in this video.".into())
        }

        pub fn next_frame(&mut self) -> Result<Option<Frame>, String> {
            unsafe {
                loop {
                    let mut sample = None;
                    let mut timestamp = 0;
                    let mut flags = 0;
                    self.reader
                        .ReadSample(
                            MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                            0,
                            None,
                            Some(&mut flags),
                            Some(&mut timestamp),
                            Some(&mut sample),
                        )
                        .map_err(|_| "Video decoding failed.")?;
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        return Ok(None);
                    }
                    if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                        return Err("The video changes format during playback.".into());
                    }
                    let Some(sample) = sample else { continue };
                    let buffer = sample
                        .ConvertToContiguousBuffer()
                        .map_err(|_| "Invalid video buffer.")?;
                    let mut pointer = std::ptr::null_mut();
                    let mut length = 0;
                    buffer
                        .Lock(&mut pointer, None, Some(&mut length))
                        .map_err(|_| "Cannot read video frame.")?;
                    let result = copy_frame(
                        pointer,
                        length as usize,
                        self.width,
                        self.height,
                        self.stride,
                    );
                    let unlocked = buffer.Unlock();
                    unlocked.map_err(|_| "Cannot release video frame.")?;
                    return result.map(|pixels| {
                        Some(Frame {
                            duration: Duration::ZERO,
                            pixels,
                            timestamp: Duration::from_nanos(
                                (timestamp.max(0) as u64).saturating_mul(100),
                            ),
                        })
                    });
                }
            }
        }
    }

    unsafe fn copy_frame(
        pointer: *const u8,
        length: usize,
        width: u32,
        height: u32,
        stride: i32,
    ) -> Result<image::RgbaImage, String> {
        let row = width as usize * 4;
        let step = stride.unsigned_abs() as usize;
        if pointer.is_null()
            || step < row
            || step
                .checked_mul(height as usize)
                .is_none_or(|required| required > length)
        {
            return Err("Invalid video frame size.".into());
        }
        let input = unsafe { std::slice::from_raw_parts(pointer, length) };
        let mut pixels = image::RgbaImage::new(width, height);
        for y in 0..height as usize {
            let source_y = if stride < 0 {
                height as usize - 1 - y
            } else {
                y
            };
            let source = &input[source_y * step..source_y * step + row];
            let target = &mut pixels.as_mut()[y * row..(y + 1) * row];
            target.copy_from_slice(source);
            for pixel in target.chunks_exact_mut(4) {
                pixel[3] = 255;
            }
        }
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_and_seek_do_not_accumulate_old_elapsed_time() {
        let mut clock = Clock::default();
        clock.seek(Duration::from_secs(3));
        clock.play();
        clock.pause();
        clock.seek(Duration::from_millis(500));
        assert_eq!(clock.position(), Duration::from_millis(500));
        clock.play();
        assert!(clock.position() >= Duration::from_millis(500));
        clock.seek(Duration::ZERO);
        assert!(clock.position() < Duration::from_secs(1));
    }
}
