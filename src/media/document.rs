#[derive(Clone, Debug)]
pub struct Document {
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub transferred: u64,
    pub loaded: bool,
    pub loading: bool,
    pub thumbnail: bool,
    pub image: bool,
    pub status: String,
    pub caption: String,
}
