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
