#!/usr/bin/env python3
"""Draw store/icon.png: the hero in front of the rift, fired at by his own gun.

The icon is composed at 128x128 and scaled up four times with nearest
neighbouring, so every edge stays on the pixel grid the game itself uses.
Run from the project root: `python store/generate_icon.py`.
"""

from PIL import Image, ImageDraw

HERO = "assets/sprites/hero_ch1.png"
OUT = "store/icon.png"

BG = (16, 16, 36, 255)
GRID = (27, 27, 51, 255)
TEAL = (40, 224, 208, 255)
RED = (255, 72, 96, 255)
HOT = (255, 186, 198, 255)
MAG = (255, 64, 200, 255)
ORANGE = (255, 170, 60, 255)
INK = (8, 8, 16, 255)


def main() -> None:
    sheet = Image.open(HERO).convert("RGBA").crop((0, 0, 224, 128))
    hero = sheet.crop(sheet.getbbox())

    icon = Image.new("RGBA", (128, 128), BG)
    draw = ImageDraw.Draw(icon)
    # The same eight-pixel grid the rooms are painted on.
    for x in range(0, 128, 8):
        draw.line([(x, 0), (x, 128)], fill=GRID)
    for y in range(0, 128, 8):
        draw.line([(0, y), (128, y)], fill=GRID)

    # The rift: black ring, teal shell, red core that still reads at 64x64.
    cx, cy, r = 89, 51, 24
    draw.ellipse([cx - r - 7, cy - r - 7, cx + r + 7, cy + r + 7], fill=INK)
    draw.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(24, 44, 60, 255))
    draw.ellipse([cx - r + 4, cy - r + 4, cx + r - 4, cy + r - 4], fill=TEAL)
    draw.ellipse([cx - 12, cy - 12, cx + 12, cy + 12], fill=RED)
    draw.ellipse([cx - 5, cy - 5, cx + 5, cy + 5], fill=HOT)

    icon.alpha_composite(hero, (4, 20))

    # Three rounds on their way to the rift.
    draw = ImageDraw.Draw(icon)
    for step, x in enumerate((56, 64, 72)):
        draw.rectangle([x, 68 + step, x + 5, 70 + step], fill=ORANGE)

    # Floor and its rim, inset so Gizlet's rounded corners cannot clip them.
    draw.rectangle([16, 119, 112, 122], fill=(46, 26, 64, 255))
    draw.rectangle([16, 123, 112, 126], fill=MAG)

    icon.resize((512, 512), Image.Resampling.NEAREST).save(OUT, optimize=True)
    print(OUT)


if __name__ == "__main__":
    main()
