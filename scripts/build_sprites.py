#!/usr/bin/env python3
"""Regenerate the embedded sprite PNGs from the reference sheets.

The sheets are dark neon illustrations on a near-black neutral background with
stray glow particles, so each sprite is isolated with three passes:

1. key out the local background (sampled from the crop's border ring),
2. keep only the largest 8-connected component (drops particles and the
   neighbouring characters' leftovers),
3. fill enclosed holes so dark armour plates do not turn transparent.

The result is cropped tight, scaled with a box filter and alpha-thresholded so
the in-game sprite stays crisp pixel art.
"""

from __future__ import annotations

import pathlib
import sys

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
REFS = ROOT / ".preview/refs"
OUT = ROOT / "assets/sprites"

# name: (source sheet, crop box, target height in game pixels)
SPRITES: dict[str, tuple[str, tuple[int, int, int, int], int]] = {
    "player_karen": ("grid_2.png", (70, 100, 310, 860), 64),
    "enemy_drone": ("grid_1.png", (36, 78, 268, 262), 32),
    "enemy_zombie": ("grid_1.png", (556, 70, 752, 302), 48),
    "enemy_ghost": ("grid_1.png", (318, 356, 482, 578), 44),
    "enemy_shooter": ("grid_1.png", (48, 358, 282, 592), 50),
    "enemy_hunter": ("grid_1.png", (880, 45, 1580, 462), 96),
    "enemy_blade": ("grid_1.png", (900, 540, 1360, 905), 80),
}


def strip_grid(img: Image.Image) -> Image.Image:
    """Erase the reference sheet's saturated red/green guide grid.

    The sheets are annotated with measurement lines a few pixels wide. Each
    line pixel is replaced with artwork sampled from the nearest clean pixel
    along its perpendicular axis; a few passes clear the thicker crossings.
    """
    work = img.copy()
    load = work.load()
    width, height = work.size
    for _ in range(8):
        source = work.copy().load()

        def flagged(x: int, y: int) -> bool:
            r, g, b = source[x, y]
            return (g > 150 and r < 100 and b < 100) or (r > 150 and g < 100 and b < 100)

        changed = 0
        for y in range(height):
            for x in range(width):
                if not flagged(x, y):
                    continue
                replaced = None
                for step in (3, 4, 5, 6):
                    for nx, ny in ((x - step, y), (x + step, y), (x, y - step), (x, y + step)):
                        if 0 <= nx < width and 0 <= ny < height and not flagged(nx, ny):
                            replaced = source[nx, ny]
                            break
                    if replaced is not None:
                        break
                if replaced is not None:
                    load[x, y] = replaced
                    changed += 1
        if changed == 0:
            break
    return work


