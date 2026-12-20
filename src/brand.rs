//! Product name, in one place. Renaming the app means editing this file
//! (and the `[package]` metadata in `Cargo.toml`).

/// User-visible application name.
pub const APP_NAME: &str = "PortalGram";

/// Local env file with the Telegram API credentials (gitignored, never committed).
pub const LOCAL_ENV_FILE: &str = "portalgram.local.env";

/// Environment variable naming an explicit `tdjson` library path.
pub const TDJSON_PATH_ENV: &str = "PORTALGRAM_TDJSON_PATH";
