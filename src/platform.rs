use std::ffi::c_void;

pub fn icon_png(ico: &[u8], edge: u32) -> Option<&[u8]> {
    let word = |offset| -> Option<usize> {
        Some(u16::from_le_bytes(ico.get(offset..offset + 2)?.try_into().ok()?) as usize)
    };
    let count: usize = word(4)?;
    let entry = (0..count).map(|i| 6 + i * 16).min_by_key(|offset| {
        let size = u32::from(ico[*offset]);
        (if size == 0 { 256 } else { size }).abs_diff(edge)
    })?;
    let size = u32::from_le_bytes(ico.get(entry + 8..entry + 12)?.try_into().ok()?) as usize;
    let offset = u32::from_le_bytes(ico.get(entry + 12..entry + 16)?.try_into().ok()?) as usize;
    ico.get(offset..offset + size)
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(
        callback: unsafe extern "system" fn(isize, isize) -> i32,
        parameter: isize,
    ) -> i32;
    fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
    fn GetWindow(window: isize, command: u32) -> isize;
    fn SendMessageW(window: isize, message: u32, kind: usize, value: isize) -> isize;
    fn CreateIconFromResourceEx(
        data: *mut u8,
        size: u32,
        icon: i32,
        version: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> *mut c_void;
    fn DestroyIcon(icon: *mut c_void) -> i32;
}

pub struct WindowIcons([isize; 2]);

impl WindowIcons {
    pub fn apply(ico: &[u8]) -> Option<Self> {
        let window = own_window(false);
        if window == 0 {
            return None;
        }
        let dpi = unsafe { GetDpiForWindow(window) }.max(96);
        let mut result = Self([0; 2]);
        let handles = &mut result.0;
        for (index, edge) in [16 * dpi / 96, 32 * dpi / 96].into_iter().enumerate() {
            let png = icon_png(ico, edge)?;
            handles[index] = unsafe {
                CreateIconFromResourceEx(
                    png.as_ptr().cast_mut(),
                    png.len() as u32,
                    1,
                    0x30000,
                    edge as i32,
                    edge as i32,
                    0,
                )
            } as isize;
            if handles[index] == 0 {
                return None;
            }
        }
        unsafe extern "system" fn set(window: isize, parameter: isize) -> i32 {
            let mut process = 0;
            unsafe { GetWindowThreadProcessId(window, &mut process) };
            if process == std::process::id() && unsafe { GetWindow(window, 4) } == 0 {
                let icons = unsafe { &*(parameter as *const [isize; 2]) };
                for (kind, icon) in icons.iter().enumerate() {
                    unsafe { SendMessageW(window, 0x80, kind, *icon) };
                }
            }
            1
        }
        unsafe { EnumWindows(set, (handles as *const [isize; 2]) as isize) };
        Some(result)
    }
}

impl Drop for WindowIcons {
    fn drop(&mut self) {
        for icon in self.0 {
            unsafe { DestroyIcon(icon as *mut c_void) };
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct ClientRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_size: u32,
    x_density: i32,
    y_density: i32,
    colors: u32,
    important: u32,
    table: [u32; 1],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetClientRect(window: isize, rect: *mut ClientRect) -> i32;
    fn IsWindowVisible(window: isize) -> i32;
    fn GetDpiForWindow(window: isize) -> u32;
    fn GetDC(window: isize) -> isize;
    fn ReleaseDC(window: isize, dc: isize) -> i32;
    fn PrintWindow(window: isize, dc: isize, flags: u32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn DeleteDC(dc: isize) -> i32;
    fn CreateDIBSection(
        dc: isize,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut u8,
        section: isize,
        offset: u32,
    ) -> isize;
    fn SelectObject(dc: isize, object: isize) -> isize;
    fn DeleteObject(object: isize) -> i32;
}

fn own_window(visible_only: bool) -> isize {
    struct Lookup {
        visible_only: bool,
        window: isize,
    }
    unsafe extern "system" fn find(window: isize, value: isize) -> i32 {
        let lookup = unsafe { &mut *(value as *mut Lookup) };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, &mut process) };
        if process == std::process::id()
            && unsafe { GetWindow(window, 4) } == 0
            && (!lookup.visible_only || unsafe { IsWindowVisible(window) } != 0)
        {
            let mut rect = ClientRect::default();
            if unsafe { GetClientRect(window, &mut rect) } != 0 && rect.right > 0 && rect.bottom > 0
            {
                lookup.window = window;
                return 0;
            }
        }
        1
    }
    let mut lookup = Lookup {
        visible_only,
        window: 0,
    };
    unsafe {
        EnumWindows(find, (&mut lookup as *mut Lookup) as isize);
    }
    lookup.window
}

pub fn capture_own_client() -> Option<image::RgbaImage> {
    let window = own_window(true);
    let mut rect = ClientRect::default();
    if window == 0 || unsafe { GetClientRect(window, &mut rect) } == 0 {
        return None;
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if !(1..=8192).contains(&width) || !(1..=4320).contains(&height) {
        return None;
    }
    let info = BitmapInfo {
        size: 40,
        width,
        height: -height,
        planes: 1,
        bits: 32,
        compression: 0,
        image_size: 0,
        x_density: 0,
        y_density: 0,
        colors: 0,
        important: 0,
        table: [0],
    };
    unsafe {
        let source = GetDC(window);
        let target = CreateCompatibleDC(source);
        let mut pixels = std::ptr::null_mut();
        let bitmap = CreateDIBSection(source, &info, 0, &mut pixels, 0, 0);
        let previous = if bitmap != 0 {
            SelectObject(target, bitmap)
        } else {
            0
        };
        let result = if source != 0
            && target != 0
            && bitmap != 0
            && !pixels.is_null()
            && PrintWindow(window, target, 3) != 0
        {
            let mut bytes =
                std::slice::from_raw_parts(pixels, width as usize * height as usize * 4).to_vec();
            for pixel in bytes.chunks_exact_mut(4) {
                pixel[3] = 255;
            }
            image::RgbaImage::from_raw(width as u32, height as u32, bytes)
        } else {
            None
        };
        if previous != 0 {
            SelectObject(target, previous);
        }
        if bitmap != 0 {
            DeleteObject(bitmap);
        }
        if target != 0 {
            DeleteDC(target);
        }
        if source != 0 {
            ReleaseDC(window, source);
        }
        result
    }
}
