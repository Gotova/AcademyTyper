# AcademyTyper

A two-colour pixel-art desktop companion for Windows. A magic-academy student sits on your desktop and grows
with every word you type. See [DESIGN.md](DESIGN.md) for the full design.

## Requirements

- Windows 10/11 (WebView2 is built into Windows 11)
- [Rust](https://rustup.rs) (MSVC toolchain) and Visual Studio C++ Build Tools
- Node.js 20+

## Commands

```powershell
npm.cmd install
npm.cmd run tauri dev        # run with hot reload
npm.cmd run tauri build      # installer in src-tauri/target/release/bundle/nsis
cd src-tauri; cargo test     # word-counting tests
```

Use `npm.cmd` rather than `npm` in Windows PowerShell: when script execution is disabled (the default policy),
`npm` resolves to `npm.ps1` and is blocked before anything runs.

## Controls

- **Ctrl+Alt+W** cycles full mode → small mode → tray only.
- Drag either window anywhere. It snaps to screen edges and remembers its position.
- Small mode: double-click to open full mode.
- Tray icon: left-click opens full mode. Right-click for modes, theme, pause and quit.

## Where things live

| Path | What |
|---|---|
| `src-tauri/src/counter.rs` | Global keyboard hook and word detection (nothing typed is stored) |
| `src-tauri/src/modes.rs` | Full, small and tray mode windows; snapping; WebView2 memory flags |
| `src-tauri/src/tray.rs` | Tray icon (progress ring) and menu |
| `src-tauri/src/fullscreen.rs` | Hide and pause while a fullscreen app is in front |
| `src-tauri/src/state.rs` | Save file and settings (`%APPDATA%\AcademyTyper\save.json`) |
| `src/pixel.ts` | Two-colour renderer (1-bit buffer, dithered theme crossfade) |
| `src/font.ts` | Placeholder 5×7 bitmap font |
| `src/scene.ts` | Placeholder room scene (to be replaced by sprite sheets) |
| `src/full.ts`, `src/mini.ts` | Full mode and small mode |

## Testing switches (debug builds only)

- `ACADEMYTYPER_DATA_DIR=<folder>` uses a throwaway save folder (works in any build).
- `ACADEMYTYPER_COUNT_INJECTED=1` also counts software-generated keystrokes, so scripts can type.
- `ACADEMYTYPER_WEBVIEW_ARGS="..."` adds extra WebView2 flags for memory experiments.
