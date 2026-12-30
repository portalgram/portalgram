//! Windows tray artwork for the native session owner.
//! The caller copies the read-only slice before unloading this library.

static QUIET: &[u8] = include_bytes!("../assets/icons/pg_tray.ico");
static UNREAD: &[u8] = include_bytes!("../assets/icons/pg_tray_notify.ico");
static MAIN: &[u8] = include_bytes!("../assets/icons/iconmain.ico");

#[unsafe(no_mangle)]
pub extern "C" fn pg_icon(index: u32) -> *const u8 {
    select(index).as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_icon_size(index: u32) -> usize {
    select(index).len()
}

fn select(index: u32) -> &'static [u8] {
    match index {
        0 => QUIET,
        1 => UNREAD,
        _ => MAIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icons_are_distinct_and_multiscale() {
        assert_ne!(select(0), select(1));
        for index in 0..=2 {
            let bytes=select(index);
            assert_eq!(bytes[..6],[0,0,1,0,10,0]);
            for entry in bytes[6..166].chunks_exact(16){
                let size=u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
                let start=u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
                assert_eq!(&bytes[start..start+8],b"\x89PNG\r\n\x1a\n");
                assert!(start+size<=bytes.len());
            }
        }
    }
}
