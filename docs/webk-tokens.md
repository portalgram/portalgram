# Web K visual tokens

Values measured from screenshots of Telegram Web K (`docs/reference/`, 1x, 2552×1353)
and the radius scale of the public tweb stylesheet (`src/scss/variables.scss`).
Only numbers and colours are recorded here; no Web K code is used.

## Colours

| Token | Light | Dark |
|---|---|---|
| primary (accent, selected chat, FAB, send button) | `#3390ec` | `#8774e1` |
| surface (sidebar, header pill, composer pill, menus) | `#ffffff` | `#212121` |
| background (search field, inactive fills) | `#f1f3f5` (search) / `#f4f4f5` | `#181818` |
| primary text | `#000000` | `#ffffff` |
| secondary text (previews, timestamps) | `#707579` (measured ≈ `#8d9194` on anti-aliased glyphs) | `#aaaaaa` |
| active folder tab background | `#d3e6fa` (primary @ ~20%) | `#343044` |
| outgoing bubble | `#e3fee0` | `#8774e1` |
| outgoing time / checks | `#4fae4e` | `rgba(255,255,255,.6)` |
| incoming bubble | `#ffffff` | `#212121` |
| date pill / service message | wallpaper tinted, ~`rgba(0,0,0,.2)` over the pattern, white text | same |
| chat background (light) | 4-colour gradient `#dbddbb`, `#6ba587`, `#d5d88d`, `#88b884` + doodle pattern | black `#000000` with purple pattern |

## Geometry (CSS px at 100 %)

| Token | Value |
|---|---|
| Left column width | 360 (floating panel, 16 margin from window edges) |
| Panel radius | 24 (`$border-radius-big`) |
| Medium radius (inputs, buttons, menu) | 16 |
| Small radius | 12 |
| Chat header pill | height 48, radius 24, width = chat column, 16 from top |
| Composer pill | height 48, radius 24, 16 from bottom; send/mic button 48 round |
| Chat column (bubbles) max width | ~696 (header and composer share it), centered |
| Chat list row | height 72, inner radius 12, 8 side inset, avatar 54 |
| Folder tabs | height 48 pill strip, active tab pill radius 20 |
| Search field | height 44, radius 22 |
| Bubble radius | 12 (big), 6 at the grouped corner; tail on the last bubble of a group |
| Message text | 16 / line 1.3125; time 12 |
| Font | Roboto, system fallback (Segoe UI on Windows) |
| FAB (new message) | 54 round, primary, 16 from panel corner |
