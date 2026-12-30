# PortalGram

**PortalGram** is an unofficial, experimental desktop client for the Telegram API built with **Rust** and **GPUI**, inspired by the design language, geometry, motion, and usability of **Telegram Desktop v7.5.4**.

> [!NOTE]
> PortalGram is an independent, work-in-progress project and is **not** affiliated with, endorsed by, or maintained by Telegram.

---

## Why PortalGram Exists

Telegram Desktop sets a very high bar for desktop messaging apps: crisp typography, instant keyboard navigation, thoughtful spacing, responsive animations, and faithful icon design.

The goal of **PortalGram** is to preserve that exact look and feel while moving the desktop user interface to **Rust + GPUI** for:

- **Lower memory footprint** and a leaner GPU-accelerated UI layer
- **Faithful visual parity** with Telegram Desktop's official `.style` metrics, palettes, typography (Open Sans), and original vector/raster masks
- **Smooth, native-feeling motion** for screen transitions, drawer slides, folder switches, message sending flights, theme changes, ripple feedback, and voice/media playback
- **Out-of-the-box backend integration** via a dedicated native session/MTProto backend process during the incremental migration
- **Clean extensibility** so PortalGram-specific settings and customization features can sit naturally inside the original Telegram UI kit

---

## Key Capabilities & Current Scope

PortalGram is being ported incrementally from a native Qt UI to GPUI while delegating session persistence, MTProto networking, and specialized media decoding to the companion C++ backend (`PortalBackend.exe`):

| Area | What Is Implemented in GPUI |
| --- | --- |
| **Window & Shell** | Custom Windows title bar, native window control areas, scale-aware icon density selection, and selectable Windows app icon (6 bundled variants, rounded or square) |
| **Onboarding & Auth** | Welcome screen with animated cover art, QR login view rendering live frames from the native component, phone number entry, searchable country selector, and verification code entry |
| **Chat List & Folders** | Dialog rows with avatars, unread counters, delivery receipts, dates, live search filtering, folder column, and slide animations between folders/archive |
| **Message History** | Grouped message bubbles, incoming/outgoing tails, delivery states, text shaping/wrapping, spoiler reveal state, timestamps, and scrollable history viewport |
| **Composer & Sending** | Growing message input field, caret blinking, single-line message sending flight animation, and pending-send reconciliation with backend-assigned local message IDs |
| **Media Controls** | Voice message waveform rendering, playback state interpolation, transcription button hook, and round video frame display with render acknowledgements |
| **Navigation & Menus** | Animated slide-out navigation drawer with profile summary, native-backed GPUI context menus with keyboard navigation, and night-mode confirmation dialogs |
| **Settings & Appearance** | GPUI settings layer (`Main`, `PortalGram`, `Appearance`), live search in main settings, application icon picker, round/square icon toggle, and Fade / Wave theme transition modes |
| **Theming & Assets** | Dynamic palette tinting driven by the backend, pre-multiplied alpha Lanczos3 raster scaling, and unmodified upstream icon masks with 1x/2x/3x variants |
| **System Tray** | Custom PortalGram tray icons (default and unread notification states) exported through `bridge/tray.rs` for the Windows backend |

> [!IMPORTANT]
> PortalGram is still under active development. Complex editors, submenus, some settings pages, localization coverage, accessibility, full IME support, and full MTProto/media ownership remain backed by the native C++ process while the migration continues.

---

## Architecture Overview

PortalGram currently uses a **two-process architecture** during migration:

```mermaid
flowchart LR
    UI["portalgram.exe (Rust + GPUI)\nVisible UI, layout, animations, input"]
    BE["PortalBackend.exe (C++ / TDesktop core)\nMTProto, session state, media & native fallback"]

    UI -- "Line-delimited commands (stdin pipe)" --> BE
    BE -- "Events, palettes, frames & state (stdout pipe)" --> UI
```

