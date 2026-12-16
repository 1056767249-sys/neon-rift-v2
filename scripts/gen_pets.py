"""Draw the pet-egg drop icon and the six companion sprites.

The game renders sheets at NEAREST with a fixed pixel grid, so everything here
is authored small and never anti-aliased: a dark ink contour, two or three flat
tones and one neon accent, matching `make_drops.py` and the robot bestiary.

Outputs (assets/sprites/):
  item_drop07.png   the egg, in the same 21 px height as the other drops
  pet_*.png         22x22 companions, one per PetKind
"""
from __future__ import annotations

import pathlib

from PIL import Image, ImageDraw

OUT = pathlib.Path("assets/sprites")
PREVIEW = pathlib.Path(".preview")

INK = (10, 6, 22, 255)
SHADOW = None  # filled per pet from its accent


def ink_outline(im: Image.Image) -> Image.Image:
    """Add a 1 px dark contour outside every opaque pixel, like make_drops.py."""
    from PIL import ImageChops, ImageFilter

    alpha = im.getchannel("A")
    grow = alpha.filter(ImageFilter.MaxFilter(3))
    ring = ImageChops.subtract(grow, alpha)
    ink = Image.new("RGBA", im.size, INK)
    ink.putalpha(ring)
    ink.alpha_composite(im)
    return ink


def egg() -> Image.Image:
    # 18x20, an oval tapering to a point, with a bright vertical seam and a
    # cyan crack so it reads as "something inside" rather than another crystal.
    im = Image.new("RGBA", (20, 22), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    body = [(10, 2), (13, 3), (15, 6), (16, 10), (16, 15), (13, 19), (10, 20),
            (7, 19), (4, 15), (4, 10), (5, 6), (7, 3)]
    d.polygon(body, fill=(216, 238, 255, 255))
    # shaded lower-left
    d.polygon([(10, 20), (7, 19), (4, 15), (4, 10), (5, 7), (8, 12), (9, 18)],
              fill=(120, 150, 210, 255))
    d.polygon([(10, 3), (13, 4), (15, 8), (12, 7), (10, 5)],
              fill=(255, 255, 255, 255))
    # speckles and the crack
    d.line([(8, 8), (10, 10), (9, 12), (12, 14)], fill=(40, 224, 236, 255), width=1)
    d.point([(7, 13), (13, 9)], fill=(255, 214, 96, 255))
    return ink_outline(im)


def pet(accent: tuple[int, int, int], shape: str) -> Image.Image:
    """Six small silhouettes. Each is a rounded body, two eyes and one accent
    feature; the feature is what makes them tell apart at 22 px on screen."""
    im = Image.new("RGBA", (24, 24), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    hi = tuple(min(255, c + 55) for c in accent) + (255,)
    lo = tuple(max(0, c - 70) for c in accent) + (255,)
    shell = (36, 30, 54, 255)
    # body
    d.ellipse((5, 7, 19, 20), fill=accent + (255,))
    d.ellipse((6, 9, 18, 19), fill=lo)
    d.ellipse((7, 8, 17, 16), fill=accent + (255,))
    # eyes
    d.rectangle((9, 12, 10, 13), fill=(255, 255, 255, 255))
    d.rectangle((14, 12, 15, 13), fill=(255, 255, 255, 255))
    d.point([(10, 13), (15, 13)], fill=(12, 8, 20, 255))

    if shape == "homing":       # antenna dish
        d.line((12, 8, 12, 3), fill=shell, width=2)
        d.ellipse((9, 1, 15, 5), outline=hi, width=2)
    elif shape == "bulwark":    # shield plate
        d.polygon([(5, 7), (19, 7), (19, 16), (12, 21), (5, 16)],
                  outline=hi, width=2)
    elif shape == "magnet":     # two feelers
        d.line((8, 8, 4, 3), fill=hi, width=2)
        d.line((16, 8, 20, 3), fill=hi, width=2)
    elif shape == "leech":      # fins
        d.polygon([(5, 13), (1, 11), (5, 16)], fill=hi)
        d.polygon([(19, 13), (23, 11), (19, 16)], fill=hi)
    elif shape == "spark":      # lightning crest
        d.line([(9, 7), (12, 2), (11, 6), (15, 4)], fill=hi, width=2)
    elif shape == "sentry":     # barrel
        d.rectangle((17, 11, 23, 13), fill=shell)
        d.rectangle((21, 11, 23, 13), fill=hi)
    return ink_outline(im)


SHAPES = {
    "homing": (120, 236, 255),
    "bulwark": (92, 178, 255),
    "magnet": (255, 206, 92),
    "leech": (255, 118, 156),
    "spark": (198, 132, 255),
    "sentry": (124, 240, 172),
}


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    PREVIEW.mkdir(parents=True, exist_ok=True)
    egg_img = egg()
    egg_img.save(OUT / "item_drop07.png")
    sheet = Image.new("RGBA", (6 * 36, 36), (18, 12, 31, 255))
    for i, (name, color) in enumerate(SHAPES.items()):
        p = pet(color, name)
        p.save(OUT / f"pet_{name}.png")
        sheet.alpha_composite(p, (i * 36 + 6, 6))
    sheet.resize((sheet.width * 4, sheet.height * 4), Image.NEAREST).save(
        PREVIEW / "pets_sheet.png"
    )
    egg_img.resize((egg_img.width * 8, egg_img.height * 8), Image.NEAREST).save(
        PREVIEW / "pet_egg_zoom.png"
    )
    print("wrote item_drop07.png and six pet sprites")


if __name__ == "__main__":
    main()
