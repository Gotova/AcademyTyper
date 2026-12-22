# AcademyTyper Sovereign Gate

Notes for the **Sovereign Gate**, the desk display of AcademyTyper (its official name since 2026-12-10), on the
Waveshare ESP32-S3-RLCD-4.2 board. In code and in these notes it is often just "the display" or "the board";
the code keeps its technical names (`desk`, `desk-render`, `desk-link`).
**Status:** work started 2026-12-06 with the user's OK. The boards are not here yet; phases 1 and 2 (the shared
display library and the PC side) are built and checked on the PC (see 10).

> **Microphones are forbidden (high priority).** The board's two microphones stay switched off and are never used by
> any feature. The firmware never initialises the microphone chip (ES7210).

---

## 1. Hardware

- Waveshare ESP32-S3-RLCD-4.2, the version without a battery (4 ordered).
- 4.2" reflective LCD, 400 × 300, black and white, no backlight, refreshes at about 30 Hz.
- ESP32-S3 with 2.4 GHz Wi-Fi (and Bluetooth LE, unused), 16 MB flash, 8 MB PSRAM, TF card slot.
- USB-C port for power and data.
- Real-time clock chip; a rechargeable PH1.0 backup battery for it is optional.
- 18650 battery holder, so a battery can be added later. Battery use is not a concern: it would stay charged.
- Buttons: KEY (left: clock / calendar), BOOT (spellbook / ritual, see 3) and PWR (hardware only, the firmware can't see it).
- Temperature and humidity sensor and a speaker header (unused: the display makes no sounds, 3.7).
- Two microphones: **never used** (see the note at the top).

### 1.1 Pins and chips (from Waveshare's demo and schematic, 2026-12-09; check on the board)

Sources: demo repo github.com/waveshareteam/ESP32-S3-RLCD-4.2 (`examples/factory`), schematic
files.waveshare.com/wiki/ESP32-S3-RLCD-4.2/ESP32-S3-RLCD-4.2-schematic.pdf, wiki docs.waveshare.com/ESP32-S3-RLCD-4.2.

| Part | Pins / address | Notes |
|---|---|---|
| Display ST7305, SPI (write only) | SCK 11, MOSI 12, CS 40, DC 5, RST 41, TE 6 | Demo: SPI3, mode 0, 10 MHz. Reset high 50 ms, low 20 ms, high 50 ms. Init sequence in `firmware/src/display.rs`. Pixel order in `crates/desk-render/src/panel.rs` (portrait panel turned in software, 2 × 4 pixel blocks, 1 = white). |
| KEY / BOOT buttons | GPIO 18 / GPIO 0 | Active low, 10 kΩ pull-ups on the board. PWR is handled in hardware (no GPIO). |
| Clock chip PCF85063A | I2C 0x51, SDA 13, SCL 14, INT 15 | |
| Sensor SHTC3 | I2C 0x70 (same bus) | |
| Battery voltage | GPIO 4 (ADC1 ch 3), divider × 3 | Charger has no status pin. |
| USB-C | ESP32-S3's own USB (GPIO 19/20) | No USB-UART chip: USB-Serial-JTAG or USB-OTG. |
| Module | ESP32-S3-WROOM-1-N16R8 | 16 MB flash (QIO), 8 MB **octal** PSRAM, so GPIO 33-37 are taken. |
| Audio codec ES8311 (0x18), mic ADC ES7210 (0x40) | I2S: MCLK 16, BCLK 9, LRCK 45, DOUT 8; **mic data GPIO 10** | Never set up the ES7210, I2S input or GPIO 10. |
| Speaker amp NS4150B | enable GPIO 46 | Driven low at start so it stays silent. |
| TF card | CLK 38, CMD 21, D0 39 | Unused. |

Free: GPIO 7, 42, 47, 48 (and 1-3, 17 on the pin header).

---

## 2. Connection: USB and Wi-Fi

- The display connects to the PC over **USB or Wi-Fi**. No Bluetooth.
- While it is connected either way, it works exactly like the AcademyTyper we already built (and will refine later):
  word counting, upgrades, character select and everything else.
- **Wi-Fi setup:** plug the display into the PC once over USB and give it a network in the settings window (details
  in 6). After that the display can be unplugged and joins that network by itself.
- Wi-Fi also lets the display reach the internet by itself: time, calendar, weather and Spotify work even when the
  PC is off.

---

## 3. What the display shows

The views switch **automatically**, by priority:

| Priority | View | When |
|---|---|---|
| 1 | AcademyTyper | Typing on the connected PC, or a focus ritual running |
| 2 | Music | Music is playing (and no typing) |
| 3 | Clock or calendar (the idle view) | Otherwise; which one is set in the settings ("When nobody types", clock by default) |
| – | The other of the two | When picked with KEY |

- **The time is shown on every view**, not only on the clock.
- **Switching rule (decided, fixed, not configurable):** back to AcademyTyper as soon as the user starts typing; away
  from it **after 2 minutes without typing** (the same moment small mode fades out). A word-count rule was dropped
  because it flickers for slow writers.
- **During a focus ritual** the AcademyTyper scene with the countdown stays on, even in short typing pauses.

**Controls (decided):** the game (book, upgrades, character select and so on) is controlled on the PC only. There is
no menu on the board. **BOOT** (2026-12-22, after start-up a free button) asks the connected PC: a short press opens
the spellbook, a long press (0.7 s) starts a focus ritual; during a ritual it only shows "WÄHREND EINES RITUALS / NICHT
MÖGLICH" for 3 seconds (`FromBoard::Boot`). Without an app BOOT does nothing. A short press on **KEY switches between clock and calendar**; the automatic views take over
again at the next event (typing, music starting). The idle view goes to the board as its own message
(`ToBoard::IdleScreen`, 2026-12-11), so older app or firmware versions still read the settings; the board keeps it
(config format "SGr2", which reads the first format "SGr1") and shows it on its own when no app is there, also after
an app leaves.

The user's **characters appear on the idle screens** (drawn by the user, like all final art). For example, the
student asleep at night on the clock screen.

### 3.1 Clock

- Current time and date, taken from the internet so it is always exact (including daylight saving changes).
- **Room temperature and humidity** from the board's sensor.
- **Weather** for the user's location (set in settings).
- **Today's words and the daily goal**, so progress is visible at a glance even when idle.
- **Layout (decided): draft B**, "character beside the clock": greeting with the nickname across the top, the
  character large on the left half, and on the right the time, the date, weather, room climate and today's words
  with a progress bar.
- **The weather icon changes with the weather:** sun, partly cloudy, cloud, rain, thunderstorm, snow, fog; a moon
  instead of the sun at night. The icons are the set the user supplied, converted to the two colours.
- Clear icons for temperature and humidity, and a slightly larger battery icon. The icon next to "HEUTE" is the
  feather (T1).
- **Night** (sleeping character, moon instead of sun) follows the night times in the settings (default 21:00 to
  07:00).

### 3.2 Calendar

- **Left side:** the current month.
  - Each day also shows whether the writing goal was met.
  - The user can turn the goal markers off in settings.
- **Right side:** upcoming appointments, ordered by date.
- Connects to a calendar service: Google Calendar, Outlook or Apple, and anything else that offers a calendar link
  (ICS / webcal). Several calendars can be added (for example private and work) and are shown together.
- The display fetches appointments itself over Wi-Fi, so they stay up to date while the PC is off.
- **Layout (decided): draft K2**, "goal days filled in": month and year with the time across the top; the month on
  the left with goal days filled in solid, today framed and a "goal met" key; upcoming appointments on the right in
  the smaller font, grouped by day.

### 3.3 Music

- Turns on when music is playing, from either of two sources:
  - **The PC** (USB or Wi-Fi), via Windows' media controls: Spotify, browsers and most players.
  - **Spotify directly**, after a one-time Spotify sign-in: shows what's playing on any of the user's devices
    (phone included), with no PC needed.
  - When both report something, **music on the PC wins** over Spotify.
- Shows the song, the artist, the current time and the song length, and whether it is paused.
- **Layout (decided): draft M1**: the picture large at the top, a dark box below with the title, the artist, a
  thick progress line with a big round knob, the times and a play / pause sign. Titles that are too long scroll right
  and back (30 px/s, 1.5 s pauses).
- **Picture:** the album cover (nothing when the player gives none; a character with headphones was dropped on
  2026-12-08).
- **Album covers** get stronger contrast before dithering: the darkest 3 % go black, the brightest 3 % white, then a
  gentle S-curve, then error diffusion.
- **No music controls on the board.** It only shows what is playing.

### 3.4 AcademyTyper view and focus ritual

- **While writing: draft A3**: the room at 1x with a side panel; labels such as "HEUTE" and "NÄCHSTER RANG" in the
  small font; Crowns as a small crown sign with the number in Jersey 10.
- **When the student falls asleep** (a minute without typing, as in the app) the display switches to **draft A2**:
  zoomed in 2x with the rising z's, so a glance shows the writer has stopped. Two minutes without typing switch to
  the clock.
- **During a focus ritual** (decided 2026-12-09, drafts in `art/review/ritual.html`): only the writing student,
  three times as big and centred, and the time left below. No room, no word counts, KEY does nothing.
- **When the ritual is complete:** a circle spreads from the middle and inverts everything it passes (1.8 s), half a
  second later a second one uncovers the ritual's numbers: "RITUAL NR. 12 GESCHAFFT" with date and time, words,
  words per minute and Crowns, a record badge if it set one, the words in each minute as bars (the best minute
  marked), and nine details (keystrokes, corrections, best five minutes, longest flow, pauses, active writing,
  assignment, word length, room). They stay 10 seconds or until KEY. The board plays the shockwave itself once its
  firmware can; until then the PC sends it frame by frame (every 40 ms while it runs).
- **A new rank** (decided 2026-12-17, redrawn in 2D the same day, `crates/desk-render/src/rankup/`): when the
  typing on this PC reaches the next rank, the screen sinks into black and a mana circle draws itself in lines of
  light, each rank its own spell of a higher order in a scene of its own, longer and grander the higher the rank.
  The circles follow the Kreislehre ("Die Lehre der Manakreise", Fimblewood Academy): core seal and aspect rune in
  the middle, core ring, effect circles on the diagonals, the form layer with the discipline's figure and the form
  capsules, the storage rings (saw teeth from level 3, battlement band and inner frame from 6, pearl string from
  9), cartouches with the band runes in the innermost ring, and the boundary around it all, which makes the
  sketch inside a spell when it closes. The runes are the book's catalogue (`rankup/runes.rs`), the circle's
  layers `rankup/circle.rs`, the scenes `rankup/scenes.rs`, the pen (2D, with a view that moves, turns and zooms)
  `rankup/pen.rs`:
  - Mage: Conjuration, level 1 (empty window, ray). The front mark is drawn first as a guide; seal, ring,
    capsules, octagon and degree marks follow as a sketch, the boundary closes, all turns solid, the guide fades.
  - Logos mage: Divination, level 2 (light, sphere, reveal, concentration). An eye opens big in the dark; the
    view pulls back while a reading beam turns once round and the circle appears where it passes.
  - Foundation mage: Alteration, level 3 (earth, wall, change). The boundary is laid in five heavy arcs (the screen
    shakes), the saw teeth run round, the pentagon is struck in stroke by stroke, the walls slide in from the sides
    and the seal drops into the middle.
  - Spirit manifestation mage: Animation, level 4 (lightning, line, move, duration). The seal whirls itself into
    being, lightning strikes its window, capsules and effect circles fly in like spirits on spirals.
  - Spirit unification mage: Transformation, level 5 (water, touch, bind and heal). Two small circles draw
    themselves apart, drift together until they overlap, and rise as the linked circles of a main circle that grows
    out of where they met.
  - Microcosm mage: Wards, level 6 (ice, cube, protect, duration). A whole small circle draws itself; the view
    falls back and it turns out to sit in a supporting circle of a great one, which builds around it.
  - Oversoul mage: Illusionism, level 8 (air, column, deceive and weaken, ritual). Layer by layer descends from
    above, huge and with two false echoes, and settles; then the circle splits into illusions and joins again.
  - Pinnacle mage: Projection, level 9 (light, aura, banish and call, concentration). The seals of all ten
    disciplines circle in the dark; nine fade, Projection's comes to the middle and the greatest circle is built
    around it from the pearl string out while the view pulls back, as a sketch until its boundary closes.
  Then rays burst out (more for higher ranks) and the light fills the screen, and a card with a double border says
  "Neuer Rang:" / "New Rank:" and the rank's name in big Cinzel letters (`tools/desk-title-font.py`), one letter
  after the other, between two flourishes, with stars twinkling; from Foundation mage on with rosettes in the
  corners, more stars higher up, and a crown for the Pinnacle. The scenes play half again as slow as they are
  written (more time to see the circle), from about 6 seconds (Mage) to 24 (Pinnacle) to the card; the name comes
  letter by letter (140 ms each) and the card stays 20 seconds or until KEY. Ranks another PC's words bring don't
  play it. If a ritual's numbers are showing, it waits for them. The PC sends it frame by frame, like the
  shockwave; the settings preview no longer has a rank picker (2026-12-22).
- **The display starts with its rank** (decided 2026-12-17): from Logos mage on, whenever the display starts or
  connects to this PC (once the setup is done) it opens with the current rank's animation, and the card says
  "Dein Rang:" / "Your Rank:" for 8 seconds (or until KEY). The same display connecting again within 2 minutes
  (a dropped link, Wi-Fi giving way to the cable) does not count as a start. Not over a new rank's animation.
- Room, furniture (by upgrades), the live sky behind the window glass (sun and moon, clouds by day, stars by night,
  dithered dawn and dusk, the same pixels as the app's window at the same time), the character's writing
  animation, the z's and Lilian's snow are drawn by the display library (`crates/desk-render/src/scene.rs`,
  `sky.rs`, `ritual.rs`). Not drawn on the display yet: the rank aura, the principal in her office.

### 3.5 Nickname and profiles

- **During installation the user enters a nickname**, so the board can address them directly (for example a
  greeting on the clock screen).
- **One display per PC.**
- **The board keeps a separate progress per nickname.** A PC belongs to one nickname. When a friend plugs the board
  into their own PC, their words go to their own profile, never into the owner's.
- **Several PCs of the same person** (laptop and home PC) share one profile and so one progress.
- **Profile suggestion:** when the app is installed on another PC and the board already has profiles, the app
  suggests them directly ("Are you Alex? 12,345 words"), so the nickname doesn't have to be typed again. Choosing a
  profile joins it; "Someone else" creates a new profile. With several profiles on the board, all are listed.
  Built 2026-12-15: the app asks once per greeting (`ToBoard::GetProfiles`), the board answers with every profile
  and its words (`FromBoard::Profiles`). Firmware before that skips the question; the setup then asks for a nickname,
  and typing the same one as on the other PC joins its profile too.
- **Internally every profile has a hidden ID**, so two people who choose the same nickname never share progress.
- **Idle screens show the last signed-in user** (the profile of the PC that was connected last).
- A PC's profile can be changed in the settings.

### 3.6 Language, font and look

- **The display is German by default**; English can be picked in the settings. The existing PC app stays English for
  now; translating it comes later.
- **AcademyTyper itself stays English on the display too** (decided 2026-12-07): room names, assignment sizes,
  subjects and ranks appear exactly as in the app ("DORM ROOM", "ESSAY - CONJURATION", "MAGE"); only the display's
  own labels ("HEUTE", "AUFGABE", "RANG"), dates and greetings follow the display language.
- **The display font is Jersey 10** (free, OFL licence; file and licence in public/fonts). Readable and compact
  without looking extremely pixelated.
- Rules for every screen: text must always stay readable, so there is always at least one empty pixel row between
  lines (more where umlaut dots sit above a line), and text is centred in its space (for example the day numbers in
  the calendar).
- **Small font:** umlauts are drawn like V1 (full 5-row letter, dots two rows above it), and it writes **ß as SS**.
  The weekday letters and the calendar's day headings stay in the small font, which has a **rounder 8** so "8" can't
  be read as "B" (example D2).
- The app font keeps umlaut version V1 for the PC app (full-height letter, dots above with a one-row gap).
- **No inverted / dark theme on the display** at all (decided 2026-12-07): the light look (dark ink on the pale
  screen) reads clearly better.

### 3.7 Sounds

- **No sounds (decided 2026-12-08).** AcademyTyper helps with writing in a playful way, and a sound in the middle of a
  sentence would break the concentration it is meant to support. Events show on the screen only. (Drafts that were
  tried: synthesized chiptune, bell and magic sounds, and Kenney's "Music Jingles"; none fitted.)

---

## 4. Installing from the display

- When the display is connected to a PC, it brings its own software and installs it.
- Once installed, the app can be configured the same way as the AcademyTyper we already built.
- **Default window mode: Tray mode** (configurable). The app stays invisible unless set to small or full mode.
  - Reason: the PC counts words even while the display is not connected. When the display is connected again, it
    gets the correct progress automatically.

---

## 5. Settings

The display is configured on the PC, in the app's settings window, together with the app's own settings; the board
has no menu. The window is described in [DESIGN.md](DESIGN.md) §9 (profile, display, Wi-Fi, weather, calendars,
reset, and the preview). Still to add when its feature comes: Spotify sign-in.

---

## 6. Technical notes

Findings from the discussion, to check against once the boards arrive.

- **Wi-Fi is 2.4 GHz only.** The ESP32-S3 cannot join 5 GHz networks. Most home routers offer both bands, often under
  one name, which works fine; a 5 GHz-only network does not.
- **Wi-Fi setup in detail.** The user picks a network from the list the PC sees, types a name, or presses the button
  that takes over the network the PC is on (only on that button press, never automatically). Windows only hands out
  a saved Wi-Fi password to programs running as administrator, so otherwise the user types the password once. The
  PC never saves the password: one taken from the PC is read from Windows again when it goes to the display, a
  typed one stays in memory until the app closes (so the setup window asks for it when a board is plugged in). It
  goes to the display over USB and is stored there. It never goes through the
  internet. The display can remember several networks (home, a friend's place). Work or school networks that need a
  username / certificate (WPA2-Enterprise), or that block devices from talking to each other, may not work; the
  display then falls back to USB and its idle screens.
- **PC ↔ display over Wi-Fi** only works when both are on the same network. The app finds the display on the
  network by itself.
- **Speed:** Wi-Fi carries about 1 MB/s or more, so full AcademyTyper animations work wirelessly as well as over USB.
- **Self-install.** Windows will not run software from a USB device automatically (autorun has been blocked since
  Windows 7). The closest possible: the display shows up as a USB drive with the installer on it, the screen says
  "Open the drive and run Setup", and the user double-clicks once. After that the app takes over. The first install
  must be over USB (or via a download link / QR code on the screen). Making the board pretend to be a keyboard that
  types an install command is technically possible but **rejected**: it is how attack USB sticks work.
- **"Windows protected your PC" warning.** It comes from SmartScreen, which checks files marked as downloaded from
  the internet. A file started from the board's USB drive carries no such mark (the drive is FAT, which cannot store
  it), so the warning should not appear when installing from the board. To verify with a real board. Exception: PCs
  with Windows 11's Smart App Control switched on block unsigned programs from anywhere. Paid code signing is not
  planned. Since 2026-12-08 the repo is public and the app updates itself from its GitHub releases (README,
  "Updates"); the first install still comes from the board's drive or the installer file.
- **Without a PC** the display still needs power (a USB charger, or a battery). With Wi-Fi it gets the time,
  calendar, weather and Spotify itself.
- **Music from the PC** comes from Windows' media controls. They give the title, artist, album, position, length,
  playing / paused state, and usually the **album cover**, which is dithered to black and white (3.3).
- **Spotify directly** uses Spotify's Web API with a one-time sign-in. It needs a free Spotify developer app
  registration (a client ID), and Spotify's rules for small developer apps (user limits, possibly a Premium
  requirement) need checking.
- **Calendar services:** Google and Outlook both need a sign-in (OAuth) and an app registration; Apple uses an
  app-specific password. All three also offer a private calendar link (ICS), which is read-only and needs no
  sign-in. The simplest way to start, and easy for the display to fetch by itself.
  - Google: Settings → the calendar → "Secret address in iCal format" (private).
  - Outlook / Microsoft 365: Settings → Calendar → Shared calendars → "Publish a calendar" → ICS link. Work accounts
    may have publishing turned off by the company.
  - Apple iCloud: share the calendar as a "Public calendar" (webcal link). Anyone who has the link can read it, so it
    must be kept private.
  - Also works with Proton, Nextcloud, Fastmail and other services that offer an ICS link.
  - The links are fetched every 15 minutes. Read-only: the board never changes appointments.
- **Calendar setup in the app (decided):** private links with a **short text guide** per service (Google, Outlook,
  Apple, other) for finding the link. No sign-in with Google or Microsoft (that would need app registrations with
  both and shows an "unverified app" notice). The window is described in DESIGN.md §9.
- **Weather:** free services such as Open-Meteo need no account or key.
- **Time zones and daylight saving (must not be forgotten):**
  - The board gets its time zone from the PC's Windows time zone at setup and whenever a PC connects, stored with its
    daylight saving rules, so summer / winter time switches correctly even without a PC.
  - The internet time (NTP) is always UTC; the board converts it to local time itself.
  - Progress changes are stored with UTC time **and** the PC's time zone, so daily totals, streaks and the day
    rollover hour stay right when PCs in different time zones sync (for example a laptop on a trip).
  - Calendar appointments carry their own time zones (ICS / Google / Outlook) and are converted to the board's time.
  - Night (sleeping character, moon icon) follows the board's local time.
- **Idle screens are drawn on the display itself.** So the display's program is more than a "dumb screen": it needs
  fonts and layouts for the clock, calendar and music screens (see 10).

---

## 7. Still open



**Decided 2026-12-08 (phase 6, drafts in art/review/phase6.html):**
- **Status screens, layout A:** picture at the top (PixelLab icons at 2x), title in Jersey 10 at 2x, text centred
  below, the time top right once known. Six states: "HALLO!" (never set up, laptop with cable), "FAST GESCHAFFT"
  (plugged into a PC without the app: open the drive and run Setup, USB stick), "EINRICHTUNG" (setup running on the
  PC, **the user's own apprentice**), "VERBINDE ..." (joining Wi-Fi, **the owl carrying a letter**), "UPDATE" (rune circle with a progress bar,
  "do not unplug").
- **No Wi-Fi is not a screen of its own:** the idle screens keep running and show a crossed-out Wi-Fi sign top right.
- **Setup in the app, way 1:** a window of its own opens when a new board is plugged in, five steps, all but the
  first can be skipped: 1 language and profile ("Bist du Alex? 12.345 Wörter" or a new nickname), 2 Wi-Fi (take over
  this PC's network or pick one), 3 weather place, 4 calendars (the same list as in the settings: name, link, add,
  edit, delete), 5 done ("the app now starts in tray mode while the display is plugged in").

---

## 8. Feature checklist

Everything agreed so far, in a rough build order. Tick a box when it works on a real board. Items marked
*built on PC, waiting for the board* work in the PC app and its preview (or in the display library's tests) but have
not been tried on a board yet.

### 8.1 Board basics

- [x] Development tools on the PC: put a program on the board and read its logs over USB — 2026-12-10 (espflash;
      logs are text until the USB link runs, then `Log` packets)
- [x] Display driver: show a 400 × 300 black-and-white picture — 2026-12-10
- [ ] Screenshot command: the board sends what it shows to the PC (for testing without looking) — *built, answers;
      not yet compared with a real screen*
- [ ] KEY button: short and long press — *written, not yet tried on the board*
- [x] Real-time clock: read and set the time — 2026-12-10 (`firmware/src/clock.rs`, set from the app's Time, UTC)
- [x] Temperature and humidity sensor — 2026-12-10 (SHTC3, sent to the app every 30 s)
- [x] Store settings and Wi-Fi networks on the board — 2026-12-10 (`crates/desk-store`, `firmware/src/keep.rs`)
- [ ] Two program slots, so a failed update falls back to the old program — *partition table written, switching
      not yet*
- [ ] Status screens in layout A (see 7): hello, almost done (install from the drive), setup, connecting (owl),
      update; no Wi-Fi as a sign on the idle screens — *built on PC (`status()`, `Common.offline`, shown in the
      settings preview), waiting for the board*

### 8.2 Connection

- [x] USB: the app finds the board and sends it its data — 2026-12-10
- [ ] Send only what changed — *app side built: changed rows, settings when changed, progress since the last sync*
- [x] Wi-Fi setup over USB: pick or take over a network in the settings, password sent over the cable — 2026-12-10
      (the board stores it and joins it, see below)
- [x] Remember several Wi-Fi networks — up to 8, newest first
- [x] The app finds the board on the network — 2026-12-10 (UDP search, encrypted TCP link)
- [ ] Switch between USB and Wi-Fi on its own; reconnect after Wi-Fi drops or the PC wakes from sleep — *built
      (Wi-Fi while not on USB, USB takes over when plugged in, the app searches again every 2 s), not yet tried
      with a board on its own power*

### 8.3 PC app

- [ ] **Display language: German by default, English in the settings**, including dates (MO, 6. DEZ) and numbers
      (1.234, 21,4°) — *built on PC, waiting for the board*
- [ ] Later, separately: translate the existing PC app (stays English for now)
- [ ] Display font: Jersey 10 as a bitmap font (tools/desk-fonts.mjs writes `crates/desk-render/src/fonts.rs`),
      with its licence — *built on PC, waiting for the board*
- [ ] Umlauts and ß in the app's big pixel font: version V1 (full-height letter, dots above with a one-row gap) —
      *built on PC, waiting for the board*
- [ ] AcademyTyper view: A3 while writing (room at 1x with a side panel), A2 zoomed in once the student is asleep —
      *built on PC, waiting for the board*
- [ ] Preview that shows exactly what the board would show (works without a board) — *built on PC*
- [ ] Sovereign Gate settings in the settings window — *built on PC*
- [ ] Switching rule: AcademyTyper at the first keystroke, idle screens after 2 minutes without typing (not during a
      ritual) — *built on PC, waiting for the board*
- [ ] Send the board what the idle screens need: today's words, goal, goal days, ritual state, settings
- [ ] Starts in tray mode whenever a board is plugged in at start, whatever mode was used last (decided
      2026-12-08); without a board it starts in the mode it was left in — *built, waiting for the board*

### 8.4 Idle screens

Clock
- [x] Time and date from the internet, real-time clock as backup — 2026-12-10 (NTP every 6 h, clock chip)
- [ ] Time zone from the PC, with daylight saving switching correctly without a PC — *built on PC, waiting for the
      board*
- [x] Room temperature and humidity — 2026-12-10, also on the board's own clock
- [x] Weather for the location set in the settings — 2026-12-10, fetched by the board itself (Open-Meteo, HTTPS)
- [x] Today's words and the daily goal — 2026-12-10 (the board's own clock reads its stored progress)
- [x] Character on the screen (for example asleep at night) — 2026-12-10, sprites built into the firmware

Calendar
- [x] Month on the left, with goal markers (can be turned off) — 2026-12-10, also drawn by the board itself
- [x] Upcoming appointments on the right, by date — 2026-12-10
- [x] Private calendar link (ICS), fetched by the board itself — 2026-12-10 (HTTPS; Google, Outlook and, since
      2026-12-11, iCloud)
- [ ] Google, Outlook and Apple sign-in (after the ICS link works)

Music
- [ ] Music playing on the PC (Windows media controls) — *built on PC, waiting for the board*
- [ ] Spotify sign-in: music playing on any device, fetched by the board itself
- [ ] Title, artist, position, length, paused — *built on PC, waiting for the board*
- [ ] Picture: album cover dithered to black and white (*built on PC, waiting for the board*)

Focus ritual
- [ ] Focus screen while a ritual runs (only the student and the time left) — *built on PC, waiting for the board*
- [ ] Shockwave and the ritual's numbers when it is complete, KEY closes them — *built on PC (the PC sends the
      frames), the board playing it itself needs the firmware*
- [ ] New rank: a mana circle per rank (Kreislehre, level 1 to 9, a scene each), light and the "New Rank:" card, KEY closes it — *built on PC (the PC sends the
      frames)*
- [ ] Lilian's snow on every screen that shows her — *built on PC, waiting for the board*

Buttons
- [x] KEY short press: switch between clock and calendar (no menu on the board) — 2026-12-10, with and without the
      app
- [ ] BOOT: short press opens the spellbook, long press starts a ritual, "not possible" during a ritual — *built,
      not yet tried on the board*


Battery
- [x] Battery level in a corner — 2026-12-11: always shown (the user's choice: without a battery the pin reads a
      steady ~3.74 V, so a missing battery can't be told from a half-full one); while it charges the bars fill up
      one a second (the user picked this from four drafts)

Settings
- [ ] Reset the Sovereign Gate (forget Wi-Fi, calendars and profiles) from the settings, click twice (the button is built
      on PC and works once the board is linked)

### 8.5 Install and updates

- [ ] The board shows up as a USB drive with the AcademyTyper installer on it
- [ ] Test: no "Windows protected your PC" warning when installing from the board's drive
- [ ] Setup window in the app when a new board is plugged in (way 1, five steps, see 7) — *built on PC, opened from
      the settings, and by itself the first time a display this PC hasn't seen is plugged in; waiting for the board*
- [x] The app updates the board's program over USB or Wi-Fi — 2026-12-11. The firmware ships inside the app's
      update (GitHub releases, see README), so one "Install" button in the settings updates both

### 8.6 Progress stored on the board (part of the display update)

**Decided 2026-12-08 (instead of a list of changes, which would grow without end on the board's flash):** each
device keeps **its own counters** in the shared progress (`crates/progress`, `no_std`), and merging two copies
takes, per device, the higher count. Everything shared is a set that only grows (upgrade levels bought, finished
assignments, goal days) or a choice where the latest wins (current assignment, character, room). Merging in any
order or twice gives the same result, so offline PCs simply sync whenever they can.

- Per device and day: words, active writing time and that day's goal. Per device: lifetime words, key presses,
  Crowns earned by words (in thousandths, at the Quill level of the time), words toward each assignment, completed
  rituals.
- Crowns are worked out, not stored: earned by words + assignment payouts + rituals − upgrades. The same upgrade
  level bought on two offline PCs is one entry, so it is paid once. Different upgrades bought offline with too few
  Crowns together leave the balance below zero until it is earned back (shown as 0).
- An assignment's words are the sum over devices; whoever sees it complete (also after a merge) puts it on the shelf.
  Its grade comes from the assignment's id, so every PC rolls the same one.
- A day is a goal day when all devices' words together reach that day's goal (the lowest goal a device had that
  day). Offline days bring a streak back after the next sync; two PCs below the goal alone can make a goal day
  together.
- Days are the writer's local date (with the new-day hour), so they stay right across time zones.
- Size: about 10 bytes per device and writing day and 13 per finished assignment, roughly 20 KB per profile and
  year for heavy use; nothing grows per word. If it ever had to shrink, old days of all devices could be folded
  into one row.

- [x] Progress kept per device instead of one PC's totals (`crates/progress`, save version 2) — 2026-12-08
- [x] Merging copies without losing or doubling anything (tests in `crates/progress` and `game.rs`)
- [x] The same upgrade bought offline on two PCs counts once, and the Crowns are refunded
- [x] Move existing save files over without losing anything (version 1 saves convert on first start and are kept
      as `save.v1-backup.json`)
- [x] The board keeps the merged progress of every profile — 2026-12-10, up to 10 profiles, saved at most every
      10 minutes (flash wear)
- [ ] Every PC keeps a full copy, and can restore a new or reset board from it
- [x] A PC fetches the board's copy again every 30 s, so words other PCs of the profile write meanwhile arrive
      (until 2026-12-22 only once per link) — 2026-12-22, test `words_another_pc_writes_later_arrive_with_the_next_fetch`
- [ ] PCs send only what is new since the last sync (per device, the days changed since then) — *app side built
      (`Progress::changed_since`, big copies split into pieces with `Progress::into_pieces`); the board takes
      and merges them, not yet measured with a large real profile*
- [ ] Game rules stay in the PC app; the board only stores and merges

### 8.7 Art (placeholders first, final art by the user)

- [ ] Pixel font(s) sized for the display — *built on PC (Jersey 10 and the small font), waiting for the board*
- [ ] Icons: weather, temperature, humidity, feather, battery, play / pause (*built on PC, waiting for the board*);
      Wi-Fi still to draw
- [ ] Pictures for the status screens (PixelLab drafts chosen: laptop with cable, USB stick, the user's apprentice, owl with
      a letter, crossed-out Wi-Fi, rune circle)

---

## 9. Ideas

Accepted (now in the checklist): battery level,
reset from the settings (click twice), and **several PCs sharing one progress stored on the board** (8.6). "The
higher state wins" for the whole state would lose words when two PCs typed since the last sync and undo purchases,
so each device keeps its own counters and only those are compared (8.6).

Dropped (2026-12-08): sounds and the volume setting (3.7); idle characters (asleep, with headphones) and the music picture with the character.

Rejected: starting a ritual by holding KEY (KEY is for navigation; BOOT does it since 2026-12-22), appointment reminder banners (the calendar view
is enough), night mode and morning summary, study group, backup on the display, fresh-air hint, quiet meter
(microphones are forbidden), reset by holding KEY at power-on.

---

## 10. Build plan

Started 2026-12-06 with the user's OK. The boards are not here yet, so everything that can be built and checked
without them comes first.

**Architecture:** the board draws every screen itself from data; the PC sends data, not pictures. One shared Rust
library, `crates/desk-render` (`no_std`, needs only `alloc`, no dependencies), holds everything both sides need, so
the PC preview and the board firmware draw exactly the same pixels and read the same data:
- `screens.rs`: every screen (clock B, calendar K2, AcademyTyper A3 / A2, music M1, the status screens);
- fonts (`fonts.rs`, written by `tools/desk-fonts.mjs` from `art/fonts/glyphs.json` and `src/font.ts`), icons,
  German / English texts;
- `ics.rs`: calendar links (time zones, repeats, skipped and moved dates, all-day); `zone.rs`: time zones with their
  daylight saving rules; `date.rs`: dates and Unix time conversions;
- `rules.rs`: what the board decides by itself, also while the PC is off (which screen shows, when the student is
  asleep, when it is night); `dorm.rs`: the dorm's furniture table, which the app's windows get from the core too;
- `Frame`: one screen, stored packed the way the display takes it (1 bit per pixel, 15,000 bytes).

This keeps the PC app light: in tray mode it needs no web view. Tests: `cargo test` in `crates/desk-render`;
example images: `cargo run --example preview` writes PNGs to `target/desk-preview`.

| Phase | What | Needs a board |
|---|---|---|
| 1 | Shared display library: frame buffer, fonts (Jersey 10, app font with V1 umlauts, small font), icons, German / English texts, all screens, calendar links and time zones; PNG previews and tests | no |
| 2 | PC app: data for the screens (words, goal, goal days, nickname, language), weather (Open-Meteo), calendar links, music from Windows' media controls, switching rule, preview, settings | no |
| 3 | Progress kept per device so PCs and the board can merge it, moving existing saves over | no |
| 4 | Link to the board: USB message protocol, finding the board, Wi-Fi setup over USB, Wi-Fi link | partly |
| 5 | Board firmware: display driver, drawing with the shared library, clock chip, sensor, Wi-Fi, internet time, calendar / weather / Spotify, updates, USB drive with the installer | yes |
| 6 | Designs drafted with the user and built: status screens, setup window in the app (no sounds) | no |

### Progress

- **Phase 1 done** (checked in PNG previews and tests, not yet on a board): `crates/desk-render` draws all screens
  in German and English; calendar links were tested with a real Google calendar. The status screens are first
  drafts and still need the user's look.
- **Phase 2 done** (2026-12-07): the app's desk module (`src-tauri/src/desk`) gathers weather from Open-Meteo,
  calendar links, music from Windows' media controls and the PC's time zone, with downloads through Windows' WinHTTP.
  One background thread fetches weather and calendars (see DESIGN.md §9). The automatic view follows the switching
  rule. The preview and the display's settings live in the settings window; music on the PC is only followed while
  that window is open with the preview on. Not working until the board is linked (phase 4): "Send to the Sovereign Gate" and
  "Reset the Sovereign Gate".
- **Phase 3 done** (2026-12-08): progress is kept per device in `crates/progress` (8.6); the app's save is
  version 2, older saves convert on first start. Merging is built and tested; it is used once the board is linked.
- **Phase 6 done** (2026-12-08, see 7): status screens in layout A and the no-Wi-Fi sign built into
  `crates/desk-render` (previews in the settings and `cargo run --example preview`), the setup window in five steps
  built in the app, no sounds.
- **Prepared before the boards arrived** (2026-12-09):
  - Tools: espup (Xtensa Rust), espflash and esp-generate installed; `progress`, `desk-render` and `desk-link`
    build without the standard library.
  - Board facts from Waveshare's demo and schematic: 1.1.
  - `crates/desk-link`: the USB protocol (below), tested with a pretend board.
  - `crates/desk-render/src/panel.rs`: a Frame in the panel's pixel order, tested against Waveshare's formula.
  - `firmware/`: generated with esp-generate (esp-hal 1.2 then, 1.3 since first contact; Embassy), 165 KB of a 6 MB program slot.
    It turns the speaker amp off, starts the display with Waveshare's commands, shows the "hello" status screen,
    answers Hello / Ping, shows Frame / Rows, sends Screenshots, and reports the KEY button. Two program slots
    and a storage area are in `firmware/partitions.csv`. It runs on board 1 since 2026-12-10 (below).
- **USB protocol** (`crates/desk-link`): the board's own USB serial port (USB-Serial-JTAG, shows up as a COM port).
  Each message is one packet: `COBS(version, seq, postcard(message), CRC-32)` followed by a 0x00 byte, so a
  reader that starts mid-stream finds the next packet. PC → board: Hello, Frame, Rows (only the rows that
  changed), Time and time zone, Settings, Wifi, Pair (a secret for signing Wi-Fi packets later), Progress (merged
  on the board, so a copy with only what changed works too), GetProgress, Screenshot, Reset, Ping. Board → PC:
  Hello (board id from the chip's MAC address, firmware version, online, paired, battery), Ack, Refused, Key,
  Screenshot, Climate, Progress, Log. New messages go at the end; unknown ones are skipped.
- **Open for the first day with the boards:** does the USB serial port carry 15 KB frames quickly enough; the
  display's speed at 10 MHz; whether the board's USB drive (installer, 8.5) can live next to the serial port
  (both need the chip's one USB port: USB-Serial-JTAG and USB-OTG can't run at the same time, so the drive may
  need OTG with a serial function of our own).
- **App side of the USB link** (2026-12-09, phase 4, not yet tried with a board): `src-tauri/src/desk/serial.rs`
  finds COM ports with Espressif's USB id (VID 303A) through Windows' device list and opens them with RTS off (RTS
  resets the chip through its USB port) and DTR on. `link.rs` holds one conversation (greeting, changed rows,
  settings, hourly time, progress both ways, requests that wait for an answer, a restarted board gets everything
  again) and is tested against a pretend board in `link/tests.rs`, including today's firmware that refuses what it
  doesn't know yet (nothing is sent again and again). `board.rs` runs it in a background thread: the automatic view
  every 150 ms, settings every second, progress every 5 s, the setup window for a new board, KEY and room climate,
  "Send to the Sovereign Gate" and "Reset the Sovereign Gate" in the settings. With a display plugged in at start the app starts in
  the tray and keeps the saved mode.
- **While the app holds the display's COM port, espflash can't use it** (and the other way round): quit
  AcademyTyper before `cargo run --release` in `firmware/`.
- **First contact done** (2026-12-10, board 1): the firmware runs, the hello screen shows, the app finds the board
  over USB, opens the setup window and the screen follows the app. Waveshare's display commands and the pixel order
  in `panel.rs` are right on the real panel. Board 1's factory flash (all 16 MB) was saved before flashing, outside
  the repository; `espflash write-bin 0 <file>` puts it back.
  - **The firmware is on esp-hal 1.3** (esp-rtos 0.5, xtensa-lx-rt 0.24). With the esp toolchain's Rust 1.100,
    xtensa-lx-rt 0.23 (esp-hal 1.2) split `Reset` over several `global_asm!` items that the compiler placed out of
    order: the start code never reached `main`, and the bootloader's watchdog restarted the board every 9 s (Windows
    plays its USB sound each time). Check the disassembly of `Reset` if a toolchain update ever brings that back.
  - esp-println 0.18's `auto` mode reads the wrong register on the ESP32-S3 and prints to UART0 (GPIO 43, not
    reachable); the firmware uses its `jtag-serial` feature, so logs come over USB.
  - Opening the COM port resets the board (USB-Serial-JTAG), so a connecting app always starts with a fresh board;
    it says Hello again. Logs: open the port, read text up to the first COBS packet.
- **Kept on the board** (2026-12-10): `crates/desk-store` lays out the storage partition (config in two 16 KB
  slots, then one home of two 192 KB slots per profile; each save goes to the older slot, payload before header,
  so pulling the cable mid-save keeps the last good copy; tested against a pretend NOR flash).
  `firmware/src/keep.rs` saves settings and time zone 5 s after the last change, Wi-Fi and pairing at once,
  progress at most every 10 minutes. The board id is now random (kept until a reset) instead of the MAC address.
  Clock chip and climate sensor in `firmware/src/clock.rs`. Tried with the app: setup, Wi-Fi sent, all kept over
  a restart.
  - Opening the port restarts the board, so the app's own Hello is lost while it starts; the board's unsolicited
    Hello is what counts. Start-up text before it is cut off by a 0x00, and after start-up the log goes out as
    `Log` packets only (`firmware/src/logger.rs`): text between packet bytes made the app drop the Hello.
- **Sky in the room's window** (2026-12-10): `crates/desk-render/src/sky.rs` is `src/sky.ts` in Rust; the window
  is the room picture's see-through part, as in the app. The app passes the local time with seconds (clouds drift
  a pixel every 4 s, so the board gets a few changed rows then); in debug builds ACADEMYTYPER_DEBUG_TIME=HH:MM pins
  it, as for the windows. `jsmath.rs` is V8's Math.sin and Math.cos (fdlibm), because some times land on a half
  pixel (08:00, 16:00) or a threshold (06:00); checked against the app's code for every quarter minute of a day
  in three room windows, all identical.
- **Joins Wi-Fi** (2026-12-10, `firmware/src/wifi.rs`): scans, tries the stored networks in range newest first
  (the strongest access point of a name), joins again when the network drops, switches at once when the app sends
  a new one, leaves after a reset. DHCP host name "sovereign-gate". Once online it sends a new Hello with
  `online: true` (and again when it drops) and asks pool.ntp.org for the time every 6 hours; the clock chip is set
  from it. Tried on board 1: online about 10 s after start. 2.4 GHz only; WPA3-only networks not yet.
  - esp-radio for esp-hal 1.3 is not on crates.io yet, so `firmware/Cargo.toml` takes the whole esp-hal family
    from the commit that released esp-hal 1.3 (tag esp-rtos-v0.5.0) with `[patch.crates-io]`. Remove that once
    esp-radio is published for esp-hal 1.3.
- **Own clock screen** (2026-12-10, `firmware/src/idle.rs`): when no app drives the screen, the board draws the
  clock itself with desk-render's `clock()`: local time with daylight saving from the stored zone, greeting with
  the nickname, today's words and goal from the stored progress (writing day with the rollover hour, like the app),
  the character (asleep at night, Lilian's snow), room climate, the no-Wi-Fi sign. No weather yet. A board without
  settings or time shows the hello screen. The character sprites are turned into the board's pixel kinds by
  `firmware/build.rs` from `public/sprites/characters` at build time.
  - The app counts as gone after 30 s without a packet once it pings (the app now pings every 10 s,
    `Link::ping`), else after 3 minutes (app 0.9.0 and older only send when something changes). Screenshot
    requests don't count as the app being there.
- **Weather fetched by the board** (2026-12-10): `firmware/src/net.rs` downloads over HTTPS with `embedded-tls`
  (TLS 1.3, AES-128-GCM) and checks the server's certificate chain, its dates (against the board's time) and the
  host name. embedded-tls checks against one root per connection, so the board tries the root that fits the host
  first, then the others; the roots are DER files in `firmware/certs` (ISRG Root X1, GlobalSign Root CA, GTS Root
  R1, DigiCert Global Root G2 / G3, exported from Windows' root store; ISRG X2, GTS R4 and Apple Root G3 were not
  in it, the current chains don't need them). `crates/desk-net` (tested on the PC) splits links, builds the GET,
  reads HTTP answers (length, chunked, redirects) and the Open-Meteo answer. `firmware/src/weather.rs` fetches the
  weather for the place in the settings every 30 minutes while online (retry after 5 minutes; older than 3 hours
  is not shown). Tried on board 1: about 3.5 s per fetch. A rejected certificate is not yet tried on the board.
- **Calendar on the board** (2026-12-10, `firmware/src/calendar.rs`): the board fetches the calendar links from the
  settings every 15 minutes while online (retry after 5 minutes; a link that fails keeps its last good copy) and
  draws desk-render's `calendar()` with the shared ICS reader (21 days, 16 appointments, as the app) and the goal
  markers from its stored progress. KEY's short press switches clock and calendar while no app is there (the app
  still gets the press). The links are private, so the log names only the calendar. Downloads run one at a time
  (two TLS handshakes at once made servers reset the connection); answers up to 3 MB. Tried on board 1 with a Google
  calendar (111 KB, about 3 s).
- **iCloud and Outlook links** (2026-12-11): embedded-tls had three fixed limits that failed real certificates:
  only the first 3 host names were kept (Outlook's certificate has 20), a name over 64 characters failed the whole
  certificate, and a certificate with more than 12 extensions didn't decode (iCloud's has 14). `firmware/vendor/
  embedded-tls` is a copy with those limits lifted (vendor/README.md). iCloud also sends its intermediate twice
  (signed by DigiCert and by Apple); `net.rs`'s `Verifier` now tries every root against the chain and against
  shorter pieces of it, in one connection, and embedded-tls checks each. Checked on the PC with the same code:
  Open-Meteo, Google, Outlook and iCloud (p01-, p52-caldav) are trusted, Google's server under a wrong name is not.
- **The app over Wi-Fi** (2026-12-10):
  - Pairing over USB: an unpaired board gets a random 32-byte secret from the app (`Pair`); a board paired with
    another PC gives its secret to any app over USB (`GetSecret` / `Secret`, new at the end of the enums), so
    every PC that was plugged in once can reach it over Wi-Fi. The app keeps it in the save (`boardSecrets`).
    Wi-Fi networks, pairing and the secret travel over USB only; the board refuses them over Wi-Fi.
  - Finding: the app broadcasts `desk_link::discovery::ASK` to UDP 45170; a paired board answers with its id.
    The app only links to boards it has a secret for.
  - Link: TCP 45171, the same packets inside AES-128-GCM records (`desk_link::sealed`); keys per connection from
    the secret and both sides' random numbers, record counters against replay. Encrypted, not only signed, because
    the settings carry the private calendar links. A wrong secret ends the link at the first record.
  - The app links over Wi-Fi only while no display is on USB, and gives way to USB within 2 s once it is plugged
    in (not yet tried). With an app on USB, frames from a second app over Wi-Fi are acknowledged but not shown.
  - Board: `firmware/src/link.rs` (search answers, up to three app links at once since 2026-12-22, firmware 0.3.7:
    with only one, a second PC that started later never got through and its words never reached the board);
    packets reach the same handling as USB. Of several Wi-Fi apps the board shows the one typed at last (the app
    sends `ToBoard::Typing` every 2 s while its user types), else the first that sent a picture; USB still goes
    first. KEY and BOOT go only to the app on the screen.
    App: `src-tauri/src/desk/wifi_link.rs` (search, handshake, `Sealed` stream under the same `Link`).
  - Tried on board 1 with a debug copy of the app (ACADEMYTYPER_NO_USB_LINK=1 ignores the display on USB, debug
    builds only): paired over USB, then linked over Wi-Fi and drove the screen; a wrong secret was refused.
  - Found on the way: the network stack needs 8 sockets now; and PSRAM must be the first heap region, or TLS and
    link buffers fill internal RAM and the Wi-Fi driver can't take packets any more (the board went deaf after a
    download, then dropped off Wi-Fi).
- **Battery and start-up** (2026-12-11): `firmware/src/battery.rs` reads GPIO 4 (ADC1, curve calibration, 1:3
  divider, 16 readings) every 30 s; `desk_render::battery::percent` maps it on a lithium-ion curve (4.2 V full,
  3.3 V empty). Charging = a PC on the USB port (its start-of-frame counter, USB_SERIAL_JTAG FRAM_NUM, moves) or the
  voltage rose 25 mV within 5 minutes (a charger without data). The board tells the app with
  `FromBoard::Battery { percent, charging }` when either changes; `Common.charging` animates the bars. Not yet
  tried with a battery fitted. A set-up board that lost the time (no backup cell for the clock chip, power off)
  shows the connecting screen with its network instead of hello until a time server or the app answers.
  - **On a charger nobody reads USB** (2026-12-11): writes to the USB serial port waited for good once its buffer
    was full, so on a power supply the board froze on its start-up screen. It now writes to USB only while a PC is
    there (the frame counter, checked every second) and gives up after 500 ms. Tried: the board starts on a power
    supply and shows the clock.
- **Program updates from the app** (2026-12-11): the release workflow builds `firmware/dist/sovereign-gate.bin`
  (`espflash save-image`), the app's build.rs puts it into the app, and a board with an older firmware version
  (`desk_link::firmware`, read from the image's app description) gets it when it connects: `UpdateBegin` (size,
  SHA-256), 4 KB `UpdateChunk`s, `UpdateFinish`. `firmware/src/ota.rs` writes into the other program slot (each
  sector erased just before it is written), checks the SHA-256, switches and restarts; the update screen shows the
  progress, the settings show "Installing new firmware … 42 %". The new image starts on trial: it confirms itself
  after 60 s; after 3 starts without that (a panic now restarts the board, and a watchdog restarts it when the main
  loop stops for 20 s) it marks itself invalid and the old slot starts again. An unreadable slot choice (factory
  leftovers) is cleared before the first update. Tried on board 1 over USB: 0.2.0 → 0.2.1 (confirmed), then a
  0.2.2 that panics after 10 s → back to 0.2.1 after its failed starts. An image that fails before `main` can't
  roll itself back (the bootloader has no rollback); USB and espflash remain the way back.
- **Next:** the focus ritual and music on the board's own screens; measure 15 KB frames
  over USB and Wi-Fi.
