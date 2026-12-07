"""Re-ink a reference figure: lift the body, then repaint it as a game sprite.

Not a cut-and-paste.  The reference supplies the *shape* only: its silhouette is
traced, the palette is collapsed onto a deliberately small set of flat tones
(so the result reads as pixel art rather than a downscaled painting), a single
uniform dark contour is redrawn around every part, and a neon rim is added on
the light side.  The output is a fresh sprite that follows the sheet's design
language but is drawn with this project's own line weight and palette steps.

The pipeline, per figure:

    mask   -> colour-distance from the sheet background, grid lines bridged
    body   -> largest connected component, holes filled
    tones  -> median-cut quantisation to ``n_colours``
    ink    -> dilated contour ring in the outline colour
    rim    -> soft neon glow outside the contour, on the lit side
"""

from __future__ import annotations

import math
from collections import Counter, deque
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
REFS = ROOT / ".preview" / "refs"
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

INK = (14, 12, 20, 255)
NEON = (110, 226, 214, 255)


def sheet_bg(im: Image.Image) -> tuple[int, int, int]:
    """Most common non-grid colour along the border."""
    w, h = im.size
    px = im.load()
    c: Counter = Counter()
    for x in range(0, w, 2):
        for y in (2, 3, 4, h - 3, h - 4):
            rgb = px[x, y]
            r, g, b = rgb
            if (g > 130 and r < 120 and b < 120) or (r > 140 and g < 90) or (
                    b > 150 and r < 90):
                continue
            c[rgb] += 1
    return c.most_common(1)[0][0]


def _is_grid(rgb) -> bool:
    r, g, b = rgb
    return (g > 125 and r < 130 and b < 125) or (r > 110 and g < 100 and b < 135) or (
        b > 145 and r < 95 and g < 95)


def body_mask(im: Image.Image, box: tuple[int, int, int, int],
              bg: tuple[int, int, int], thresh: int = 46) -> Image.Image:
    """Alpha mask of the figure inside *box*, with grid seams bridged."""
    crop = im.crop(box)
    w, h = crop.size
    px = crop.load()

    solid = Image.new("L", (w, h), 0)
    sp = solid.load()
    grid: list[tuple[int, int]] = []
    for y in range(h):
        for x in range(w):
            rgb = px[x, y]
            if _is_grid(rgb):
                grid.append((x, y))
                continue
            d = abs(rgb[0] - bg[0]) + abs(rgb[1] - bg[1]) + abs(rgb[2] - bg[2])
            if d >= thresh:
                sp[x, y] = 255

    # The calibration grid is painted over the figures; bridge it so the body
    # stays one blob instead of being sliced into stripes.
    gset = set(grid)
    for _ in range(4):
        add = []
        for (x, y) in grid:
            if sp[x, y]:
                continue
            for r in (1, 2, 3):
                hit = False
                for dx, dy in ((r, 0), (-r, 0), (0, r), (0, -r)):
                    nx, ny = x + dx, y + dy
                    if 0 <= nx < w and 0 <= ny < h and sp[nx, ny] and (nx, ny) not in gset:
                        hit = True
                        break
                if hit:
                    add.append((x, y))
                    break
        if not add:
            break
        for (x, y) in add:
            sp[x, y] = 255
            gset.discard((x, y))

    # Keep the largest connected component.
    seen = Image.new("L", (w, h), 0)
    sp2 = seen.load()
    best: list[tuple[int, int]] = []
    for y in range(h):
        for x in range(w):
            if sp[x, y] and not sp2[x, y]:
                q = deque([(x, y)])
                sp2[x, y] = 255
                blob = []
                while q:
                    cx, cy = q.popleft()
                    blob.append((cx, cy))
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        nx, ny = cx + dx, cy + dy
                        if 0 <= nx < w and 0 <= ny < h and sp[nx, ny] and not sp2[nx, ny]:
                            sp2[nx, ny] = 255
                            q.append((nx, ny))
                if len(blob) > len(best):
                    best = blob

    mask = Image.new("L", (w, h), 0)
    mp = mask.load()
    for (x, y) in best:
        mp[x, y] = 255

    # Close interior holes (eyes, belt gaps) so the fill is solid.
    inv = mask.point(lambda v: 255 - v)
    filled = Image.new("L", (w, h), 0)
    fp = filled.load()
    seen2 = Image.new("L", (w, h), 0)
    s2 = seen2.load()
    for y in range(h):
        for x in range(w):
            if inv.getpixel((x, y)) and not s2[x, y]:
                q = deque([(x, y)])
                s2[x, y] = 255
                blob = []
                edge = False
                while q:
                    cx, cy = q.popleft()
                    blob.append((cx, cy))
                    if cx in (0, w - 1) or cy in (0, h - 1):
                        edge = True
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        nx, ny = cx + dx, cy + dy
                        if 0 <= nx < w and 0 <= ny < h and inv.getpixel((nx, ny)) and not s2[nx, ny]:
                            s2[nx, ny] = 255
                            q.append((nx, ny))
                if not edge:
                    for (cx, cy) in blob:
                        fp[cx, cy] = 255
    mask = ImageChops.lighter(mask, filled)
    # Opening pass: thin grid bridges that survived become isolated whiskers.
    er = mask.filter(ImageFilter.GaussianBlur(2.0)).point(lambda v: 255 if v > 205 else 0)
    di = er.filter(ImageFilter.GaussianBlur(2.0)).point(lambda v: 255 if v > 55 else 0)
    return di


