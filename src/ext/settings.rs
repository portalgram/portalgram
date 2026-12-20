//! Extension flags. Process-wide, read on the TDLib send path, so they are
//! atomics. Persisted as `ext.json` in the app data folder; the
//! `PORTALGRAM_GHOST=1` environment variable turns ghost mode on for a run.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static GHOST: AtomicBool = AtomicBool::new(false);
static LOADED: std::sync::Once = std::sync::Once::new();

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtSettings {
    /// Don't send read receipts, typing, online status or story views.
    #[serde(default)]
    pub ghost_mode: bool,
}

fn path() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "portalgram", crate::brand::APP_NAME)
        .map(|dirs| dirs.data_dir().join("ext.json"))
}

fn load_once() {
    LOADED.call_once(|| {
        let stored = path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<ExtSettings>(&bytes).ok())
            .unwrap_or_default();
        let env = std::env::var("PORTALGRAM_GHOST").is_ok_and(|v| v.trim() == "1");
        GHOST.store(stored.ghost_mode || env, Ordering::Relaxed);
    });
}

/// Whether ghost mode is on.
pub fn ghost_mode() -> bool {
    load_once();
    GHOST.load(Ordering::Relaxed)
}

/// Turn ghost mode on or off and store the choice.
pub fn set_ghost_mode(on: bool) {
    load_once();
    GHOST.store(on, Ordering::Relaxed);
    if let Some(p) = path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let value = ExtSettings { ghost_mode: on };
        if let Ok(text) = serde_json::to_vec_pretty(&value) {
            let _ = std::fs::write(p, text);
        }
    }
}
