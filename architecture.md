# PortalGram Architecture

This document describes the actual module layout, process boundaries, data flow, rendering pipeline, and build setup of **PortalGram** on Windows x64.

---

## 1. Design Principles

PortalGram is an incremental rewrite of the Telegram Desktop user interface in **Rust + GPUI**:

- **Strict visual parity** — Dimensions, spacing, fonts, colors, and icon masks are sourced directly from Telegram Desktop `v7.5.4` rather than re-approximated by hand.
- **Process isolation** — The GPUI frontend never writes session data or speaks MTProto directly; a dedicated native backend owns persistence, networking, and specialized media decoding.
- **Single-purpose modules** — UI widgets, protocol decoding, state management, and platform interop are split into small, readable files.
- **Explicit fallbacks** — Screens, submenus, and settings sections that are not yet ported delegate cleanly to the native Qt backend rather than silently failing or faking behavior.

---

## 2. Process & Ownership Model

```mermaid
sequenceDiagram
    participant User
    participant GPUI as portalgram.exe (GPUI)
    participant Pipe as Inherited stdin/stdout pipes
    participant BE as PortalBackend.exe (C++)

    User->>GPUI: Launch application
    GPUI->>BE: Spawn with isolated PortalGramProfile
    BE->>Pipe: Session hint / auth state / QR frames / palette
    Pipe->>GPUI: Background reader thread updates bounded channels
    GPUI->>GPUI: Render frames, animations, and user input
    User->>GPUI: Click, type, navigate, open menu or settings
    GPUI->>Pipe: Line-delimited action commands
    Pipe->>BE: Execute against MTProto / Qt controllers
```

| Responsibility | Owner |
| --- | --- |
| Visible window, layout, hit-testing, and GPU rendering | `portalgram.exe` (Rust + GPUI) |
| Animation clocks (cover, drawer, folder slide, ripple, sending flight, theme wave/fade) | `portalgram.exe` |
| In-memory raster resizing cache (`Raster`) | `portalgram.exe` |
| Local window icon preference (`PortalGramProfile/appearance`) | `portalgram.exe` |
| MTProto session, keys, and `tdata` writes | `PortalBackend.exe` (C++) |
| QR login token generation and live QR frame rendering | `PortalBackend.exe` |
| Dialog list hydration, message history loading, and sending | `PortalBackend.exe` |
| Wallpaper rendering (`Ui::CacheBackground`), Lottie, and live round video decoding | `PortalBackend.exe` |
| System tray integration & custom tray icons (`portal_icons.dll`) | `PortalBackend.exe` + `bridge/tray.rs` |
| Unported Qt settings pages, editors, and submenus | `PortalBackend.exe` |

---

## 3. Repository Layout

### Root Files

| Path | Purpose |
| --- | --- |
| `Cargo.toml` / `Cargo.lock` | Crate configuration (`portalgram`), pinned dependencies (`gpui 0.3.0`, `gpui_platform 0.3.0`, `image 0.25`, `resvg`, `embed-resource`), and standalone example targets |
| `build.rs` | Build-time asset generator: extracts styles, fonts, and country records from `TDESKTOP_SOURCE`, generates rounded icon variants, tints selected masks, and embeds the Windows icon resource |
| `portalgram.rc` | Windows resource script assigning `assets/icons/iconmain.ico` to the executable |
| `.github/workflows/credentials.yml` | Manual GitHub Actions workflow on `main` validating `TDESKTOP_API_ID` and `TDESKTOP_API_HASH` secrets without exposing their values |
| `LICENSE` / `LEGAL` | GPLv3 license and upstream Telegram Desktop OpenSSL linking exception |

### Assets (`assets/`)

| Path | Purpose |
| --- | --- |
| `assets/icons/` | Bundled PortalGram application icons (`iconmain.ico`, `1.ico`–`5.ico`), Windows tray icons (`pg_tray.ico`, `pg_tray_notify.ico`), and static QR logo/placeholder PNGs |
| `assets/tdesktop/icons/app/` | Unmodified icon masks preserving Telegram Desktop's `Telegram/Resources/icons` directory structure (1x / 2x / 3x) |
| `assets/tdesktop/icons/ui/` | Unmodified icon masks preserving `Telegram/lib_ui/icons` directory structure (1x / 2x / 3x) |
| `assets/tdesktop/UPSTREAM.md` | Exact upstream commit revisions and verification note for copied masks |

