pub mod album;
#[cfg(windows)]
pub mod codec;
pub mod decode;
pub mod document;
pub mod layout;
#[cfg(windows)]
pub mod playback;
pub mod video;
pub mod worker;

#[derive(Clone)]
pub enum Source {
    File(std::path::PathBuf),
    Bytes(std::sync::Arc<[u8]>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Photo,
    Video,
    Animation,
}

#[derive(Clone, Debug)]
pub struct Attachment {
    pub kind: Kind,
    pub width: u32,
    pub height: u32,
    pub album: u64,
    pub duration_ms: u64,
    pub caption: String,
}

pub type Key = (u64, i64);
