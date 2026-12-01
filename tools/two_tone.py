"""Shared helpers for turning PixelLab output into game sprites (see DESIGN.md 8.3)."""
from PIL import Image

INK = (0x33, 0x28, 0x5A, 255)
PAPER = (0xEE, 0xE0, 0xC2, 255)


def two_tone(im: Image.Image) -> Image.Image:
    """Maps every pixel to clear / ink / parchment, like the game's loader does."""
    im = im.convert("RGBA")
    out = Image.new("RGBA", im.size, (0, 0, 0, 0))
    src, dst = im.load(), out.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = src[x, y]
            if a < 128:
                continue
            lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255
            dst[x, y] = INK if lum < 0.5 else PAPER
    return out


def strip(frames: list[Image.Image]) -> Image.Image:
    """Joins equally sized frames into a horizontal animation strip."""
    w, h = frames[0].size
    out = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        out.paste(f, (i * w, 0))
    return out
