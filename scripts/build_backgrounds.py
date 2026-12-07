#!/usr/bin/env python3
"""Turn the painted battle backgrounds into pixel-art room backdrops.

The source images are smooth 640x480 illustrations; the game draws chunky
pixel sprites.  Dropping the paintings in raw would leave the two styles
fighting for attention, so every sheet goes through three steps:

1. 3x downscale with a box filter, then nearest-neighbour back up.  That
   lands the art on a 3x3 pixel grid, which matches the size of the actor
   sprites without turning the background into mush.
2. A colour grade that pushes the image toward the game's neon palette:
   saturation up, shadows tinted blue-violet, highlights cooled.
3. A vertical value ramp.  The lower third carries the floor the player
   stands on, so it is darkened to keep actors readable against it, while
   the sky keeps its glow.

Usage:
    python scripts/build_backgrounds.py [source_dir] [out_dir]
"""

from __future__ import annotations

import pathlib
import sys

from PIL import Image, ImageEnhance

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_SRC = pathlib.Path(
    r"C:\Users\Administrator\Doubao\chats\2026-12-07\new-chat"
    r"\霓虹裂隙V2素材集\精灵图\背景BG"
)
DEFAULT_OUT = ROOT / "assets/backgrounds"
SHEETS = 7
PIXEL = 3

# Per-sheet grading.  `dim` darkens the whole sheet, `floor` is how hard the
# lower band is pushed down, and `tint` is a colour mixed into the shadows so
# each room keeps its own hue instead of all drifting to the same blue.
#
# The graveyard starts out as a pale, foggy scene: without a heavy dim the
# light-coloured monsters disappear into it.
GRADE = [
    dict(dim=0.94, floor=0.36, tint=(26, 18, 52)),   # BG-001 neon street
    dict(dim=1.00, floor=0.40, tint=(20, 34, 30)),   # BG-002 collapsing lattice
    dict(dim=0.92, floor=0.34, tint=(40, 16, 20)),   # BG-003 magma altar
    dict(dim=0.62, floor=0.52, tint=(30, 24, 58)),   # BG-004 graveyard
    dict(dim=0.86, floor=0.38, tint=(22, 28, 46)),   # BG-005 storm docks
    dict(dim=0.80, floor=0.42, tint=(34, 20, 56)),   # BG-006 vortex hall
    dict(dim=0.88, floor=0.40, tint=(18, 30, 38)),   # BG-007 abandoned platform
]


def pixelate(image: Image.Image, factor: int) -> Image.Image:
    """Downscale by `factor` with a box filter, then blow it back up hard."""
    width, height = image.size
    small = image.resize((width // factor, height // factor), Image.BOX)
    return small.resize((width, height), Image.NEAREST)


def grade(image: Image.Image, settings: dict) -> Image.Image:
    """Push the painting toward the game's neon palette."""
    image = ImageEnhance.Color(image).enhance(1.28)
    image = ImageEnhance.Contrast(image).enhance(1.14)
    dim = settings["dim"]
    floor_strength = settings["floor"]
    tr, tg, tb = settings["tint"]
    pixels = image.load()
    width, height = image.size
    for y in range(height):
        # Floor band: the player walks here, so it is pushed down in value.
        floor_mix = 0.0
        if y > height * 0.58:
            floor_mix = min(1.0, (y - height * 0.58) / (height * 0.42))
        for x in range(width):
            r, g, b = pixels[x, y]
            lum = (r * 0.299 + g * 0.587 + b * 0.114) / 255.0
            # Shadows drift toward the room's own hue; highlights cool down a
            # touch so neon reads as light rather than paint.
            if lum < 0.45:
                lift = (0.45 - lum) * 0.62
                r += (tr - r) * lift
                g += (tg - g) * lift
                b += (tb - b) * lift
            else:
                cool = (lum - 0.45) * 0.18
                r -= 16 * cool
                g -= 8 * cool
                b += 12 * cool
            if floor_mix > 0.0:
                # Darken the floor, but keep a little of the picture's own
                # colour so wet asphalt still reads as wet.
                k = 1.0 - floor_strength * floor_mix
                r *= k
                g *= k
                b *= k
                b += 14 * floor_mix
            r *= dim
            g *= dim
            b *= dim
            pixels[x, y] = (int(max(0, min(255, r))), int(max(0, min(255, g))), int(max(0, min(255, b))))
    return image


def build(src: pathlib.Path, out: pathlib.Path) -> list[pathlib.Path]:
    out.mkdir(parents=True, exist_ok=True)
    written: list[pathlib.Path] = []
    for index in range(SHEETS):
        source = src / f"BG-{index + 1:03d}.png"
        if not source.exists():
            print(f"missing: {source}", file=sys.stderr)
            continue
        image = Image.open(source).convert("RGB")
        if image.size != (640, 480):
            image = image.resize((640, 480), Image.LANCZOS)
        image = pixelate(image, PIXEL)
        image = grade(image, GRADE[index % len(GRADE)])
        target = out / f"bg_{index + 1:02d}.png"
        image.save(target, optimize=True)
        written.append(target)
        print(f"{source.name} -> {target.name}")
    return written


def review(written: list[pathlib.Path], out: pathlib.Path) -> None:
    """One contact sheet, so all seven rooms can be judged side by side."""
    if not written:
        return
    thumbs = []
    for path in written:
        image = Image.open(path).convert("RGB").resize((320, 240), Image.BOX)
        thumbs.append(image)
    sheet = Image.new("RGB", (320 * 2, 240 * 4), (8, 8, 14))
    for index, thumb in enumerate(thumbs):
        sheet.paste(thumb, ((index % 2) * 320, (index // 2) * 240))
    sheet.save(out.parent.parent / ".preview" / "backgrounds_sheet.png")


def main() -> int:
    src = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_SRC
    out = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_OUT
    written = build(src, out)
    review(written, out)
    print(f"{len(written)} backgrounds -> {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