> Only masks explicitly referenced in `build.rs` and `src/ui/icons.rs` are compiled into `portalgram.exe`.

### Core Rust Modules (`src/`)

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Application entry point, GPUI window creation, font loading, global render loop, animation frame scheduling, and top-level `Welcome` view |
| `src/lib.rs` | Library export exposing `welcome` geometry helpers for tests and static linkage |
| `src/caption.rs` | Custom frameless Windows title bar and native window control hit areas (minimize, maximize/restore, close) |
| `src/backend.rs` | Spawns `PortalBackend.exe`, manages stdin/stdout pipes with a bounded writer queue, parses incoming events, and decodes wallpaper/round video frames on worker threads |
| `src/codec.rs` | Bounded decoding helpers for hex-encoded and delimited protocol fields |
| `src/login.rs` | Central application state for authentication and active session (`Login`), command dispatch, event ingestion, folder cache, and session resume hints |
| `src/welcome.rs` | Pure layout math and easing curves for the welcome screen cover and departing/entering transitions |
| `src/screens.rs` | GPUI views for QR login, phone number entry, country picker, and verification code entry |
| `src/countries.rs` | Loads and filters the country calling-code catalog extracted from TDesktop during `build.rs` |
| `src/qr.rs` | Validates and decodes live PNG frames emitted by the native QR widget into `RenderImage` |
| `src/chats.rs` | Decodes dialog snapshots, reuses unchanged avatar rasters, filters by search query, renders dialog rows, and drives `FolderTransition` slide animations |
| `src/folders.rs` | Renders the folder sidebar column and folder filter items using upstream icon masks |
| `src/history.rs` | Decodes message history snapshots, renders scrollable message lists, and preserves margins and scroll extent |
| `src/menu.rs` | Decodes profile metadata/menu entries and renders the animated slide-out navigation drawer |
| `src/context_menu.rs` | Generation-tracked GPUI context menu layer with backend-supplied items/icons, keyboard navigation, and safe dispatch (ignores stale generations) |
| `src/settings.rs` | GPUI settings overlay (`Main`, `PortalGram`, `Appearance`), live search, custom app icon picker (6 icons, rounded or square), and theme transition mode selector |
| `src/platform.rs` | Windows-specific helpers: applying `HICON` window icons from bundled ICO data and capturing the own window for theme transition effects |

### Reusable UI Kit (`src/ui/`)

| File | Responsibility |
| --- | --- |
| `src/ui/mod.rs` | Module exports for the UI kit |
| `src/ui/icons.rs` | Centralized registry of TDesktop icon masks (`Icons`), dynamic palette tinting, scale-factor selection, and `RenderImage` decoding for live graphics |
| `src/ui/raster.rs` | In-memory RGBA source wrapper with premultiplied-alpha **Lanczos3** resizing and physical-pixel caching |
| `src/ui/metrics.rs` | Exposes generated layout constants from upstream `.style` files (`chat_metrics.rs`) and `DIALOGS_WIDTH` |
| `src/ui/text.rs` | Simple text shaping and wrapping (`WrappedLine` layout) shared by bubbles, composer, and sending-flight layers |
| `src/ui/bubble.rs` | Message bubble chrome, grouping logic (sender, forwarding, day boundaries, timestamps), and `skipBlock` spacing for time/receipts |
| `src/ui/composer.rs` | Message input box layout, auto-growing height calculation, and blinking caret positioning |
| `src/ui/sending.rs` | Tracks pending send confirmations by internal UI nonce (mapped to backend-assigned local `MsgId`) and drives the `MessageSendingTextFlight` transition |
| `src/ui/voice.rs` | Voice message waveform geometry and smooth playback progress interpolation |
| `src/ui/round.rs` | Displays round video frames indexed by `(peer, id, serial)` and sends `round_seen` acknowledgements after paint |
| `src/ui/message_info.rs` | Timestamp and delivery-receipt layout inside message bubbles |
| `src/ui/ripple.rs` | Press ripple state and painting (`650ms` / `200ms`, `easeOutQuint`) with circular and rectangular clipping |
| `src/ui/toggle.rs` | Switch geometry matching upstream `ToggleView` |
| `src/ui/confirm.rs` | Modal confirmation dialog (used for night-mode warning and backend prompts) |
| `src/ui/theme_transition.rs` | Smooth **Fade** and **Wave** theme transitions using a captured frame of the previous window state |

