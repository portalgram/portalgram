# Memory measurements

Method: Windows 11 x64, release build, one signed-in account, chat list loaded,
the same chats opened (Saved Messages; the account has no other own chats to
open without touching other people's chats), 60 s idle after loading, window
maximized on a 2560×1440 monitor. Measured with `scripts/pg-mem.ps1`
(Working Set, Private Working Set, Private Bytes; TDLib runs in the same
process).

| Build | Working Set | Private WS | Private Bytes |
|---|---|---|---|
| Baseline: Quill v2026.1217.7446 code, Classic layout, PortalGram data dir (release, LTO thin) | 164.3 MB | 55.5 MB | 140.8 MB |
| After: PortalGram 2026-12-20 (Floating layout, Web K Light theme, pattern wallpaper, 16 px text), release (LTO thin), sample 1 / sample 2 a minute later | 177.1 / 176.8 MB | 79.5 / 79.2 MB | 176.0 / 175.7 MB |

Notes:

- The "after" build uses more memory than the baseline: +13 MB working set,
  +35 MB private bytes. Not investigated yet. Likely contributors: the decoded
  pattern wallpaper and its gradient layer at 2560×1440 (the baseline showed a
  plain gradient), and a fresh TDLib session (the account was signed in again
  right before the measurement, so caches differ). Next step: measure with the
  pattern turned off to separate the two.
- The 100 MB idle target is not met by either build.
- Start-up time was not measured.