def background_key(img: Image.Image, tolerance: int = 26) -> bytearray:
    """1 where the pixel belongs to the artwork, 0 for background."""
    width, height = img.size
    px = img.load()
    samples = []
    for x in range(width):
        samples.append(px[x, 0])
        samples.append(px[x, height - 1])
    for y in range(height):
        samples.append(px[0, y])
        samples.append(px[width - 1, y])
    samples.sort(key=lambda c: c[0] + c[1] + c[2])
    bg = samples[len(samples) // 2]

    mask = bytearray(width * height)
    limit = tolerance * tolerance
    for y in range(height):
        row = y * width
        for x in range(width):
            r, g, b = px[x, y]
            dr = r - bg[0]
            dg = g - bg[1]
            db = b - bg[2]
            if dr * dr + dg * dg + db * db > limit:
                mask[row + x] = 1
    return mask


def select_component(mask: bytearray, width: int, height: int) -> bytearray:
    """Keep the figure plus its detached limbs.

    Big robots have grippers and legs that the colour key severs from the main
    body, so components in the lower part of the crop are kept as well. Neon
    UI chips floating above the head are dropped.
    """
    seen = bytearray(width * height)
    parts: list[tuple[int, int, int, int, int, list[int]]] = []
    for start in range(width * height):
        if not mask[start] or seen[start]:
            continue
        stack = [start]
        seen[start] = 1
        pixels: list[int] = []
        min_x, min_y, max_x, max_y = width, height, 0, 0
        while stack:
            index = stack.pop()
            pixels.append(index)
            y, x = divmod(index, width)
            min_x = min(min_x, x)
            max_x = max(max_x, x)
            min_y = min(min_y, y)
            max_y = max(max_y, y)
            for dy in (-1, 0, 1):
                ny = y + dy
                if ny < 0 or ny >= height:
                    continue
                for dx in (-1, 0, 1):
                    nx = x + dx
                    if nx < 0 or nx >= width:
                        continue
                    n = ny * width + nx
                    if mask[n] and not seen[n]:
                        seen[n] = 1
                        stack.append(n)
        parts.append((len(pixels), min_x, min_y, max_x, max_y, pixels))

    parts.sort(key=lambda part: part[0], reverse=True)
    main = parts[0]
    main_height = main[4] - main[2] + 1
    limb_floor = main[2] + main_height * 0.45
    minimum_area = max(300, main[0] // 60)

    out = bytearray(width * height)
    for area, _min_x, _min_y, _max_x, max_y, pixels in parts:
        if pixels is main[5]:
            for index in pixels:
                out[index] = 1
        elif area >= minimum_area and max_y >= limb_floor:
            for index in pixels:
                out[index] = 1
    return out


def fill_holes(mask: bytearray, width: int, height: int) -> bytearray:
    """Flood the background from the border; anything unreached is enclosed."""
    reachable = bytearray(width * height)
    stack = []
    for x in range(width):
        for index in (x, (height - 1) * width + x):
            if not mask[index] and not reachable[index]:
                reachable[index] = 1
                stack.append(index)
    for y in range(height):
        for index in (y * width, y * width + width - 1):
            if not mask[index] and not reachable[index]:
                reachable[index] = 1
                stack.append(index)
    while stack:
        index = stack.pop()
        y, x = divmod(index, width)
        for dy in (-1, 0, 1):
            ny = y + dy
            if ny < 0 or ny >= height:
                continue
            for dx in (-1, 0, 1):
                nx = x + dx
                if nx < 0 or nx >= width:
                    continue
                n = ny * width + nx
                if not mask[n] and not reachable[n]:
                    reachable[n] = 1
                    stack.append(n)

    out = bytearray(mask)
    for index in range(width * height):
        if not mask[index] and not reachable[index]:
            out[index] = 1
    return out


def bounding_box(mask: bytearray, width: int, height: int) -> tuple[int, int, int, int]:
    min_x, min_y, max_x, max_y = width, height, 0, 0
    for index in range(width * height):
        if not mask[index]:
            continue
        y, x = divmod(index, width)
        if x < min_x:
            min_x = x
        if x > max_x:
            max_x = x
        if y < min_y:
            min_y = y
        if y > max_y:
            max_y = y
    return min_x, min_y, max_x + 1, max_y + 1


def build(name: str, sheet: str, box: tuple[int, int, int, int], height: int) -> Image.Image:
    source = strip_grid(Image.open(REFS / sheet).convert("RGB").crop(box))
    width, h = source.size
    mask = fill_holes(select_component(background_key(source), width, h), width, h)

    alpha = Image.frombytes("L", (width, h), bytes(255 if value else 0 for value in mask))
    sprite = source.convert("RGBA")
    sprite.putalpha(alpha)

    left, top, right, bottom = bounding_box(mask, width, h)
    sprite = sprite.crop((left - 1, top - 1, right + 1, bottom + 1))

    scale = height / sprite.height
    target = (max(1, round(sprite.width * scale)), height)
    sprite = sprite.resize(target, Image.BOX)

    # Snap the alpha to hard pixels so the downscale does not leave halos.
    px = sprite.load()
    for y in range(sprite.height):
        for x in range(sprite.width):
            r, g, b, a = px[x, y]
            px[x, y] = (r, g, b, 255) if a >= 110 else (0, 0, 0, 0)
    return sprite


def main() -> int:
    names = sys.argv[1:] or list(SPRITES)
    for name in names:
        sheet, box, height = SPRITES[name]
        sprite = build(name, sheet, box, height)
        path = OUT / f"{name}.png"
        sprite.save(path)
        print(f"{name}: {sprite.width}x{sprite.height} <- {sheet} {box}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