### Native Bridge (`bridge/`)

| File | Purpose |
| --- | --- |
| `bridge/configure.ps1` | Validates API credentials and runs CMake configuration on an isolated copy of Telegram Desktop `v7.5.4` |
| `bridge/credentials.cmake` | CMake script verifying `TDESKTOP_API_ID` and `TDESKTOP_API_HASH` format without printing secrets |
| `bridge/attach.ps1` | Hooks welcome-screen activation to transition automatically to QR login |
| `bridge/auth.ps1` | Injects login state/QR frame hooks into an isolated copy of TDesktop intro widgets |
| `bridge/login.h` | Bounded line-oriented pipe protocol over inherited stdin/stdout handles |
| `bridge/session.ps1` | Attaches `MainWidget` to the session bridge in an isolated copy of TDesktop |
| `bridge/session.h` | Publishes palette updates, menu/settings labels, dialogs, avatars, history, wallpapers, round video frames, and context menu actions |
| `bridge/tray.ps1` | Wires Windows tray icon loading in TDesktop to `portal_icons.dll` |
| `bridge/tray.rs` | Standalone Rust `cdylib` exporting embedded default/unread tray and app ICO buffers |

> Bridge patch scripts are always applied to a **separate, isolated copy** of pinned upstream Telegram Desktop `v7.5.4`—never directly to the upstream reference checkout.

### Tools (`tools/`)

| File | Purpose |
| --- | --- |
| `tools/prepare_icons.rs` | Cargo example converting source PNG artwork into multi-resolution ICO files with rounded corners (skipping rounding for tray icons) |
| `tools/backend_probe.rs` | Standalone Cargo example for verifying backend IPC (read-only by default; supports `--send-saved-test` and `--play-saved-media` against an isolated profile) |

---

## 4. Threading & Media Pipeline

- **Bounded backend writes** — Commands sent to `PortalBackend.exe` go through a bounded queue to prevent UI stalls.
- **Latest-frame semantics** — Sequential state events (auth state, session state, dialog snapshots) are processed in order, while live QR and video frames keep only the newest frame.
- **Worker-thread image processing** — Wallpaper and round-video frame decoding runs off the GPUI UI thread so window painting stays responsive.
- **Explicit round-video pacing** — `ui/round.rs` notifies the backend only after a visible frame is painted; the backend advances the decoder after receiving that acknowledgement.
- **Asset lifecycle** — Retired `RenderImage` instances are collected and dropped through GPUI (`cx.drop_image`).
- **Palette-aware icons** — Theme changes trigger palette updates from the backend; icons are tinted in memory while preserving their original alpha masks.

---

## 5. Build Pipeline

1. **Toolchain**: Rust `1.100.1` (MSVC), GPUI `0.3.0`, MSVC 2022, Windows SDK.
2. **Source tree**: `TDESKTOP_SOURCE` points to Telegram Desktop `v7.5.4` (defaults to `..`).
3. **Rust build & tests**:
   ```powershell
   cargo test --locked
   cargo build --locked
   ```
4. **Native backend** (optional, requires prepared TDesktop Windows dependencies):
   ```powershell
   ./bridge/configure.ps1 -SourceRoot $env:TDESKTOP_SOURCE -BuildRoot ./out/native
   ```
5. **Tray icon library**:
   ```powershell
   rustc --edition 2024 --crate-type cdylib bridge/tray.rs -o portal_icons.dll
   ```
6. **Packaging note**: Runtime expects `PortalBackend.exe`, its Qt/runtime DLLs, and `portal_icons.dll` alongside `portalgram.exe`. User state is stored in `PortalGramProfile/`.

---

## 6. Known Boundaries

- The two-window handoff between GPUI and fallback Qt dialogs is temporary during incremental migration.
- Rich text editing, full IME composition, text selection, accessibility trees, and several settings subsections still delegate to Qt.
- Per-chat themes, animated gradient backgrounds, and full localization coverage are still in progress.
- Third-party session import is not yet implemented.
