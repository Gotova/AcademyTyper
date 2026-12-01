"""Cuts window glass out of an installed room so the live sky shows through it.

Every parchment pixel inside a window's core rectangle seeds a flood fill of parchment pixels,
kept inside the window's outer box, which become transparent. The positions are in WINDOWS.
Run from the repo root:  python tools/punch_windows.py
"""
from PIL import Image

# room id -> list of (outer box x0, y0, x1, y1, core box x0, y0, x1, y1), inclusive
WINDOWS = {
    "library": [((11, 34, 29, 95), (13, 42, 26, 90))],
    "office": [((10, 33, 35, 92), (14, 44, 31, 88))],
    "tower": [((12, 46, 48, 102), (20, 58, 40, 94))],
    "hall": [((14, 33, 34, 100), (18, 50, 30, 96)), ((72, 52, 77, 91), (74, 58, 76, 88)), ((120, 50, 137, 88), (123, 60, 134, 85))],
    "greenhouse": [((58, 50, 192, 110), (62, 55, 188, 105))],
}

PAPER_MIN_LUM = 0.5


def is_paper(px):
    r, g, b, a = px
    return a >= 128 and (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255 >= PAPER_MIN_LUM


def punch(path, windows):
    im = Image.open(path).convert("RGBA")
    p = im.load()
    for (ox0, oy0, ox1, oy1), (cx0, cy0, cx1, cy1) in windows:
        stack = [(x, y) for y in range(cy0, cy1 + 1) for x in range(cx0, cx1 + 1) if is_paper(p[x, y])]
        while stack:
            x, y = stack.pop()
            if not (ox0 <= x <= ox1 and oy0 <= y <= oy1) or not is_paper(p[x, y]):
                continue
            p[x, y] = (0, 0, 0, 0)
            stack += [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
    im.save(path)


if __name__ == "__main__":
    for room, wins in WINDOWS.items():
        punch(f"public/sprites/locations/{room}.png", wins)
        print(room, "ok")
