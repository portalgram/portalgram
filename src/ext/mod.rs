//! Client-side extensions (PortalGram): the hooks AyuGram/ExteraGram-style
//! features hang on.
//!
//! * [`intercept_request`]: every request to TDLib passes through it, in
//!   `TdJson::send` (`telegram/ffi.rs`), the one place Quill calls
//!   `td_send`.
//! * [`observe_update`]: every JSON object TDLib returns passes through it,
//!   in `TdJson::receive`, before Quill parses it.
//!
//! Features are flags in [`settings`], off by default.
#![deny(clippy::indexing_slicing)]

pub mod ghost;
pub mod settings;

use std::borrow::Cow;

/// A request on its way to TDLib, as JSON text. Returns the request to send:
/// the same text, or a replacement that keeps the request's `@extra` so the
/// caller still gets its answer.
pub fn intercept_request(request: &str) -> Cow<'_, str> {
    if settings::ghost_mode() {
        if let Some(replaced) = ghost::rewrite(request) {
            return Cow::Owned(replaced);
        }
    }
    Cow::Borrowed(request)
}

/// An object TDLib returned (update or answer), before Quill reads it.
/// Read-only today; the snapshot layer for "keep deleted messages" hangs
/// here (see the roadmap in HANDOFF).
pub fn observe_update(_object: &str) {}
