#[cfg(target_os = "windows")]
mod windows {
    use std::{
        collections::BTreeMap,
        ffi::c_void,
        sync::atomic::{AtomicU32, Ordering, fence},
    };
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
        fn MapViewOfFile(
            handle: *mut c_void,
            access: u32,
            high: u32,
            low: u32,
            length: usize,
        ) -> *mut c_void;
        fn UnmapViewOfFile(view: *const c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    struct Mapping {
        handle: *mut c_void,
        view: *mut c_void,
        length: usize,
    }
    impl Drop for Mapping {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(self.view);
                CloseHandle(self.handle);
            }
        }
    }
    fn straighten_alpha(pixels: &mut [u8]) {
        for pixel in pixels.chunks_exact_mut(4) {
            let alpha = u16::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn converts_shared_premultiplied_edges_to_straight_alpha_for_gpui() {
            let mut pixels = [64, 32, 16, 128, 255, 255, 255, 255, 0, 0, 0, 0];
            super::straighten_alpha(&mut pixels);
            assert_eq!(pixels, [128, 64, 32, 128, 255, 255, 255, 255, 0, 0, 0, 0]);
        }
    }

    #[derive(Default)]
    pub struct Reader {
        mappings: BTreeMap<String, Mapping>,
    }
    impl Reader {
        pub fn read(&mut self, name: &str, sequence: u32, length: usize) -> Option<Vec<u8>> {
            if !name.starts_with("Local\\PortalGramArt-")
                || name.len() > 128
                || name.contains('\0')
                || length > 4_194_304
                || sequence % 2 != 0
            {
                return None;
            }
            if !self.mappings.contains_key(name) {
                let encoded = name.encode_utf16().chain([0]).collect::<Vec<_>>();
                let handle = unsafe { OpenFileMappingW(4, 0, encoded.as_ptr()) };
                if handle.is_null() {
                    return None;
                }
                let view = unsafe { MapViewOfFile(handle, 4, 0, 0, length + 64) };
                if view.is_null() {
                    unsafe {
                        CloseHandle(handle);
                    }
                    return None;
                }
                while self.mappings.len() >= 16 {
                    self.mappings.pop_first();
                }
                self.mappings.insert(
                    name.to_owned(),
                    Mapping {
                        handle,
                        view,
                        length,
                    },
                );
            }
            let mapping = self.mappings.get(name)?;
            if mapping.length != length {
                return None;
            }
            let stamp = unsafe { &*mapping.view.cast::<AtomicU32>() };
            let before = stamp.load(Ordering::Acquire);
            if before != sequence || before % 2 != 0 {
                return None;
            }
            let mut pixels = vec![0; length];
            unsafe {
                std::ptr::copy_nonoverlapping(
                    mapping.view.cast::<u8>().add(64),
                    pixels.as_mut_ptr(),
                    length,
                );
            }
            fence(Ordering::Acquire);
            if stamp.load(Ordering::Acquire) != before {
                return None;
            }
            straighten_alpha(&mut pixels);
            Some(pixels)
        }
    }
}
#[cfg(target_os = "windows")]
pub use windows::Reader;
