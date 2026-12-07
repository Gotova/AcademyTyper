# Art checklist

Everything the game loads as a picture: **46 files**. Tick a box when your own version is in the game.
They're ordered from easiest to hardest, so you can work top to bottom.

**Progress: 17 / 46** (all furniture, the dorm)

## How to work on a piece

1. Open its template from `art/hand/<folder>/<name>.aseprite` (listed with each item below).
2. Draw on the **art** layer. The **placeholder** layer underneath is the current art, faded, as a guide. It's a
   reference layer: you can't draw on it by accident and it's never exported. Click its eye icon to hide it,
   or change how faint it is in Layer → Properties.
3. Use only the two palette colours (already loaded in every template): ink `#33285a` and parchment `#eee0c2`.
   Leave everything that should show what's behind it transparent.
4. Save (`Ctrl+S`), then run this from the project folder:

   ```powershell
   npm run art:export
   ```

   It turns every template you've drawn on into the game's sprite files. Templates you haven't touched are
   skipped, so their placeholders stay. `npm run art:export -- inkwell` exports just one.
5. See it in the game with `npm run tauri dev` (restart it to pick up new art).

Animated pieces already have the right number of frames and the game's timing, so Aseprite's play button
(`Enter`) shows them at real speed. Turn on Onion Skin (`F3`) to see the previous frame while drawing the next.

If you lose a template or want a fresh one, delete it and run `npm run art:templates`. That only makes the
missing ones and never overwrites your work.

## Stage 1: Small dorm furniture

Any size works for furniture: the game stands each piece on its bottom edge. Placeholder sizes are given as a guide.
Furniture appears in the dorm as upgrades are bought (Enchanted Quill, Insight, Arcane Capacity).

- [x] **Inkwell**: 11 × 14. Quill level 1, on the desk. `furniture/inkwell`
- [x] **Hourglass**: 10 × 14. Quill 5, on the windowsill. `furniture/hourglass`
- [x] **Portrait**: 10 × 10. Insight 10, on the wall. `furniture/portrait`
- [x] **Candelabra**: 12 × 14. Quill 7. `furniture/candelabra`
- [x] **Owl**: 12 × 14. Insight 3, sits on the bookshelf. `furniture/owl`
- [x] **Cauldron**: 12 × 14. Capacity 4, on the floor. `furniture/cauldron`
- [x] **Parchment**: 14 × 14. Quill 3, in front of the desk. `furniture/parchment`
- [x] **Plant**: 14 × 14. Quill 5, on the windowsill. `furniture/plant`

## Stage 2: Bigger dorm furniture

- [x] **Lantern**: 16 × 29. Quill 10. `furniture/lantern`
- [x] **Rug**: 30 × 13. Capacity 1, on the floor. `furniture/rug`
- [x] **Star chart**: 22 × 28. Insight 7, on the wall. `furniture/starchart`
- [x] **Lectern**: 20 × 28. Capacity 3. `furniture/lectern`
- [x] **Crystal ball**: 22 × 27. Capacity 5. `furniture/crystalball`
- [x] **Globe**: 24 × 30. Capacity 2. `furniture/globe`
- [x] **Short bookshelf**: 28 × 24. Insight 1–4, the owl sits on top. `furniture/shelf_short`
- [x] **Tall bookshelf**: 42 × 43. Insight 5 and up, replaces the short one. `furniture/shelf_tall`

## Stage 3: The apprentice (starting character)

The character everyone sees first. Each frame is **96 × 64** and holds the character *and* the stool, desk and
candle, with the feet on the bottom row (the floor). Keep the desk in the same place in all three files so
switching between them doesn't jump. Don't draw sleeping "z"s: the game draws its own.

- [ ] **Idle**: 1 frame. `characters/apprentice_idle`
- [ ] **Sleeping**: 1 frame (more are fine). `characters/apprentice_sleeping`
- [ ] **Typing**: 8 frames, 125 ms each, looping. `characters/apprentice_typing`

## Stage 4: Rooms

Each room is **256 × 144**. The game shows the live sky through **every** transparent pixel, so fill walls, floor
and ceiling with parchment and leave only the **window glass** transparent. An easy way: draw the lines on
**art**, then add a layer underneath called **fill**. On it, select all (`Ctrl+A`), pick parchment and use
Edit → Fill. Then, on the **art** layer, click inside the window glass with the Magic Wand (`W`), switch back to
**fill** and press `Delete`. The dorm's file is set up this way.
The dorm comes first because it's the starting room. Its furniture positions are set in code, so if you move
the windowsill, desk or walls, tell me and I'll move the furniture to match.

- [x] **Dorm** (start). `locations/dorm`
- [ ] **Library** (3 rituals). `locations/library`
- [ ] **Alchemy lab** (10). `locations/alchemy`
- [ ] **Greenhouse** (20). `locations/greenhouse`
- [ ] **Astronomy tower** (35). `locations/tower`
- [ ] **Great hall** (50). `locations/hall`
- [ ] **Principal's office** (200). Her high-backed chair is part of this room, not her sprites. `locations/office`

## Stage 5: The campaign characters

The same three files as the apprentice, 96 × 64 per frame. Don't draw Lilian's snowflakes: the game draws them.

- **Aster** (Sorcery). `characters/aster_*`
  - [ ] idle
  - [ ] sleeping
  - [ ] typing (8 frames)
- **Lilian** (Conjuration). `characters/lilian_*`
  - [ ] idle
  - [ ] sleeping
  - [ ] typing (8 frames)
- **Oliv** (Evocation). `characters/oliv_*`
  - [ ] idle
  - [ ] sleeping
  - [ ] typing (8 frames)
- **Bela** (Alchemy). `characters/bela_*`
  - [ ] idle
  - [ ] sleeping
  - [ ] typing (8 frames)
- **Aman** (Transmutation). `characters/aman_*`
  - [ ] idle
  - [ ] sleeping
  - [ ] typing (8 frames)

## Stage 6: The principal

Frames are **56 × 56**, drawn **facing right**: the game mirrors her when she walks left. Feet (or the bottom of
the seated pose) on the bottom row. Her seated poses have no chair: she sits in the office's own.

- [ ] **Stand**: 1 frame. `characters/principal_stand`
- [ ] **Glare** (seated, looking up annoyed): 1 frame. `characters/principal_glare`
- [ ] **Read** (seated): 9 frames, 260 ms. Frame 1 is the still pose, frames 2–9 a page turn. `characters/principal_read`
- [ ] **Walk**: 8 frames, 125 ms, looping. `characters/principal_walk`
- [ ] **Tap** (foot tapping): 4 frames, 260 ms, looping. `characters/principal_tap`

## Drawn by code, not files

These have no image files yet. They're drawn by the game itself, so they're not on this list: rank auras,
ritual runes, the sky, the spellbook pages and icons, and the pixel font. If you'd like to hand-draw any of
them later, say so and I'll turn it into a file the game loads.
