# AcademyTyper — Design Document

A small pixel-art desktop companion for Windows. A student of a magic academy sits at their desk on top of your
desktop; every word you type anywhere on your PC counts toward their assignments and long-term rise through the
ranks of magic. It is a **writing tool first**: the word counts it shows are always the real words you typed, never
changed by game mechanics.

Personal tool, shared with friends. Not sold. Windows only for now.

---

## 1. Core principles

1. **Words are sacred.** One typed word = one word in every counter. Upgrades, rituals and bonuses only affect
   Crowns (currency) and cosmetics, never word counts.
2. **Privacy.** Keystrokes are counted, never stored. No text, no key log, nothing leaves the PC.
3. **Light on resources.** Near-zero CPU when idle, minimal RAM, nothing running that isn't needed.
4. **Unobtrusive.** Stays out of the way: fades when idle, hides in fullscreen apps, never steals focus.

---

## 2. Tech stack

**Tauri 2**: Rust core plus a web frontend (TypeScript, Canvas 2D for the scene, HTML/CSS for menus).

| Part | Lives in | Notes |
|---|---|---|
| Keyboard input (Raw Input, `RIDEV_INPUTSINK`, hidden message-only window) | Rust, own thread | Counts only. Keys sent by software (no device) are ignored. Chosen over a global keyboard hook (`WH_KEYBOARD_LL`) because Windows Defender flagged the hook version. Raw Input registration is per process, so it replaces Tauri's own (only used for device events). |
| Word detection | Rust | See §4. Sends batched counts to the UI every ~150 ms. |
| Game rules | Rust (`game.rs`) | Tier word counts, capacity, upgrade levels, Crowns per word, mastery, ritual rules and rooms. The spellbook gets them through `get_game`; the TypeScript keeps no copies. |
| Save data | Rust | JSON in `%APPDATA%\AcademyTyper`, written every 30 s and on exit. |
| Tray icon and menu | Rust | Icon shows a progress ring and the tooltip shows today's count. |
| Fullscreen detection | Rust | Polls the foreground window every ~2 s. |
| Scene, UI, animations | Web view | Rendered only when something changes, scene anim at 8–12 fps. |

**Performance rules**
- No continuous 60 fps loop. Animation ticks at 8–12 fps and stops completely when the window is hidden.
- In **tray mode the web view is destroyed**, so only the small Rust process keeps running.
- The pixel art is drawn at native resolution and scaled by whole numbers (no smoothing).

**Measured** (release build, Nov 2026, 20-core PC):

| State | CPU | Private memory |
|---|---|---|
| Full mode, idle | ~0.4% of one core | ~86 MB (app 7 MB + WebView2 ~78 MB, 4 processes) |
| Full mode, sleep animation | ~1.7% of one core | ~85 MB |
| Tray mode | 0% | ~7 MB (WebView2 fully closed) |

WebView2 runs with GPU, network and storage helpers folded into fewer processes (see
`BROWSER_ARGS` in `modes.rs`), which roughly halved its memory (from ~146 MB).

**Window visibility rule:** never call Tauri's `show()`/`hide()` or `setIgnoreCursorEvents` on these
windows. They activate the window (stealing focus while the user types) or rewrite its style. Windows are
created visible and unfocused, and are then hidden and shown through `winutil`.

**Known limitations**
- Typing inside apps running as administrator isn't counted (Windows doesn't pass their keys to normal apps).
- Windows hands background keyboard Raw Input to only one app: while another program that also reads the keyboard
  in the background is running (it was seen with a second AcademyTyper), AcademyTyper may get no keys. Asking UI
  Automation where the focus is can also make browsers and Electron apps switch on their accessibility support,
  which costs them a little memory.
