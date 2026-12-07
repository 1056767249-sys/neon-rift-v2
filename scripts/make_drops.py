"""Shrink the six loot sheets into floor drop icons.

The sheets are 640x480 illustration renders of a single object each.  A drop
has to read as "smaller than a gun on the floor", so it is scaled to 80% of the
weapon icon height (26 px -> 21 px) and gets the same rebuilt 1 px ink contour:
at this size the source outline is sub-pixel and would vanish on the dark floor.
"""
from __future__ import annotations

import pathlib

from PIL import Image, ImageChops, ImageFilter

SRC = pathlib.Path(
    r"C:/Users/Administrator/Doubao/chats/2026-12-07/new-chat/"
    r"霓虹裂隙V2素材集/霓虹裂隙V2_全量素材_v2/精灵图/掉落物IT"
)
OUT = pathlib.Path("assets/sprites")
PREVIEW = pathlib.Path(".preview")
INK = (10, 6, 22, 255)

# Weapon icons are 26 px tall; loot sits at 80% of that so the floor stays calm.
TARGET_H = 21
MAX_W = 30


def shrink(path: pathlib.Path, name: str) -> Image.Image:
    im = Image.open(path).convert("RGBA")
    box = im.getchannel("A").getbbox()
    im = im.crop(box)
    w, h = im.size
    scale = min(TARGET_H / h, MAX_W / w)
    size = (max(1, round(w * scale)), max(1, round(h * scale)))
    small = im.resize(size, Image.LANCZOS)

    # Binary silhouette + a fresh ink ring, same recipe as the weapon icons so
    # both kinds of loot share one visual weight.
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

    canvas.save(OUT / f"item_drop{name}.png")
    return canvas


def main() -> None:
    icons = []
    for i in range(1, 7):
        src = SRC / f"IT-{i:03d}.png"
        icon = shrink(src, f"{i:02d}")
        icons.append(icon)
        print(f"IT-{i:03d} -> item_drop{i:02d}.png {icon.size}")

    # Eye-level review strip on the room floor colour, 6x nearest so single
    # pixels are visible.
    cw = max(im.width for im in icons)
    ch = max(im.height for im in icons)
    sheet = Image.new("RGBA", (cw * 6 + 24, ch + 18), (24, 20, 34, 255))
    for i, icon in enumerate(icons):
        sheet.alpha_composite(icon, (6 + i * (cw + 4), 6))
    sheet.resize((sheet.width * 6, sheet.height * 6), Image.NEAREST).save(
        PREVIEW / "drops_sheet.png"
    )
    print("preview", sheet.size)


if __name__ == "__main__":
    main()
