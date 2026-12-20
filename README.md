# PortalGram

A native Telegram client for Windows, written in Rust. No web view, no JavaScript:
the interface is drawn on the GPU with [GPUI](https://www.gpui.rs) and talks to
Telegram through [TDLib](https://core.telegram.org/tdlib).

PortalGram is a fork of [Quill](https://github.com/shinycake/quill). The goal is a
light client that looks and behaves like Telegram Web K (rounded floating panels,
bubbles with tails, patterned wallpaper) and has room for client-side features such
as a ghost mode.

![PortalGram, light theme](docs/compare/after-portalgram.jpg)

> PortalGram is an independent project. It isn't affiliated with or endorsed by
> Telegram. Early, experimental software: keep an official Telegram app installed.

## Install

There are no binary releases yet. Build from source (below).

## Build (Windows x64)

Requirements: Rust (the version in `rust-toolchain.toml`), Visual Studio 2022 Build
Tools with the C++ workload.

1. Get your own `api_id` / `api_hash` at https://my.telegram.org and put them into
   `portalgram.local.env` in the repository root (the file is gitignored):

   ```
   TELEGRAM_API_ID=12345678
   TELEGRAM_API_HASH=0123456789abcdef0123456789abcdef
   PORTALGRAM_TDJSON_PATH=C:\path\to\tdjson.dll
   ```

2. `tdjson.dll` (TDLib 1.8.72) and the other runtime DLLs: take them from the Quill
   Windows release `v2026.1217.7446` (`quill-windows-x86_64.zip`) and put them next to
   the built executable, or point `PORTALGRAM_TDJSON_PATH` at `tdjson.dll`.
   `scripts/build-tdlib-windows.ps1` builds TDLib yourself.

3. Build and run:

   ```
   cargo build --release --features ui -j 6
   target\release\quill.exe
   ```

   On machines with less than ~32 GB of RAM limit parallel jobs (`-j 6`): the UI
   crate is large and parallel rustc processes can run out of commit memory.
   For UI iteration use `--profile fastrel` (no LTO, incremental).
   Run only one instance at a time: two instances on the same data folder can
   lose the Telegram session.

## License

MIT, see [LICENSE](LICENSE). Third-party components and their licenses are listed in
[THIRD_PARTY.md](THIRD_PARTY.md) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Acknowledgements

- [Quill](https://github.com/shinycake/quill) by shinycake (MIT): the code base this
  project is built on. The original README is kept in [docs/QUILL_README.md](docs/QUILL_README.md).
- [TDLib](https://github.com/tdlib/td) (BSL-1.0)
- [GPUI](https://github.com/zed-industries/zed) and gpui-kit
- [Lucide](https://lucide.dev) icons (ISC)