- The build is unsigned, so friends will see a SmartScreen warning ("More info" → "Run anyway").
- Antivirus tools can mistake it for a keylogger. Windows Defender flagged 0.5.0 (`Trojan:Win32/Bearfoos.A!ml`, a
  machine-learning guess). Since then the app reads the keyboard through Raw Input instead of a keyboard hook, no
  longer encrypts and stores the Wi-Fi password, and the exe carries copyright and description. Signing would be
  the lasting fix (SignPath for open source; Microsoft's service is not open to individuals in Germany).

---

## 3. Window modes

Cycle with the global hotkey `Ctrl+Alt+W` (fixed; the settings window shows it as a note) or pick a mode in the
tray menu.

### 3.1 Full mode
- Borderless, rounded, always-on-top window you can drag anywhere.
- Remembers its position, snaps to screen edges, and handles multiple monitors and high-DPI screens.
- Fixed scale: the 256 × 144 scene is drawn at 2×.
- Shows the scene (student at desk in the current location), the current assignment with its progress and today's
  words, and opens the menu.

### 3.2 Small mode
- A small pill: `1,234 / 2,000` (today's words / daily goal).
- **After 60 s without typing** the digits slowly transition into an animated `zZz`.
- **After 2 min without typing** it fades out completely.
- The next counted keystroke brings it straight back.
- Ignores the mouse while faded out, so it never blocks clicks.
- During a focus ritual it shows the **time left** instead of the words (and doesn't fade out), with tiny runes
  floating up on both sides. When the ritual is complete a small shockwave turns it back into the word counter.

### 3.3 Tray mode
- No window at all. A tray icon with a progress ring and a tooltip showing today's count.
- Left-click opens full mode. Right-click menu: Full mode · Small mode · Tray only · Pause counting · Settings… · Quit.

### 3.4 Fullscreen auto-hide
- When a fullscreen app or game is in the foreground: hide the window and **pause counting**.
- Setting: on (default) / off.

---

## 4. Word counting

- A **word** = 2 or more letter keys, ended by Space, Enter, Tab or punctuation.
- Only words typed **into a text field** count: edit boxes, documents, chat boxes, a web page's inputs. Keys in a
  game, on the desktop, in Explorer or on a web page outside a field don't. When a word starts, `focus.rs` checks
  once: the foreground app shows a Windows caret (classic edit boxes, Notepad++, consoles), or UI Automation says
  the focused element takes text (Edit, a writable document, anything offering text editing; never a read-only
  one, which is how browsers report a page outside a field). If it can't tell, the word counts. Checked by hand:
  WinForms text box (yes) and button (no), Notepad++, Edge input / contenteditable (yes) and plain page (no),
  Word (yes), Explorer (no). Apps that show neither sign (some Java or game-engine editors) won't count.
- Keys held down to auto-repeat don't count.
- Spam guard: words made of a single repeated letter (`aaaa`) don't count.
- Backspace doesn't subtract (for now).
- Nothing typed is stored, only counters (words per day, and one press total per physical key for the keyboard heatmap).

---

## 5. Progression

### 5.1 Ranks (long-term goals)
Based on **lifetime words**. The thresholds are a first proposal and can be tuned.

| # | Rank | Lifetime words | Flavour |
|---|---|---|---|
| 1 | Apprentice | 0 | Casts with ambient mana, has no mana of their own. |
| 2 | Mage | 20,000 | Internal mana pool. The first "real mage"; most never get past this. |
| 3 | Logos mage | 75,000 | Has absorbed fragments of the world's logos. Can modify spells but not create them. |
| 4 | Foundation mage | 200,000 | Fragments fused into a logos foundation. Generates own mana and uses unstructured magic within its theme. |
| 5 | Spirit manifestation mage | 400,000 | Foundation turned into an immortal spirit. Creates entirely new spells. |
| 6 | Spirit unification mage | 700,000 | Spirit, mind and body fused into one. |
| 7 | Microcosm mage | 1,100,000 | Holds an inner "little universe". |
| 8 | Oversoul mage | 1,600,000 | No obvious tells. Very mysterious. |
| 9 | Pinnacle mage | 2,500,000 | The peak most adepts chase without ever reaching. |

Rank shows visually as a **floor sigil** under the student's chair (`src/aura.ts`) that grows richer with each rank:
Apprentice none (no mana of their own) · Mage a dotted ring · Logos mage dotted ring with four runes · Foundation
mage solid ring · Spirit manifestation an inner dotted ring · Spirit unification the runes start turning slowly ·
Microcosm a small universe of stars circling outside. The sigil clears its own patch of floor (it would vanish into
the rug and boards otherwise) and only animates from Spirit unification on (4 frames a second).
**Oversoul** ("no obvious tells"): no sigil at all. Every 20 s the floor inside a ring dithers to negative over 2 s,
holds 2 s and fades back; between those turns nothing is drawn and the window sleeps. **Pinnacle**: the full sigil,
and seven stars around the student join up line by line into a constellation, hold, dissolve, and a new one begins
(about 11 s each).
The aura must never be distracting. It is always shown (since 2026-12-07 there is no switch for it). Hovering
the sigil names it.

### 5.2 Assignments
You pick an assignment (tier and subject) in the spellbook and fill it with real words. Finishing one pays Crowns
based on its grade, puts it on the shelf, and the student then waits for you to pick the next one. Words typed
meanwhile still count for the day, the rank and Crowns.

**UI (decided):** full mode has a switchable footer (click to flip between assignment and today). The spellbook is
**spellbook mode** (2026-12-22, design "Grimoire" picked from three drafts), a mode of its own beside full, small and
tray: a 640 x 400 window at 1x (finer pixels than the other modes), text in Jersey 10 with lowercase. It opens from
the book icon in full mode, a double click on small mode and BOOT on the Sovereign Gate; **Back** (or Escape) returns
to the mode it came from, and it is never saved as the mode. A ritual starting (from the book or with BOOT) closes it
too. The tray menu has a Spellbook entry, and a double click on the tray icon opens it. A single click on the
tray icon does nothing (2026-12-22): full mode and the others are picked in its menu (right click). An open book
fills the window: bookmarks along the top pick a **chapter**, links at the top of the left page pick a **page**
inside it (only when a chapter has more than one); hovered things explain themselves in the strip at the bottom:

| Section | Pages |
|---|---|
| Assignments | Pick · Shelf |
| Focus ritual | Ritual · Ritual log · Places |
| Stats | Overview · Calendar · Streaks · Keys |
| Upgrades | (one page) |
| Characters | (one page) |

Settings are not in the spellbook: they have their own window (§9), opened by the sliders button in the top bar.
The spellbook button is an open book (up to 9 px tall) without a button frame, left of the crown count, not among
the buttons on the right.

**Hover info:** everything in full mode has a label. While the mouse is over something (a button, a number, a
calendar day, a key, a piece of furniture, the apprentice, the window), the bottom strip shows what it is in the
pixel font instead of its tabs. Only clickable things get the hand cursor.

| Tier | Words | Needs |
|---|---|---|
| Lesson notes | 300 | — |
| Homework scroll | 1,000 | — |
| Essay | 3,000 | Arcane Capacity 1 |
| Spell treatise | 10,000 | Arcane Capacity 2 |
| Spellbook | 30,000 | Arcane Capacity 3 |
| Grimoire | 80,000 | Arcane Capacity 4 |
| Magnum opus | 200,000 | Arcane Capacity 5 |

### 5.3 Subjects
Ten subjects: Abjuration, Alchemy, Conjuration, Divination, Enchantment, Evocation, Illusion, Necromancy, Sorcery,
Transmutation.

- Every assignment has a subject. Finished assignments go on the **shelf**, grouped by subject (mastery collection).
- The active subject decides what you unlock: characters and decorations tied to that school (see §6).

### 5.4 Crowns (currency)
- Earned per counted word and as a payout for finishing assignments (scaled by grade).
- Spent on upgrades and room decorations.

### 5.5 Upgrades (affect Crowns and unlocks only, never words)
| Upgrade | Effect |
|---|---|
| Enchanted Quill | More Crowns per word. |
| Insight | Better assignment grades, so bigger payouts. |
| Arcane Capacity | Unlocks bigger assignment tiers. |

More upgrades may come later.

**Room furniture (decided):** the dorm starts nearly empty and each upgrade track furnishes its own part of it
(`crates/desk-render/src/dorm.rs` holds positions and levels, shared by the app and the Sovereign Gate):

| Level | Enchanted Quill | Insight | Arcane Capacity |
|---|---|---|---|
| 1 | inkwell on the desk | short bookshelf | rug |
| 2 | | | globe |
| 3 | book stack under the desk | owl on the shelf | lectern |
| 4 | | | cauldron |
| 5 | plant and hourglass on the sill | tall bookshelf replaces the short one | crystal ball |
| 7 | candelabra on the bed post | star chart | |
| 10 | wall lantern | portrait | |

### 5.6 Daily goal and streaks
- Daily goal set by the user (default 500 words).
- A day is a **goal day** once its words reach the goal at that time. Goal days are saved (`progress.goalDays`), so changing the goal later never rewrites history. With several PCs, all their words that day count together (SOVEREIGN_GATE.md 8.6).
- **Streak** = consecutive goal days ending today, or ending yesterday while today's goal isn't reached yet (so it doesn't look lost every morning). The best streak is shown too. Focus rituals don't affect the streak.
- The day rolls over at a configurable hour (default 04:00, so late-night writing still counts as "today").

### 5.7 Local stats
The spellbook's **Stats** chapter has four pages (links on the left page):
- **Overview** ("streak first"): left page the streak as a big number with the best streak, today against the goal ("240 TO GO" / "GOAL MET") with a bar, and this week as seven bars (solid = goal met, dithered = not), a dotted goal line and weekday letters (past days dimmed). Right page: this week (last 7 days), all time, best day, days written, speed today and overall.
- **Calendar:** all 12 months of a year on the left page like a wall calendar (4 x 3 small months, weeks start on Monday, arrows for other years back to the first day written). Each day is 7x7 pixels: solid = goal met, checkered = at least half the goal, a frame = some words, a dot = nothing. Click a month to see it on the right page: words, days written, goal days, best day, average per writing day, change against the month before. Hovering a day shows its date and words.
- **Streaks:** current and best streak, the six longest streaks with their dates, and how often the goal was met on each weekday (since the first day written; today only counts once its goal is met).
- **Keys:** a keyboard heatmap across both pages (ISO main block; labels come from the current Windows keyboard layout, so QWERTZ shows Ä, Ö, Ü and ß). Shading: solid >= 50% of the busiest key, dithered >= 20%, dots = some. Hover a key for its presses and share. Keys outside the drawn block (arrows, delete…) are summed as "other keys".
- **Speed** = words per minute of active writing: only gaps under 10 s between words count as time (active time per day), so breaks don't drag it down. Days from before time was measured don't count. Shown after one active minute.
- Every day ever written stays in the save (per device: words, active time, goal; see `crates/progress`); nothing is pruned. `get_stats` sends the whole history, all devices added up.
- **Key counts**: one total per physical key (scan code, +0x100 for extended keys), counted for the same presses as words (no auto-repeat, no shortcuts, not while paused). Only totals, never order, so no text can be rebuilt from them. All local.

---

## 6. Characters and unlocks

The starting character is a generic academy apprentice. The other characters are unlocked through subjects: finish
5 assignments of Essay tier or higher in their subject.

| Character | Subject | Look |
|---|---|---|
| Apprentice (starter) | — | Generic student in academy uniform. |
| Aster Lysander Vaelorian | Sorcery | Tall, slender Aasimar. Voluminous black curls, pale skin, sharp features. Long frock-coat uniform, one black glove, gold star chain at the hip, golden mana threads. |
| Lilian Vance | Conjuration | Petite Eladrin in her winter form, her standard one: very long, straight snow-white hair, pointed ears, a snowflake hair ornament. Blazer, pleated skirt, knee socks, lace-up boots, snowflakes drifting around her. (She has other seasonal forms; the reference picture shows her spring form.) |
| Oliv | Evocation | Copper-scaled Dragonborn with swept horns and a long tail. Fitted double-breasted uniform, silver blue-stone bracer, crackling with lightning. |
| Bela Gan'Kibbreda | Alchemy | Satyr with curly light-brown hair, curved horns, goat legs, round glasses. Alchemy bandolier full of vials, open book. |
| Aman Gan'Kibbreda | Transmutation | Changeling, usually horned and hooved like his brother. Always wears sunglasses, double-breasted uniform, red tie, rolled-up trousers. |

The other subjects (Abjuration, Divination, Enchantment, Illusion, Necromancy) unlock their own items: dorm
decorations themed after that subject.

Lilian's snowflakes are drawn by the game, not the sprites: a few inverted flakes fall steadily around her desk
on the clock, so they never jump back when her writing loop restarts.

The chosen character sits at the desk; pick one on the Characters page ("SIT AT THE DESK"). The choice is saved
and works in every room.

Only these characters and the principal (§7.2) come from the D&D campaign. No other campaign content is used.

---

## 7. Focus ritual

- Started **manually** from the Ritual page in the spellbook. Lasts **exactly 60 minutes** and can't be paused.
- **During the ritual** (decided 2026-12-09, a moment to focus): full mode shows only the writing student, twice
  as big and centred, and the time left. No room, no top bar, no footer; the spellbook can't be opened. The only
  control is a small X that appears while the pointer is over the window: "ABANDON THE RITUAL", a second click
  abandons it. Small mode shows the time left instead of the words. Tray mode shows nothing.
- After 5 min without typing, the ritual breaks and the bonus is lost (no warning on screen; the Ritual page says
  so).
- **When it is complete:** in full mode a circle spreads from the middle and inverts everything it passes (1.8 s),
  a short pause, then a second circle uncovers the ritual's numbers (the same on the Sovereign Gate, see
  SOVEREIGN_GATE.md 3.4). They stay 10 seconds; a click skips the shockwave, the next closes them. Small mode plays a
  small shockwave back to the word counter; tray mode shows nothing.
- **The numbers** (worked out in Rust, `game::RitualInfo`): words, words per minute, Crowns (its words' plus the
  bonus), a record if it beat every earlier ritual (words, then best minute, then longest flow; not for the first
  one), words in each minute as bars, keystrokes, corrections (backspace and delete, in percent of keystrokes),
  best five minutes, longest flow (the longest stretch without a break of 30 s or more), pauses (breaks of 30 s or
  more, and the longest), active writing time, words that went to an assignment, average word length, and the room.
  Keys and letters only count in text fields, like words.
- **Ritual log** (spellbook, Focus ritual section): every completed ritual, newest first, twelve per page; the
  selected one's main numbers and minutes on the right, "ALL NUMBERS" shows the full screen. Completed rituals are
  kept in the shared progress (`ritualLog` per device, so other PCs and the display have them too). Broken or
  abandoned rituals are not kept anywhere (no negativity). Rituals from before 2026-12-09 only count.
- A completed ritual gives bonus Crowns and counts toward location unlocks. It does **not** affect the streak.

### 7.1 Locations (unlocked by completed rituals)
| Location | Completed rituals |
|---|---|
| Dorm room (decoratable) | Start |
| Library | 3 |
| Alchemy lab | 10 |
| Greenhouse | 20 |
| Astronomy tower | 35 |
| Great hall | 50 |
| Principal's office | 200 |

You can switch locations freely once they're unlocked (Places page, "STUDY HERE"). The desk and the character
move along; each room sets where the desk stands. Decorations and upgrade furniture belong to the dorm room.
Window glass is cut out of each background, so every room shows the live sky like the dorm.

### 7.2 The principal (office only)
A stern woman with wild white hair, a high collar and a long dark dress, from the campaign. She has no name yet
and is not selectable. In her office she:
- reads in the high-backed chair beside her big desk (the chair is part of the office background; her seated
  sprites have no chair of their own), now and then turning a page. While she sits, the front of her desk is
  redrawn over her so it hides her legs,
- gets up after a while, paces between the fireplace and her desk, and sits down again,
- sometimes looks up when you type: seated she lowers her book and glares, standing she crosses her arms and taps
  a foot. At most one roll every 12 to 25 seconds while typing, 40% chance each.

Her sprites are 56 × 56 frames drawn facing right; the game mirrors them when she faces left (towards the
student). Files: `principal_read` (page-turn loop), `principal_glare`, `principal_stand`, `principal_walk` (8 frames), `principal_tap` (4 frames).

---

## 8. Art direction

### 8.1 Palette: two colours only
| Role | Hex |
|---|---|
| Parchment | `#eee0c2` |
| Ink | `#33285a` |

- **Always light:** parchment background, ink lines. Since 2026-12-07 there is no dark or automatic theme and no
  theme setting.
- Art is authored as **two-tone images** (dark = ink, light = parchment, transparent = see-through; see §8.3).
  The app recolours them at runtime, so the palette is a setting in code, never re-exported art.
- No third colour, not even for effects. Magic effects use the ink colour, inverted flashes and dithering.

### 8.2 Sizes
| Asset | Native size |
|---|---|
| Full-mode scene (room backgrounds) | 256 × 144 px |
| Character at desk (character + stool + desk + candle) | 96 × 64 px per frame, standing on the floor |
| Small props and decorations | 16 × 16 or 32 × 32 px |
| UI icons | 12 × 12 px |
| Small-mode pill | Rendered with the pixel font, no art needed |

### 8.3 File format
- PNG in any colours. Each pixel is read as one of three states:
  - **transparent** (alpha below 50%): shows what's behind
  - **dark** (luminance below 50%): ink
  - **light**: parchment, opaque, so it covers what's behind (a character's face hides the wall)
- Draw in the two palette colours to see exactly what the app will show.
- Animations are **horizontal strips** of equally wide frames (Aseprite: `File → Export Sprite Sheet`,
  layout "Horizontal Strip"). The frame width is fixed per asset type (96 px for characters at the desk).
- Files live in `public/sprites/<category>/<name>[_<state>].png`:
  - `characters/apprentice_idle.png` (1 frame), `apprentice_typing.png` (8 frames),
    `apprentice_sleeping.png` (1+ frames)
  - `locations/<id>.png` (256 × 144; window glass transparent): `dorm`, `library`, `alchemy`, `greenhouse`,
    `tower`, `hall`, `office`
  - `characters/<id>_idle|typing|sleeping.png` for `apprentice`, `aster`, `lilian`, `oliv`, `bela`, `aman`
- Replacing a file with your own art (same name, same frame size) is all that's needed to swap art. Missing
  files fall back to drawn placeholders.
- Hand-drawn art: every sprite has an Aseprite template in `art/hand/<category>/<name>.aseprite` (placeholder
  as a faded reference layer, frame count and timing preset), made by `npm run art:templates`.
  `npm run art:export` writes the drawn ones to `public/sprites/` (`tools/art.mjs`, no Aseprite needed).

### 8.4 Art list
`ART_CHECKLIST.md` lists every picture the game loads, with sizes, frame counts and progress. The rank aura, ritual
runes, sky, spellbook pages and icons and the pixel font are drawn by code, not loaded from files.

### 8.5 Placeholders (PixelLab)
The placeholder art was generated with PixelLab (web app in Nov 2026, API for the characters, rooms and the principal
in Dec 2026) and converted to two tones. The raw outputs are in `art/pixellab/`, the conversion scripts in `tools/`
(`two-tone.ps1`, `two_tone.py`, `install_characters.py`, `punch_windows.py`, `preview.ps1`). These are placeholders
only. The final art is hand-made.

---

## 9. Settings
The settings have their own window (since 2026-12-07; too much for the small pixel-art window), opened by the
**sliders** button in full mode's top bar (draft B2) or the tray's "Settings…". The whole window is in **Jersey 10**
(draft P) and follows the Sovereign Gate's language (German by default, English), unlike the rest of AcademyTyper.

- **Sovereign Gate preview** at the top, always on (2026-12-22: no switch and no view buttons): exactly what the
  board shows now. Music on the PC is followed while this window is open or a display is connected.
- **Layout "Register"** (redesign picked 2026-12-22 from three drafts): an ink rail on the left with a pixel icon
  per section (Reset and App at its foot) shows one section at a time; the preview and a short status (Gate
  connected?, profile, firmware) stay on top. Choices that belong together are joined into one bar, numbers use
  − value + steppers. The window opens at 1000 × 800. The setup window keeps the single column.
- Every section ends with a red **Reset** row ("Reset this section to its defaults"). Resets and
  deletes share one "click twice" rule: the first click arms the button for 4 s and says so, a second click does it.
- Each section redraws on its own, so nothing typed in another section is lost.

Sections:
- **Writing:** daily goal · new day starts at · counting on/paused · fullscreen apps · start with Windows (off by
  default). The hotkey (Ctrl+Alt+W, fixed) is shown as a note.
- **Profile:** the nickname the display greets with, and the profiles on the display (each keeps its own progress
  there, see SOVEREIGN_GATE.md 3.5): a click picks this PC's, "+ New profile" adds one. The list is this PC's and
  the plugged-in display's together. Every profile but this PC's own has a bin (click twice): it leaves this
  PC's list and, with its progress, the display (2026-12-22, `ToBoard::DeleteProfile`). A PC still using that
  nickname would bring it back with its next sync.
- **Sovereign Gate:** language (Deutsch / English) · night times (default 21:00 to 07:00: sleeping
  character, moon instead of sun) · goal markers in the calendar.
- **Wi-Fi:** a dropdown of nearby networks scanned by the PC (5 GHz-only networks are greyed out: the display can't
  use them), "Other network" to type a name, a password field, and a button that takes over this PC's network
  **only when pressed**, never automatically. "Send to the Sovereign Gate" (enabled while a display is plugged in) sends the
  network and its password over the USB cable, never over Wi-Fi; the row says whether the display is connected and
  on Wi-Fi.
- **Weather:** search for the place (Open-Meteo). Weather errors show under this section.
- **Calendars:** pick the service (Google, Outlook, Apple, other) for a short text guide to finding its private
  link; below it a name field, a link field and **Add**. Added calendars are listed with their name (and the link's
  host as a hint), each with **Edit** (rename) and a red bin to delete it (click twice). A calendar without a name
  gets "Kalender N" / "Calendar N". A link's error shows under its calendar. No sign-in with Google or Microsoft.
- **Reset the Sovereign Gate:** forgets Wi-Fi, calendars and profiles on the display (click twice); says so when no display
  is plugged in.
- **App** (no reset button): the installed version and **Check for updates**. When GitHub has a newer release it
  says "0.2.0 is out" with **Install**: the app downloads it, checks its signature, saves, and the installer closes
  the app, installs over it and starts it again. The app never looks by itself (decided 2026-12-08).
- **Setup window** for a Sovereign Gate ("setup" window, the same page as the settings): five steps, all but the first
  can be skipped: language and profile, Wi-Fi, weather place, calendars (the settings' list), done. A PC without a
  nickname sees the display's profiles first, one row each ("Bist du Alex?", "12,345 Wörter", **Das bin ich**), and
  **Jemand anderes** for a new nickname; without any (or with older firmware) the usual profile section. No reset buttons;
  back / skip / next at the bottom, "Let's go" closes it. Opened by "Start setup" in the Sovereign Gate section, and
  by itself the first time a display this PC hasn't seen is plugged in (also after it was reset).
- **Update window** (src/update.ts, 128 × 88 pixels at 2x, always on top): while the update downloads it shows the
  rune circle (`public/sprites/ui/rune.png`, PixelLab) with a light sweeping round it (a 60° wedge drawn inverted,
  30° per step), "UPDATING", a progress bar and "DOWNLOADING 45%" / "INSTALLING". The installer itself runs silently
  (no Setup window); for 2–4 s nothing shows, then the app starts again and the window says "UPDATED, VERSION x"
  for 2.5 s. It also says so after an update installed by hand.

Weather and calendars are fetched by one background thread: every 30 s it checks what is due (weather every 30 min,
calendars every 15 min), and it fetches right away after a settings change.

**The Sovereign Gate over USB** (`src-tauri/src/desk/board.rs`, `link.rs`, `serial.rs`; protocol in
`crates/desk-link`): a background thread looks every 2 s for a COM port with Espressif's USB id (no other serial
device is ever opened), greets the board and then keeps it up to date: it draws the automatic view every 150 ms and
sends only the rows that changed, the settings when they change, the time hourly, and the progress of this PC's
nickname every 5 s (first the board's copy comes over and is merged, words from other PCs; then only what the board
lacks goes back, in pieces when it is a lot). KEY on the board switches clock and calendar until the automatic view
moves on; the board's room climate shows on the clock. With a display plugged in at start the app starts in the tray
without changing the saved mode.

**In the save file** the app settings are in `settings`, the Sovereign Gate's in `desk` (each calendar as
`{name, url}`), the Wi-Fi in `wifi` and the displays already set up in `knownBoards`. The Wi-Fi password is never
saved: `wifi` holds the name and `fromPc` (the password is this PC's own, read from Windows again when it goes to
the display); a typed password stays in memory until the app closes. It is never sent to any window. Older saves (with the display settings inside `settings`, calendars as plain links) are converted
when loaded.

There is no theme section: the app is always light (§8.1) and the rank aura is always on (§5.1). The app filter was
dropped: words count in any app, as long as they go into a text field (§4). Window mode lives in the top bar and the tray.

---

## 10. Build order
Built in this order: skeleton and window modes, word counting, small mode, scene, progression, focus ritual, daily
goal and stats, characters and rooms, installer. Still open: decorations for the other subjects (§6).