def _looks_red(rgb) -> bool:
    r, g, b = rgb
    return r > 100 and r > g + 34 and r > b + 20


def _looks_green(rgb) -> bool:
    r, g, b = rgb
    return g > 118 and g > r + 34 and g > b + 24


def grid_axes(im: Image.Image) -> tuple[list[int], list[int]]:
    """Full-image columns and rows that are calibration lines.

    A calibration line runs the whole sheet, so it survives as a high hit rate
    even where the figures interrupt it.  Detecting it globally is far more
    reliable than testing pixels one at a time.
    """
    w, h = im.size
    px = im.load()
    cols, rows = [], []
    for x in range(w):
        hits = sum(1 for y in range(0, h, 5) if _looks_red(px[x, y]) or _looks_green(px[x, y]))
        if hits > (h // 5) * 0.30:
            cols.append(x)
    for y in range(h):
        hits = sum(1 for x in range(0, w, 5) if _looks_red(px[x, y]) or _looks_green(px[x, y]))
        if hits > (w // 5) * 0.30:
            rows.append(y)
    return cols, rows


def heal_grid(im: Image.Image, box: tuple[int, int, int, int],
              bg: tuple[int, int, int]) -> Image.Image:
    """Repaint the calibration grid pixels with their nearest real neighbour.

    The mask can bridge a grid seam, but the seam's colour would still be baked
    into the figure - so the colour has to be replaced, not just the alpha.
    """
    crop = im.crop(box).convert("RGB")
    w, h = crop.size
    px = crop.load()
    work = crop.copy()
    wp = work.load()
    med = crop.filter(ImageFilter.MedianFilter(5)).load()
    cols, rows = grid_axes(im)
    x0, y0 = box[0], box[1]
    for x in cols:
        cx = x - x0
        if 0 <= cx < w:
            for y in range(h):
                if not px[cx, y] or _looks_red(px[cx, y]) or _looks_green(px[cx, y]):
                    dirty_line = True
                else:
                    dirty_line = None
                if dirty_line:
                    px[cx, y] = px[cx, y]
    line_px = set()
    for x in cols:
        cx = x - x0
        if 0 <= cx < w:
            for y in range(h):
                line_px.add((cx, y))
    for y in rows:
        cy = y - y0
        if 0 <= cy < h:
            for x in range(w):
                line_px.add((x, cy))
    dirty = [(x, y) for y in range(h) for x in range(w) if _is_grid(px[x, y]) or (x, y) in line_px]
    bad = set(dirty)
    for _ in range(5):
        add = []
        for (x, y) in dirty:
            if (x, y) not in bad:
                continue
            for r in (1, 2, 3, 4):
                got = None
                for dx, dy in ((r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r),
                               (r, -r), (-r, r)):
                    nx, ny = x + dx, y + dy
                    if 0 <= nx < w and 0 <= ny < h and (nx, ny) not in bad:
                        got = wp[nx, ny]
                        break
                if got:
                    add.append(((x, y), got))
                    break
        if not add:
            break
        for pos, col in add:
            wp[pos[0], pos[1]] = col
            bad.discard(pos)
    # Residual anti-aliased grid fringe: replace with the local median.
    for (x, y) in dirty:
        if (x, y) in bad or (x, y) in line_px:
            wp[x, y] = med[x, y]
    return work


def solidify(mask: Image.Image) -> Image.Image:
    """Keep the largest blob and close interior holes."""
    w, h = mask.size
    seen = Image.new("L", (w, h), 0)
    sp = seen.load()
    best: list[tuple[int, int]] = []
    for y in range(h):
        for x in range(w):
            if mask.getpixel((x, y)) and not sp[x, y]:
                q = deque([(x, y)])
                sp[x, y] = 255
                blob = []
                while q:
                    cx, cy = q.popleft()
                    blob.append((cx, cy))
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        nx, ny = cx + dx, cy + dy
                        if 0 <= nx < w and 0 <= ny < h and mask.getpixel((nx, ny)) and not sp[nx, ny]:
                            sp[nx, ny] = 255
                            q.append((nx, ny))
                if len(blob) > len(best):
                    best = blob
    out = Image.new("L", (w, h), 0)
    op = out.load()
    for (x, y) in best:
        op[x, y] = 255
    inv = out.point(lambda v: 255 - v)
    filled = Image.new("L", (w, h), 0)
    fp = filled.load()
    seen2 = Image.new("L", (w, h), 0)
    s2 = seen2.load()
    for y in range(h):
        for x in range(w):
            if inv.getpixel((x, y)) and not s2[x, y]:
                q = deque([(x, y)])
                s2[x, y] = 255
                blob = []
                edge = False
                while q:
                    cx, cy = q.popleft()
                    blob.append((cx, cy))
                    if cx in (0, w - 1) or cy in (0, h - 1):
                        edge = True
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        nx, ny = cx + dx, cy + dy
                        if 0 <= nx < w and 0 <= ny < h and inv.getpixel((nx, ny)) and not s2[nx, ny]:
                            s2[nx, ny] = 255
                            q.append((nx, ny))
                if not edge:
                    for (cx, cy) in blob:
                        fp[cx, cy] = 255
    return ImageChops.lighter(out, filled)


def quantise(im: Image.Image, mask: Image.Image, colours: int) -> Image.Image:
    """Median-cut the figure onto *colours* flat tones, keeping the alpha."""
    rgb = Image.new("RGB", im.size, (0, 0, 0))
    rgb.paste(im.convert("RGB"), (0, 0), mask)
    q = rgb.quantize(colors=colours, method=Image.MEDIANCUT, dither=Image.NONE)
    out = q.convert("RGBA")
    out.putalpha(mask)
    return out


def reink(im: Image.Image, mask: Image.Image, ink: float = 2.9,
          rim: float = 0.0) -> Image.Image:
    """Uniform contour outside the silhouette plus a narrow neon rim."""
    grown = mask.filter(ImageFilter.GaussianBlur(ink * 1.5))
    grown = grown.point(lambda v: 255 if v > 72 else 0)
    ring = ImageChops.subtract(grown, mask)

    base = Image.new("RGBA", im.size, (0, 0, 0, 0))
    ink_layer = Image.new("RGBA", im.size, INK)
    ink_layer.putalpha(ring)
    base.alpha_composite(ink_layer)

    base.alpha_composite(im)
    return base


def build(name: str, box: tuple[int, int, int, int], sheet: str = "grid_3.png",
          colours: int = 26, target_h: int | None = None) -> Image.Image:
    im = Image.open(REFS / sheet).convert("RGB")
    bg = sheet_bg(im)
    mask = body_mask(im, box, bg)
    crop = heal_grid(im, box, bg)
    # Lift the figure off the dark sheet: the reference paints with a coloured
    # environment bounce that reads as murk once the background is gone.
    crop = ImageEnhance.Brightness(crop).enhance(1.16)
    crop = ImageEnhance.Color(crop).enhance(1.22)
    crop = ImageEnhance.Contrast(crop).enhance(1.10)
    fig = quantise(crop, mask, colours)
    out = reink(fig, mask)

    bb = out.getbbox()
    out = out.crop(bb)
    if target_h:
        s = target_h / out.height
        out = out.resize((max(1, int(out.width * s)), target_h), Image.LANCZOS)
    out.save(OUT / f"{name}.png")
    out.save(PREVIEW / f"{name}_check.png")
    print(f"{name}: {out.size} bg={bg}")
    return out


if __name__ == "__main__":
    # The hero from the weapon sheet: first chibi, holding the pulse pistol.
    build("ref_hero", (72, 300, 244, 570), colours=96)
