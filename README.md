# AcademyTyper

A two-colour pixel-art desktop companion for Windows. A magic-academy student sits on your desktop and grows
with every word you type. See [DESIGN.md](DESIGN.md) for the full design, [SOVEREIGN_GATE.md](SOVEREIGN_GATE.md) for
the Sovereign Gate (a separate board, in progress) and [ART_CHECKLIST.md](ART_CHECKLIST.md) for the hand-drawn art.

## Requirements

- Windows 10/11 (WebView2 is built into Windows 11)
- [Rust](https://rustup.rs) (MSVC toolchain) and Visual Studio C++ Build Tools
- Node.js 20+

## Commands

```powershell
npm.cmd install
npm.cmd run tauri dev        # run with hot reload
npm.cmd run tauri build      # installer in src-tauri/target/release/bundle/nsis
npm.cmd run release -- 0.2.0 "What's new"   # publish an update (see "Updates")
cd src-tauri; cargo test     # the app's tests (word counting, game rules, save file, stats, Sovereign Gate data)
```

The shared libraries are tested on their own: `cargo test` in `crates/progress` and `crates/desk-link`, and from
`crates/desk-render`:

```powershell
cargo test                   # screens, fonts, dates, time zones, calendar links
cargo run --example preview  # every screen as PNGs in target/desk-preview
```

**Sovereign Gate firmware** (`firmware/`, for the Waveshare ESP32-S3-RLCD-4.2) needs the Xtensa Rust toolchain:
`cargo install espup espflash --locked`, then `espup install --targets esp32s3`. In each new PowerShell window, run
`. $HOME\export-esp.ps1` first, then from `firmware/`:

```powershell
cargo build --release        # build only
cargo run --release          # build, put it on the board over USB and show its log
```

Quit AcademyTyper first: while the app talks to the display it holds its COM port, and espflash can't open it.

Use `npm.cmd` rather than `npm` in Windows PowerShell: when script execution is disabled (the default policy),
`npm` resolves to `npm.ps1` and is blocked before anything runs.

## Installing (for friends)

`npm.cmd run tauri build` produces `src-tauri/target/release/bundle/nsis/AcademyTyper_<version>_x64-setup.exe`
(about 3 MB). Send that one file.

- Installs for the current user only (no admin prompt) into `%LOCALAPPDATA%\AcademyTyper`, with a Start menu entry.
- It isn't code-signed, so Windows SmartScreen warns on first run: **More info → Run anyway**.
- WebView2 is part of Windows 11; on older Windows 10 the installer downloads it.
- **Start with Windows** is a switch in the settings window (off by default). It writes a value under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; release builds refresh the path on every launch, and the
  uninstaller removes it (`src-tauri/windows/nsis-hooks.nsh`).
- Uninstalling keeps the save in `%APPDATA%\AcademyTyper`, so a reinstall picks up where you left off.

## Updates

Installed apps update themselves from this repo's GitHub releases: Settings → App → **Check for updates**, then
**Install** (`src-tauri/src/update.rs`, tauri-plugin-updater). To publish one, commit everything and run
`npm.cmd run release -- 0.2.0 "What's new"` (`tools/release.mjs`): it sets the version, builds a signed installer,
writes `latest.json`, commits "Version 0.2.0", tags `v0.2.0`, pushes and creates the release with `gh`.

The signature uses the key in `%USERPROFILE%\.tauri\academytyper.key` (its public half is in `tauri.conf.json`).
**Keep a copy of it somewhere safe**: without it no update can be signed, and installed apps only accept updates
signed with it. Apps installed before the update button existed need the new installer once.

## Controls

- **Ctrl+Alt+W** cycles full mode → small mode → tray only.
- Drag either window anywhere. It snaps to screen edges and remembers its position.
- Small mode: double-click to open full mode.
- Full mode: the open book left of the crowns opens the spellbook, the sliders button opens the settings window.
- Tray icon: left-click opens full mode. Right-click for the modes, pause counting, settings and quit.

## Where things live

| Path | What |
|---|---|
| `src-tauri/src/counter.rs` | Keyboard input (Raw Input) and word detection (nothing typed is stored) |
| `src-tauri/src/focus.rs` | Is the focus in a text field? (caret or UI Automation; only words typed there count) |
| `src-tauri/src/game.rs` | Game rules (tiers, upgrades, Crowns, ritual, rooms); the spellbook gets them through `get_game` |
| `src-tauri/src/modes.rs` | Full, small and tray mode windows; snapping; WebView2 memory flags |
| `src-tauri/src/tray.rs` | Tray icon (progress ring) and menu |
| `src-tauri/src/fullscreen.rs` | Hide and pause while a fullscreen app is in front |
| `src-tauri/src/state.rs` | Save file (`%APPDATA%\AcademyTyper\save.json`, version 2; version 1 saves convert on first start) |
| `src-tauri/src/settings.rs`, `src/settings.ts` | The settings window |
| `src-tauri/src/desk/` | Sovereign Gate data: weather, calendars, music, time zone, Wi-Fi, the preview |
| `src-tauri/src/desk/board.rs`, `link.rs`, `serial.rs` | The display over USB: finding its COM port, the conversation with it (tested against a pretend board in `link/tests.rs`), keeping it up to date |
| `crates/progress/` | The progress (`no_std`): per device counters, upgrades, shelf, goal days, and merging copies from several PCs and the board |
| `crates/desk-render/` | Sovereign Gate library (`no_std`, no dependencies): screens, fonts, icons, dates, time zones, calendar links, the panel's pixel order; shared by the app and the board firmware |
| `crates/desk-link/` | The messages between app and board and how they travel over USB (COBS packets with a checksum, postcard inside); `no_std`, shared |
| `firmware/` | The Sovereign Gate's program (ESP32-S3, esp-hal with Embassy). So far: display, status screen, USB link, KEY button |
| `src/pixel.ts` | Two-colour renderer (1-bit buffer, ordered dither for small mode's fade) |
| `src/font.ts` | Placeholder 5×7 and 3×5 bitmap fonts |
| `src/scene.ts` | The room scene: background, desk character, furniture, aura |
| `src/principal.ts` | The principal NPC in her office (reads, paces, glares at typing) |
| `src/full.ts`, `src/mini.ts` | Full mode and small mode |
| `src/ritual.ts` | The focus ritual on screen: runes, focus view, shockwave, the ritual's numbers (full mode, small mode, spellbook) |
| `crates/desk-render/src/ritual.rs` | The same on the Sovereign Gate |
| `tools/status-icons.mjs` | Writes the status screens' pictures (`crates/desk-render/src/status_icons.rs`) from `art/status-icons` and the rune circle |
| `tools/desk-fonts.mjs` | Writes the display fonts (`crates/desk-render/src/fonts.rs`) from `art/fonts/glyphs.json` and `src/font.ts` |

## Testing switches (debug builds only)

- `ACADEMYTYPER_DATA_DIR=<folder>` uses a throwaway save folder (works in any build). In a debug build it also
  gets its own WebView2 profile and skips the single-instance check, so it runs next to the installed app.
- `ACADEMYTYPER_DEBUG_<NAME>`, read through the `debug_env` command, for screenshot checks without clicking:
  - `PAGE=<page>` opens the spellbook on that page (e.g. `keys`, `places`).
  - `TIME=HH:MM` pins the window's sky to that time.
  - `SCENE=<character>@<location>` shows that character and room (e.g. `aster@office`) without unlocking anything.
  - `SETTINGS=<section>` opens the settings window scrolled to a section (e.g. `calendars`).
  - `DESK=<view>` opens the settings window with the display preview on that view (`clock`, `calendar`,
    `academy`, `music`, the ritual's `ritual` and `ritualEnd`, or a status screen: `hello`, `install`, `setup`,
    `connecting`, `update`).
  - `SETUP=1` opens the display's setup window.
- `ACADEMYTYPER_COUNT_INJECTED=1` also counts software-generated keystrokes, so scripts can type.
- `ACADEMYTYPER_NO_KEYBOARD=1` leaves the keyboard alone: Windows hands background keys to one app only, so a
  test copy would otherwise take them from the installed app.
- `ACADEMYTYPER_DEBUG_RITUAL=<seconds>` makes a focus ritual that long (at least 10), to try its end quickly.
- `ACADEMYTYPER_WEBVIEW_ARGS="..."` adds extra WebView2 arguments for memory experiments.