- **`portalgram.exe`** owns the visible GPUI window, rendering, layout, animation timing, user input handling, and in-memory raster caching.
- **`PortalBackend.exe`** owns MTProto networking, the isolated profile directory (`PortalGramProfile`), session persistence, Lottie/video decoding, downloads, and fallback Qt screens/submenus for areas not yet ported.

For a full breakdown of every directory, module, process boundary, and build pipeline step, see [architecture.md](architecture.md).

---

## Repository Structure

```text
.
├── .github/workflows/       # CI credential validation workflow (uses GitHub Secrets)
├── assets/
│   ├── icons/               # PortalGram app icons, tray icons, and static QR branding assets
│   └── tdesktop/            # Original Telegram Desktop icon masks (1x / 2x / 3x) + UPSTREAM.md
├── bridge/                  # Scripts, C++ headers, and tray icon library for the native backend
├── src/                     # Rust + GPUI application modules
│   └── ui/                  # Reusable UI primitives (bubbles, composer, icons, raster, voice, etc.)
├── tools/                   # Standalone helper examples (icon conversion & backend probe)
├── build.rs                 # Extracts styles/fonts/country data from TDesktop and tints icon masks
├── Cargo.toml               # Crate metadata, dependencies, and example targets
├── Cargo.lock               # Locked dependency versions
├── portalgram.rc            # Windows executable icon resource
├── architecture.md          # Detailed technical architecture documentation
├── LEGAL                    # Upstream Telegram Desktop legal notice
└── LICENSE                  # GNU GPLv3 with OpenSSL exception
```

---

## Building on Windows

### Prerequisites

- **Rust** `1.100.1` (MSVC toolchain)
- **MSVC 2022** & Windows SDK
- **CMake** & **Ninja** (for configuring/building the companion C++ backend)
- A local checkout of **Telegram Desktop `v7.5.4`** (`TDESKTOP_SOURCE`), used at build time for styles, fonts, and country metadata

### 1. Build and Test the Rust / GPUI Client

Set `TDESKTOP_SOURCE` to the root of your Telegram Desktop `v7.5.4` checkout (defaults to `..` if omitted):

```powershell
$env:TDESKTOP_SOURCE = "path\to\tdesktop"
cargo test --locked
cargo build --locked
```

### 2. Configure the Companion C++ Backend (Optional / Trusted Builds)

For building `PortalBackend.exe` in a trusted environment, supply your Telegram API credentials only during CMake configuration:

```powershell
$env:TDESKTOP_API_ID = "<your-api-id>"
$env:TDESKTOP_API_HASH = "<your-api-hash>"
./bridge/configure.ps1 -SourceRoot $env:TDESKTOP_SOURCE -BuildRoot ./out/native
```

Place the compiled backend binary as `PortalBackend.exe` alongside `portalgram.exe` together with its runtime dependencies and `portal_icons.dll` (built from `bridge/tray.rs`).

> [!TIP]
> For repository CI validation, `TDESKTOP_API_ID` and `TDESKTOP_API_HASH` are stored in **GitHub Actions Secrets** and validated by [`.github/workflows/credentials.yml`](.github/workflows/credentials.yml) without printing or committing their values.

---

## Privacy & Repository Hygiene

This repository intentionally excludes:

- API credentials (`TDESKTOP_API_ID`, `TDESKTOP_API_HASH`), private keys, and `.env` files
- User profiles, `tdata/`, `PortalGramProfile/`, session files, and logs
- Build artifacts (`target/`, `out/`, `.exe`, `.dll`, `.pdb`, `CMakeCache.txt`)
- Local screenshots, media captures, and test recordings
- Internal scratch notes, agent instructions, and local working documents

---

## License & Attribution

PortalGram is distributed under the **GNU General Public License v3.0** with the **OpenSSL linking exception**, matching upstream Telegram Desktop.

- See [LICENSE](LICENSE) for the full license text.
- See [LEGAL](LEGAL) for the upstream copyright and special exception notice.
- See [assets/tdesktop/UPSTREAM.md](assets/tdesktop/UPSTREAM.md) for the exact upstream icon mask revisions.
