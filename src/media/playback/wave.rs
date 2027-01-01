use std::{collections::VecDeque, ffi::c_void, time::Duration};

#[repr(C)]
struct Format {
    kind: u16,
    channels: u16,
    rate: u32,
    bytes_per_second: u32,
    block: u16,
    bits: u16,
    extra: u16,
}
#[repr(C)]
struct Header {
    data: *mut u8,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut Header,
    reserved: usize,
}
struct Buffer {
    header: Box<Header>,
    _data: Vec<u8>,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(
        handle: *mut *mut c_void,
        device: u32,
        format: *const Format,
        callback: usize,
        instance: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(handle: *mut c_void, header: *mut Header, size: u32) -> u32;
    fn waveOutUnprepareHeader(handle: *mut c_void, header: *mut Header, size: u32) -> u32;
    fn waveOutWrite(handle: *mut c_void, header: *mut Header, size: u32) -> u32;
    fn waveOutPause(handle: *mut c_void) -> u32;
    fn waveOutRestart(handle: *mut c_void) -> u32;
    fn waveOutReset(handle: *mut c_void) -> u32;
    fn waveOutClose(handle: *mut c_void) -> u32;
    fn waveOutGetPosition(handle: *mut c_void, time: *mut u32, size: u32) -> u32;
}

fn check(result: u32) -> Result<(), String> {
    if result == 0 {
        Ok(())
    } else {
        Err(format!("Audio output failed ({result})."))
    }
}

pub struct Output {
    handle: *mut c_void,
    buffers: VecDeque<Buffer>,
}
impl Output {
    pub fn new() -> Result<Self, String> {
        let format = Format {
            kind: 1,
            channels: 2,
            rate: 48000,
            bytes_per_second: 192000,
            block: 4,
            bits: 16,
            extra: 0,
        };
        let mut handle = std::ptr::null_mut();
        unsafe {
            check(waveOutOpen(&mut handle, u32::MAX, &format, 0, 0, 0))?;
        }
        let output = Self {
            handle,
            buffers: VecDeque::new(),
        };
        output.pause(true)?;
        Ok(output)
    }
    pub fn pause(&self, paused: bool) -> Result<(), String> {
        unsafe {
            check(if paused {
                waveOutPause(self.handle)
            } else {
                waveOutRestart(self.handle)
            })
        }
    }
    pub fn position(&self) -> Result<Duration, String> {
        let mut time = [2u32, 0, 0];
        unsafe {
            check(waveOutGetPosition(self.handle, time.as_mut_ptr(), 12))?;
        }
        if time[0] != 2 {
            return Err("The audio device has no sample clock.".into());
        }
        Ok(Duration::from_secs_f64(f64::from(time[1]) / 48000.))
    }
    pub fn buffered(&self) -> usize {
        self.buffers.len()
    }
    pub fn reap(&mut self) -> Result<(), String> {
        while self
            .buffers
            .front()
            .is_some_and(|buffer| unsafe { std::ptr::read_volatile(&buffer.header.flags) } & 1 != 0)
        {
            let buffer = self.buffers.front_mut().unwrap();
            unsafe {
                check(waveOutUnprepareHeader(
                    self.handle,
                    &mut *buffer.header,
                    std::mem::size_of::<Header>() as u32,
                ))?;
            }
            self.buffers.pop_front();
        }
        Ok(())
    }
    pub fn push(&mut self, mut bytes: Vec<u8>) -> Result<(), String> {
        let mut header = Box::new(Header {
            data: bytes.as_mut_ptr(),
            length: bytes.len() as u32,
            recorded: 0,
            user: 0,
            flags: 0,
            loops: 0,
            next: std::ptr::null_mut(),
            reserved: 0,
        });
        let size = std::mem::size_of::<Header>() as u32;
        unsafe {
            check(waveOutPrepareHeader(self.handle, &mut *header, size))?;
        }
        let result = unsafe { waveOutWrite(self.handle, &mut *header, size) };
        if result != 0 {
            unsafe {
                waveOutUnprepareHeader(self.handle, &mut *header, size);
            }
            return check(result);
        }
        self.buffers.push_back(Buffer {
            header,
            _data: bytes,
        });
        Ok(())
    }
    pub fn reset(&mut self) -> Result<(), String> {
        unsafe {
            check(waveOutReset(self.handle))?;
        }
        self.reap()
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.handle);
            for buffer in &mut self.buffers {
                waveOutUnprepareHeader(
                    self.handle,
                    &mut *buffer.header,
                    std::mem::size_of::<Header>() as u32,
                );
            }
            waveOutClose(self.handle);
        }
    }
}
