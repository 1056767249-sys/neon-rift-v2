"""Extract a character from the reference grid sheet into a clean RGBA cutout.

The reference sheets use a flat near-black violet background plus thin red and
green calibration grid lines.  Both are removed by colour distance, then the
alpha channel is rebuilt so the neon rim glow survives as a soft halo instead of
being clipped into a hard black fringe.
"""

from __future__ import annotations

import sys
from collections import deque
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
REFS = ROOT / ".preview" / "refs"
OUT = ROOT / "assets" / "ref"

BG = (26, 17, 34)


def _dist(c: tuple[int, int, int]) -> int:
    return abs(c[0] - BG[0]) + abs(c[1] - BG[1]) + abs(c[2] - BG[2])


def _is_grid(c: tuple[int, int, int]) -> bool:
    r, g, b = c
    if g > 130 and r < 120 and b < 120:      # calibration green
        return True
    if r > 140 and g < 90 and b < 120:       # calibration red
        return True
    if b > 150 and r < 90 and g < 90:        # axis blue
        return True
    return False


def cutout(sheet: Path, box: tuple[int, int, int, int], keep_glow: float = 0.55) -> Image.Image:
    """Return an RGBA image cropped to *box* with the sheet background erased."""
    im = Image.open(sheet).convert("RGB")
    im = im.crop(box)
    w, h = im.size
    px = im.load()

    alpha = [[0] * w for _ in range(h)]
    rgb = [[(0, 0, 0)] * w for _ in range(h)]

    # Hard mask: anything meaningfully away from the background colour.
    solid = [[False] * w for _ in range(h)]
    grid = [[False] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            c = px[x, y]
            if _is_grid(c):
                grid[y][x] = True
                continue
            d = _dist(c)
            if d >= 34:
                solid[y][x] = True
                alpha[y][x] = 255
                rgb[y][x] = c
            elif d >= 10:
                # Faint rim glow: keep a translucent halo tinted by the source.
                a = int(255 * keep_glow * (d - 10) / 24.0)
                alpha[y][x] = a
                rgb[y][x] = c

    # The calibration grid is painted over the characters, so it severs the body
    # into stripes.  Bridge those 1-2px seams by lending colour from the nearest
    # solid neighbour, which keeps the figure as one connected blob.
    for _ in range(3):
        add: list[tuple[int, int, tuple[int, int, int]]] = []
        for y in range(h):
            for x in range(w):
                if not grid[y][x] or solid[y][x]:
                    continue
                for radius in (1, 2, 3):
                    found = None
                    for dx, dy in ((radius, 0), (-radius, 0), (0, radius), (0, -radius)):
                        nx, ny = x + dx, y + dy
                        if 0 <= nx < w and 0 <= ny < h and solid[ny][nx] and not grid[ny][nx]:
                            found = rgb[ny][nx]
                            break
                    if found:
                        add.append((x, y, found))
                        break
        if not add:
            break
        for x, y, c in add:
            solid[y][x] = True
            alpha[y][x] = 255
            rgb[y][x] = c

    # Drop floating specks: keep only the largest connected component.
    seen = [[False] * w for _ in range(h)]
    best: list[tuple[int, int]] = []
    for y in range(h):
        for x in range(w):
            if solid[y][x] and not seen[y][x]:
                q = deque([(x, y)])
                seen[y][x] = True
                blob: list[tuple[int, int]] = []
                while q:
                    cx, cy = q.popleft()
                    blob.append((cx, cy))
                    for nx, ny in ((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)):
                        if 0 <= nx < w and 0 <= ny < h and solid[ny][nx] and not seen[ny][nx]:
                            seen[ny][nx] = True
                            q.append((nx, ny))
                if len(blob) > len(best):
                    best = blob
    if best:
        keep = set(best)
        # Grow the keep set a little so the halo around the body survives.
        grown = set(keep)
        for (x, y) in keep:
            for dx in range(-2, 3):
                for dy in range(-2, 3):
                    nx, ny = x + dx, y + dy
                    if 0 <= nx < w and 0 <= ny < h:
                        grown.add((nx, ny))
        for y in range(h):
            for x in range(w):
                if (x, y) not in grown:
                    alpha[y][x] = 0

    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    opx = out.load()
    for y in range(h):
        for x in range(w):
            a = alpha[y][x]
            if a:
                opx[x, y] = (*rgb[y][x], a)
    return out


def trim(im: Image.Image) -> Image.Image:
    box = im.getbbox()
    return im.crop(box) if box else im


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)

    karen = trim(cutout(REFS / "grid_2.png", (40, 55, 350, 880)))
    karen.save(OUT / "karen_full.png")
    print("karen_full", karen.size)

    # Preview on a magenta checker so holes are obvious.
    prev = Image.new("RGB", (karen.width * 2, karen.height * 2), (255, 0, 255))
    prev.paste(karen, (0, 0), karen)
    big = karen.resize((karen.width * 2, karen.height * 2), Image.NEAREST)
    prev = Image.new("RGB", big.size, (40, 40, 60))
    prev.paste(big, (0, 0), big)
    prev.save(ROOT / ".preview" / "karen_cutout.png")


if __name__ == "__main__":
    sys.exit(main())
