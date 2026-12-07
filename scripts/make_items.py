"""Shrink the ten weapon sheets into pickup icons.

The sheets are 640x480 illustration renders; a floor item is about 30 px wide,
so each one is cropped to its own alpha box, scaled to a fixed height, and
re-outlined.  The outline is rebuilt because the source contour is one pixel at
640 px and vanishes at icon scale, which would leave the item invisible against
the dark floor.
"""
from __future__ import annotations

import pathlib

from PIL import Image, ImageChops, ImageFilter

SRC = pathlib.Path(r"C:/Users/Administrator/Desktop/霓虹裂隙V2_全量素材/精灵图/武器WP")
OUT = pathlib.Path("assets/sprites")
PREVIEW = pathlib.Path(".preview")
INK = (10, 6, 22, 255)
TARGET_H = 26          # icon body height in game pixels
MAX_W = 36


def shrink(path: pathlib.Path, name: str) -> Image.Image:
    im = Image.open(path).convert("RGBA")
    box = im.getchannel("A").getbbox()
    im = im.crop(box)
    w, h = im.size
    scale = min(TARGET_H / h, MAX_W / w)
    size = (max(1, round(w * scale)), max(1, round(h * scale)))
    small = im.resize(size, Image.LANCZOS)

    # Restore a crisp contour: threshold the alpha so the silhouette is binary,
    # then draw a 1 px ink ring outside it.
    alpha = small.getchannel("A").point(lambda v: 255 if v >= 110 else 0)
    solid = small.copy()
    solid.putalpha(alpha)

    grow = alpha.filter(ImageFilter.MaxFilter(3))
    ring = ImageChops.subtract(grow, alpha)

    pad = 2
    canvas = Image.new("RGBA", (size[0] + pad * 2, size[1] + pad * 2), (0, 0, 0, 0))

    ring_full = Image.new("L", canvas.size, 0)
    ring_full.paste(ring, (pad, pad))
    ink = Image.new("RGBA", canvas.size, INK)
    ink.putalpha(ring_full)
    canvas.alpha_composite(ink)
    canvas.alpha_composite(solid, (pad, pad))

    out = OUT / f"item_wp{name}.png"
    canvas.save(out)
    return canvas


def main() -> None:
    names = []
    for i in range(1, 11):
        src = SRC / f"WP-{i:03d}.png"
        icon = shrink(src, f"{i:02d}")
        names.append((i, icon))
        print(f"WP-{i:03d} -> item_wp{i:02d}.png {icon.size}")

    # Contact sheet for eyeballing every icon at once.
    cw = max(im.width for _, im in names)
    ch = max(im.height for _, im in names)
    sheet = Image.new("RGBA", (cw * 5 + 24, ch * 2 + 18), (24, 20, 34, 255))
    for i, (_, icon) in enumerate(names):
        x = (i % 5) * (cw + 4) + 6
        y = (i // 5) * (ch + 6) + 4
        sheet.alpha_composite(icon, (x, y))
    sheet.resize((sheet.width * 4, sheet.height * 4), Image.NEAREST).save(
        PREVIEW / "items_sheet.png"
    )
    print("preview", sheet.size)


if __name__ == "__main__":
    main()
