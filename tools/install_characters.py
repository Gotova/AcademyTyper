"""Builds the desk sprites of the unlockable characters and the principal from the picked
PixelLab outputs in art/pixellab (see DESIGN.md 8.5). Run from the repo root:
    python tools/install_characters.py
"""
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from two_tone import PAPER, strip, two_tone  # noqa: E402

ART = Path("art/pixellab")
OUT = Path("public/sprites/characters")

# Sleeping poses whose generator drew its own "z z" (the game animates its own).
DRAWN_ZS = {"oliv", "bela", "aman"}
# Generated snowflakes are stripped (the game draws Lilian's snow itself, falling smoothly).
NO_FLAKES = {"lilian"}
# Writing loops that only take some boxes (x0, y0, x1, y1, inclusive) from the animation; the
# rest of every frame is the still pose, so a face the generator redraws never changes.
# "body" boxes move with the figure: the generator lets it drift a few pixels, so each frame is
# lined up on the face first. "desk" boxes (the candle) are taken as they are.
HAND_ONLY = {"lilian": {"face": (34, 6, 56, 29), "body": [(50, 20, 66, 35)], "desk": [(70, 18, 80, 32)]}}
# Hand-picked frame order for a writing loop (0 = the still pose, n = generated frame n).
FRAME_ORDER: dict[str, list[int]] = {}
# Sleeping pose folder when it isn't <name>_sleep.
SLEEP = {"lilian": "lilian_sleep7_a"}
# Writing animation per character: the job folder (frame 0 is the input, 1-8 the motion).
TYPING = {"aster": "aster_type_v3", "lilian": "lilian7_type_v2", "oliv": "oliv_type", "bela": "bela_type2", "aman": "aman_type"}


def load(path: Path) -> Image.Image:
    return fill_holes(two_tone(Image.open(path)))


def drop_specks(im: Image.Image, max_size: int = 14) -> Image.Image:
    """Removes small loose shapes (drawn z's, stray pixels) that don't touch the body."""
    im = im.copy()
    p = im.load()
    seen = set()
    for y in range(im.height):
        for x in range(im.width):
            if (x, y) in seen or p[x, y][3] == 0:
                continue
            blob, stack = [], [(x, y)]
            seen.add((x, y))
            while stack:
                cx, cy = stack.pop()
                blob.append((cx, cy))
                for dx in (-1, 0, 1):
                    for dy in (-1, 0, 1):
                        nx, ny = cx + dx, cy + dy
                        if 0 <= nx < im.width and 0 <= ny < im.height and (nx, ny) not in seen and p[nx, ny][3]:
                            seen.add((nx, ny))
                            stack.append((nx, ny))
            if len(blob) <= max_size:
                for bx, by in blob:
                    p[bx, by] = (0, 0, 0, 0)
    return im


def fill_holes(im: Image.Image) -> Image.Image:
    """Makes see-through pixels enclosed by the figure parchment, so the room never shows
    through gaps inside a character (only clear areas connected to the edge stay clear)."""
    im = im.copy()
    p = im.load()
    w, h = im.size
    outside = set()
    stack = [(x, y) for x in range(w) for y in (0, h - 1)] + [(x, y) for y in range(h) for x in (0, w - 1)]
    while stack:
        x, y = stack.pop()
        if (x, y) in outside or not (0 <= x < w and 0 <= y < h) or p[x, y][3]:
            continue
        outside.add((x, y))
        stack += [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
    for y in range(h):
        for x in range(w):
            if not p[x, y][3] and (x, y) not in outside:
                p[x, y] = PAPER
    return im


def paste_region(base: Image.Image, src: Image.Image, box: tuple[int, int, int, int]) -> Image.Image:
    """`base` with the box (inclusive corners) copied from `src`."""
    out = base.copy()
    x0, y0, x1, y1 = box
    out.paste(src.crop((x0, y0, x1 + 1, y1 + 1)), (x0, y0))
    return out


def hand_only(still: Image.Image, frame: Image.Image, spec: dict) -> Image.Image:
    """`still` with the spec's boxes taken from `frame` (see HAND_ONLY)."""
    sp, fp = still.load(), frame.load()
    x0, y0, x1, y1 = spec["face"]
    shifts = [(dx, dy) for dx in range(-3, 4) for dy in range(-3, 4)]
    dx, dy = min(shifts, key=lambda d: sum(
        sp[x, y] != fp[x + d[0], y + d[1]] for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)))
    out = still.copy()
    for bx0, by0, bx1, by1 in spec["body"]:
        out.paste(frame.crop((bx0 + dx, by0 + dy, bx1 + dx + 1, by1 + dy + 1)), (bx0, by0))
    for box in spec["desk"]:
        out = paste_region(out, frame, box)
    return out


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    chars = ART / "chars"
    for name, typing in TYPING.items():
        specks = 24 if name in NO_FLAKES else 4
        idle = load(chars / f"{name}_base.png")
        (drop_specks(idle, specks) if name in NO_FLAKES else idle).save(OUT / f"{name}_idle.png")
        frames = [drop_specks(load(chars / typing / f"{i}.png"), specks) for i in range(1, 9)]
        if name in HAND_ONLY:
            still = drop_specks(idle, specks)
            frames = [still] + [hand_only(still, f, HAND_ONLY[name]) for f in frames]
            frames = [frames[i] for i in FRAME_ORDER.get(name, range(1, 9))]
        strip(frames).save(OUT / f"{name}_typing.png")
        sleep = load(chars / SLEEP.get(name, f"{name}_sleep") / "0.png")
        if name in DRAWN_ZS or name in NO_FLAKES:
            sleep = drop_specks(sleep)
        sleep.save(OUT / f"{name}_sleeping.png")
        print(name, "ok")

    pr = ART / "principal"
    if (pr / "base.png").exists():
        load(pr / "base.png").save(OUT / "principal_stand.png")
        strip([load(pr / "walk" / f"{i}.png") for i in range(1, 9)]).save(OUT / "principal_walk.png")
        # Arms crossed, tapping a foot: the clean frames of the generated loop.
        strip([drop_specks(load(pr / "tap" / f"{i}.png"), 4) for i in (0, 3, 0, 3)]).save(OUT / "principal_tap.png")
        print("principal ok")
    # Seated poses without a chair: she sits in the office's own chair.
    strip([drop_specks(load(pr / "read_nochair" / f"{i}.png"), 4) for i in range(0, 9)]).save(OUT / "principal_read.png")
    load(pr / "glare_nochair" / "0.png").save(OUT / "principal_glare.png")


if __name__ == "__main__":
    main()
