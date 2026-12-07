#!/usr/bin/env python3
"""Report large foreground components in a reference sheet.

The reference sheets use a purple background with small neon speckles. That
means a cheap hue key isolates the artwork, and connected-component labelling
then gives one bounding box per character.
"""

from __future__ import annotations

import sys

from PIL import Image

MIN_AREA = 1500


def keyed_mask(img: Image.Image) -> tuple[Image.Image, list]:
    rgb = img.convert("RGB")
    width, height = rgb.size
    px = rgb.load()
    mask = bytearray(width * height)
    for y in range(height):
        row = y * width
        for x in range(width):
            r, g, b = px[x, y]
            if not (r - g > 10 and b - g > 14 and b > 25):
                mask[row + x] = 1
    return mask, width, height


def label(mask: bytearray, width: int, height: int) -> list[tuple[int, int, int, int, int]]:
    seen = bytearray(width * height)
    boxes = []
    for start in range(width * height):
        if not mask[start] or seen[start]:
            continue
        stack = [start]
        seen[start] = 1
        area = 0
        min_x = width
        max_x = 0
        min_y = height
        max_y = 0
        while stack:
            index = stack.pop()
            y, x = divmod(index, width)
            area += 1
            if x < min_x:
                min_x = x
            if x > max_x:
                max_x = x
            if y < min_y:
                min_y = y
            if y > max_y:
                max_y = y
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
        boxes.append((area, min_x, min_y, max_x, max_y))
    return boxes


def main() -> int:
    path = sys.argv[1]
    img = Image.open(path)
    mask, width, height = keyed_mask(img)
    boxes = [box for box in label(mask, width, height) if box[0] >= MIN_AREA]
    boxes.sort(key=lambda box: (box[2] // 120, box[1]))
    for area, min_x, min_y, max_x, max_y in boxes:
        print(
            f"area={area:7d} box=({min_x},{min_y},{max_x + 1},{max_y + 1}) "
            f"size={max_x + 1 - min_x}x{max_y + 1 - min_y}"
        )
    print(f"{len(boxes)} components >= {MIN_AREA} in {path} {width}x{height}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
