# Upstream Icon Resources

These icon masks are unmodified copies from [Telegram Desktop](https://github.com/telegramdesktop/tdesktop).

- **Application repository commit:** `be80088b699f1e9e3f1a1c1f9cc7302d97978441` (Telegram Desktop `v7.5.4`)
- **UI submodule (`lib_ui`) commit:** `606f5420a4c305547ad892b9377e0420fc7482c4` (verified byte-for-byte against the reference tree)

## Directory Mapping

| Directory | Upstream Source Path |
| --- | --- |
| `icons/app/` | `Telegram/Resources/icons/` |
| `icons/ui/` | `Telegram/lib_ui/icons/` |

Original density variants (`1x`, `@2x`, `@3x`) are preserved unchanged. Selected masks are tinted at build time by `build.rs` and dynamically at runtime by `src/ui/icons.rs`.

Licensed under GPLv3 with the original OpenSSL linking exception. See [../../LICENSE](../../LICENSE) and [../../LEGAL](../../LEGAL).
