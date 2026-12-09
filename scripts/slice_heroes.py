"""Slice the seven supplied character sheets into uniform, registered frames.

The sheets are 640x480 sheets of 18 frames each, laid out as bands of sprites
(idle / move / attack / hit / skill).  The bands are found from the alpha
profile rather than assumed, because one sheet packs its last two actions into
a single six-cell row.

Registration matters more than cropping: several frames carry muzzle flashes
and ground auras that push the bounding box far to one side.  Cropping on the
bbox would make the character slide around, so every frame is aligned on the
*feet* - the median x of the bottom rows, and the lowest body pixel inside a
narrow column around that x, ignoring wide effects.
"""

from __future__ import annotations

import glob
from pathlib import Path

from PIL import Image, ImageOps

SRC_DIR = Path(r"C:\Users\Administrator\Desktop\主角角色精灵_7名")
ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

FRAME_W = 224
FRAME_H = 128
ANCHOR = 120.0          # feet line inside the frame
CENTER = 112.0

TRACKS = [("idle", 4, 7.0), ("run", 4, 14.0), ("attack", 4, 16.0),
          ("hit", 2, 10.0), ("skill", 4, 10.0)]

# Frames the generator laid out mirrored.  Every hero sheet is authored facing
# right and the game flips it on `facing`, so a frame drawn facing left reads as
# the hero running or shooting backwards.  CH-005 (紫萝) had two: the movement
# band, frames 4-7, and the second attack pose, frame 9.  They are mirrored back
# onto the shared convention; nothing else about the character changes.
MIRROR_FRAMES = {5: (4, 5, 6, 7, 9)}


def bands(alpha: Image.Image) -> list[tuple[int, int]]:
    w, h = alpha.size
    px = alpha.load()
    rows = [0] * h
    for y in range(h):
        n = 0
        for x in range(w):
            if px[x, y] > 8:
                n += 1
        rows[y] = n
    out, start, last = [], None, None
    for i, n in enumerate(rows):
        if n > 0:
            if start is None:
                start = i
            last = i
        elif start is not None and i - last > 2:
            out.append((start, last))
            start = None
    if start is not None:
        out.append((start, last))
    return out


def cells(alpha: Image.Image, y0: int, y1: int) -> list[tuple[int, int]]:
    w, _ = alpha.size
    px = alpha.load()
    cols = [0] * w
    for y in range(y0, y1 + 1):
        for x in range(w):
            if px[x, y] > 8:
                cols[x] += 1
    out, start, last = [], None, None
    for i, n in enumerate(cols):
        if n > 0:
            if start is None:
                start = i
            last = i
        elif start is not None and i - last > 2:
            out.append((start, last))
            start = None
    if start is not None:
        out.append((start, last))
    return out


def register(img: Image.Image, box: tuple[int, int, int, int]) -> Image.Image:
    """Crop one frame to the uniform canvas, aligned on its feet."""
    x0, y0, x1, y1 = box
    crop = img.crop((x0, y0, x1 + 1, y1 + 1))
    a = crop.getchannel("A")
    w, h = crop.size
    px = a.load()

    ys = [y for y in range(h) if any(px[x, y] > 8 for x in range(w))]
    if not ys:
        return Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
    top, bot = ys[0], ys[-1]

    # Feet x: median column of the bottom band, robust against side glow.
    band = range(max(top, bot - 7), bot + 1)
    cols: list[int] = []
    for y in band:
        for x in range(w):
            if px[x, y] > 8:
                cols.append(x)
    cols.sort()
    foot_x = cols[len(cols) // 2] if cols else w // 2

    # Body bottom inside a narrow column around the feet: a ground aura that
    # spreads sideways or a shockwave below must not lift the character.
    lo, hi = int(foot_x - 22), int(foot_x + 22)
    body_bot = top
    for y in range(h):
        for x in range(max(0, lo), min(w, hi + 1)):
            if px[x, y] > 8:
                body_bot = y

    out = Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
    dx = int(round(CENTER - foot_x))
    dy = int(round(ANCHOR - body_bot))
    out.alpha_composite(crop, (dx, dy))
    return out


def mirror_registered(frame: Image.Image) -> Image.Image:
    """Flip a frame and put its feet back on the centre line.

    `ImageOps.mirror` maps x to W-1-x, so a body registered on CENTER lands one
    pixel to the left of it; the paste puts it back, otherwise idle and run
    would be a pixel apart and the swap would show as a twitch.
    """
    out = Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
    out.alpha_composite(ImageOps.mirror(frame), (1, 0))
    return out


def load_frames(path: Path) -> list[Image.Image]:
    img = Image.open(path).convert("RGBA")
    a = img.getchannel("A")
    frames = []
    for (y0, y1) in bands(a):
        for (x0, x1) in cells(a, y0, y1):
            frames.append(register(img, (x0, y0, x1, y1)))
    return frames


def main() -> None:
    files = sorted(glob.glob(str(SRC_DIR / "CH-0*.png")))
    if not files:
        raise SystemExit("no CH-*.png found")

    all_rows = []
    for i, path in enumerate(files, start=1):
        frames = load_frames(Path(path))
        expected = sum(n for _n, n, _f in TRACKS)
        print(Path(path).name, "frames", len(frames), "(expect", expected, ")")
        while len(frames) < expected:
            frames.append(Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0)))
        frames = frames[:expected]

        for k in MIRROR_FRAMES.get(i, ()):
            frames[k] = mirror_registered(frames[k])

        sheet = Image.new("RGBA", (FRAME_W * len(frames), FRAME_H), (0, 0, 0, 0))
        for k, f in enumerate(frames):
            sheet.alpha_composite(f, (k * FRAME_W, 0))
        sheet.save(OUT / f"hero_ch{i}.png")
        all_rows.append((f"ch{i}", frames))

    # Review sheet: idle / move rows on a dark backdrop so registration errors
    # show up as jitter.
    row_h = FRAME_H
    total_w = FRAME_W * 4
    canvas = Image.new("RGBA", (total_w * 2, row_h * len(all_rows)),
                       (24, 20, 34, 255))
    for r, (_name, frames) in enumerate(all_rows):
        for c in range(4):
            if c < len(frames):
                canvas.alpha_composite(frames[c], (c * FRAME_W, r * row_h))
            if c + 4 < len(frames):
                canvas.alpha_composite(frames[c + 4],
                                       ((c + 4) * FRAME_W, r * row_h))
    canvas.save(PREVIEW / "heroes_idle_run.png")
    print("preview", canvas.size)


if __name__ == "__main__":
    main()
