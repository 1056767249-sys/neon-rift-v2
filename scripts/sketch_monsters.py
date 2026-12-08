"""Hand-pixeled monster candidates, drawn straight on a 32x32 grid.

Nothing here is scaled from a reference sheet: every shape is placed pixel by
pixel inside the 32x32 cell, then a one-pixel outline is grown around the
silhouette so the creature reads against any background.  The point is to show
what a hand-drawn set looks like next to the current trimmed sprites.
"""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / ".preview"
W = H = 32


def c(h: str, a: int = 255) -> tuple[int, int, int, int]:
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def ell(d: ImageDraw.ImageDraw, cx: float, cy: float, rx: float, ry: float, col) -> None:
    d.ellipse([cx - rx, cy - ry, cx + rx - 1, cy + ry - 1], fill=col)


def box(d: ImageDraw.ImageDraw, x0: float, y0: float, x1: float, y1: float, col) -> None:
    d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=col)


def line(d: ImageDraw.ImageDraw, pts, col, w: int = 1) -> None:
    d.line(pts, fill=col, width=w)


def poly(d: ImageDraw.ImageDraw, pts, col) -> None:
    d.polygon(pts, fill=col)


def px(d: ImageDraw.ImageDraw, x: float, y: float, col) -> None:
    d.point([x, y], fill=col)


def outline(img: Image.Image, col) -> Image.Image:
    """Grow a 1px ring outside the silhouette and paint it `col`."""
    alpha = img.split()[3].point(lambda v: 255 if v else 0)
    ring = ImageChops.subtract(alpha.filter(ImageFilter.MaxFilter(3)), alpha)
    layer = Image.new("RGBA", img.size, col)
    return Image.composite(layer, img, ring)


# --------------------------------------------------------------------------
# 1. grub - soft organic, crawls low, lit from the dorsal nodules
# --------------------------------------------------------------------------
def grub() -> Image.Image:
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    OUT = c("#0b1410")
    DARK = c("#24382d")
    MID = c("#3d6349")
    LITE = c("#5b8f6c")
    HI = c("#9ad3ad")
    GLOW = c("#a8ff3e")

    # hooked feet, poking out below the belly before the segments land on them
    for x, x2 in ((8, 8), (12, 13), (17, 17), (21, 20), (25, 25)):
        line(d, [(x, 25), (x2, 30)], DARK)
        px(d, x2, 30, OUT)

    # an arch: tail low and thin, head high and heavy
    ell(d, 8, 23, 4, 4.5, DARK)
    ell(d, 15, 21, 5.2, 6, DARK)
    ell(d, 23, 16, 5.6, 5.4, DARK)

    ell(d, 8, 22.5, 3.2, 3.6, MID)
    ell(d, 15, 20, 4.2, 5, MID)
    ell(d, 23, 15, 4.6, 4.4, MID)

    # top light, following the arch
    ell(d, 8, 20, 2, 2, LITE)
    ell(d, 15, 17.5, 3, 2.6, LITE)
    ell(d, 22, 12.5, 3, 2.4, LITE)
    px(d, 8, 19, HI)
    px(d, 15, 16, HI)
    px(d, 21, 11, HI)
    px(d, 22, 11, HI)

    # segment seams - narrow waists so three beads read as one body
    line(d, [(11, 19), (12, 26)], DARK)
    line(d, [(12, 18), (13, 25)], MID)
    line(d, [(19, 14), (20, 25)], DARK)
    line(d, [(18, 15), (19, 24)], MID)

    # dorsal nodules
    for cx, cy, r in ((7, 18, 1.8), (14, 14, 2.2), (22, 9.5, 2.0)):
        ell(d, cx, cy, r + 0.8, r + 0.6, c("#20402a"))
        ell(d, cx, cy, r, r - 0.4, GLOW)
        px(d, cx, cy - 1, c("#e6ffb0"))
        px(d, cx - 1, cy, c("#c8ff70"))

    # head plate and mandibles
    ell(d, 26, 15, 2.4, 2.6, c("#1d3327"))
    px(d, 27, 15, c("#120807"))
    px(d, 27, 16, c("#120807"))
    line(d, [(29, 14), (31, 12)], OUT)
    line(d, [(29, 18), (31, 19)], OUT)
    px(d, 30, 13, c("#c8ff70"))
    px(d, 30, 18, c("#c8ff70"))

    # belly shadow
    line(d, [(9, 26), (13, 27)], c("#16241d"))
    line(d, [(16, 26), (19, 27)], c("#16241d"))
    return outline(im, OUT)


# --------------------------------------------------------------------------
# 2. raincoat - human silhouette, the yellow reads from across the screen
# --------------------------------------------------------------------------
def raincoat() -> Image.Image:
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    OUT = c("#120c08")
    DARK = c("#8a5f14")
    MID = c("#d8a72e")
    LITE = c("#f2d055")
    HI = c("#fff2a8")
    FACE = c("#0b0a12")
    EYE = c("#28e0d0")

    # legs, mostly hidden under the hem
    line(d, [(13, 27), (13, 31)], c("#3a2c14"), 2)
    line(d, [(19, 27), (19, 31)], c("#3a2c14"), 2)
    box(d, 11, 31, 15, 32, c("#241a0b"))
    box(d, 18, 31, 22, 32, c("#241a0b"))

    # coat
    poly(d, [(13, 10), (20, 10), (24, 30), (9, 30)], MID)
    poly(d, [(13, 10), (16, 10), (17, 30), (9, 30)], LITE)
    poly(d, [(20, 10), (21, 10), (24, 30), (21, 30)], DARK)

    # torn hem, cut in dark rather than left open
    poly(d, [(10, 28), (12, 28), (11, 31)], c("#3a2c14"))
    poly(d, [(14, 29), (16, 29), (15, 31)], c("#3a2c14"))
    poly(d, [(18, 29), (20, 29), (19, 31)], c("#3a2c14"))
    poly(d, [(22, 28), (24, 28), (23, 31)], c("#3a2c14"))

    # sleeves
    poly(d, [(12, 11), (10, 12), (7, 21), (10, 21)], MID)
    poly(d, [(21, 11), (23, 12), (26, 21), (23, 21)], DARK)
    # hands
    box(d, 7.5, 21, 10.5, 24, c("#5a4a2e"))
    box(d, 22.5, 21, 25.5, 24, c("#3a2c14"))
    px(d, 8, 22, c("#8a7448"))
    px(d, 24, 22, c("#5a4a2e"))

    # belt
    box(d, 10, 19, 24, 21, c("#6b4a12"))
    box(d, 16, 19, 19, 21, LITE)

    # hood
    ell(d, 17, 7, 6, 6, MID)
    ell(d, 17, 7, 5, 5, DARK)
    ell(d, 17, 8, 4, 4, FACE)
    # hood ridge highlight
    line(d, [(12, 5), (14, 2), (19, 2), (22, 5)], MID)
    line(d, [(14, 2), (19, 2)], LITE)

    # eyes
    box(d, 14, 7, 16, 9, EYE)
    box(d, 18, 7, 20, 9, EYE)
    px(d, 15, 7, c("#c9fff8"))
    px(d, 18, 7, c("#c9fff8"))

    # wet sheen runnels
    line(d, [(14, 12), (13, 18)], HI)
    line(d, [(15, 22), (14, 28)], LITE)
    line(d, [(22, 12), (23, 17)], c("#b8891f"))
    return outline(im, OUT)


# --------------------------------------------------------------------------
# 3. sweeper - hard surface robot, one red eye, bristles under the chassis
# --------------------------------------------------------------------------
def sweeper() -> Image.Image:
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    OUT = c("#0a0b12")
    DARK = c("#333a4f")
    MID = c("#4f5a78")
    LITE = c("#8a95b8")
    HI = c("#cdd6ef")
    RED = c("#ff3b5c")
    ORG = c("#ff9a3c")

    # bristles
    for x in range(6, 28, 3):
        line(d, [(x, 28), (x, 31)], c("#2a2f40"))
    line(d, [(6, 30), (27, 30)], c("#22273a"))

    # chassis
    ell(d, 16, 21, 12, 9, DARK)
    ell(d, 16, 20, 11, 8, MID)
    ell(d, 16, 17, 10, 5, LITE)

    # dome
    ell(d, 16, 13, 7.5, 6, MID)
    ell(d, 16, 12, 6.5, 5, LITE)
    ell(d, 15, 10.5, 3.5, 2, HI)

    # warning stripe across the skirt
    d.arc([5, 12, 26, 29], 20, 160, fill=ORG, width=2)

    # eye housing
    ell(d, 16, 17, 6, 5.5, OUT)
    ell(d, 16, 17, 5, 4.5, c("#12141f"))
    ell(d, 16, 17, 3.6, 3.4, RED)
    ell(d, 15, 16, 1.6, 1.4, c("#ff8a9c"))
    px(d, 16, 17, c("#fff0f2"))

    # antenna
    line(d, [(23, 9), (26, 5)], OUT)
    line(d, [(23, 9), (26, 5)], c("#5a6580"))
    ell(d, 26, 4, 1.2, 1.2, RED)

    # vents
    line(d, [(10, 25), (13, 25)], DARK)
    line(d, [(19, 25), (22, 25)], DARK)
    return outline(im, OUT)


# --------------------------------------------------------------------------
# 4. shardling - no body at all, a floating crystal cluster with a live core
# --------------------------------------------------------------------------
def shardling() -> Image.Image:
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    OUT = c("#07091a")
    DARK = c("#1e2a66")
    MID = c("#4357cc")
    LITE = c("#6f83ee")
    HI = c("#c3ccff")
    CORE = c("#28e0d0")

    # three short spikes, all leaning up and back - a crest, not a sea urchin
    poly(d, [(12, 11), (10, 3), (16, 10)], DARK)
    poly(d, [(12.5, 11), (11, 5.5), (15, 10)], c("#2c3a88"))
    poly(d, [(20, 11), (23, 3), (24, 12)], DARK)
    poly(d, [(20.5, 11), (22.5, 5.5), (23, 12)], c("#2c3a88"))
    # one small side shard, front-facing so the creature is not a mirror
    poly(d, [(26, 17), (31, 20), (26, 22)], DARK)

    # body: a wide hexagon, the biggest shape on the grid
    poly(d, [(16, 7), (26, 14), (26, 23), (16, 30), (6, 23), (6, 14)], MID)
    poly(d, [(16, 7), (16, 30), (6, 23), (6, 14)], LITE)
    poly(d, [(16, 7), (19, 9), (18, 29), (16, 30)], HI)
    poly(d, [(26, 14), (26, 23), (16, 30), (22, 19)], c("#2f3fae"))

    # facet edges catch the light
    line(d, [(6, 14), (16, 19), (26, 14)], c("#a0acff"))
    line(d, [(16, 19), (16, 30)], c("#3341a8"))
    line(d, [(6, 23), (16, 30), (26, 23)], c("#4a5ad0"))
    line(d, [(6, 14), (6, 23)], c("#8f9cff"))

    # live core: a dark slot with a bright teal seam inside it
    poly(d, [(15, 11), (18, 13), (17, 27), (15, 27)], c("#151a45"))
    line(d, [(16, 11), (15, 16), (17, 20), (16, 26)], CORE)
    px(d, 15, 16, c("#c8fff9"))
    px(d, 17, 20, c("#c8fff9"))
    px(d, 16, 25, c("#7de8dd"))
    px(d, 16, 13, c("#7de8dd"))

    # feet, tucked under the lower facet
    poly(d, [(11, 29), (14, 28), (14, 31), (10, 31)], c("#28357e"))
    poly(d, [(19, 28), (22, 29), (22, 31), (19, 31)], c("#28357e"))
    return outline(im, OUT)


# --------------------------------------------------------------------------
# 5. cathode - a person whose head is a CRT, face drawn in scanlines
# --------------------------------------------------------------------------
def cathode() -> Image.Image:
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    OUT = c("#0a0a10")
    SHELL = c("#4a4a5c")
    SHELL_HI = c("#7d7d96")
    SCREEN = c("#123f49")
    GLOW = c("#5cf2e0")

    # legs, wide enough to carry the head
    line(d, [(13, 23), (12, 29)], c("#2c2c3c"), 3)
    line(d, [(19, 23), (20, 29)], c("#2c2c3c"), 3)
    box(d, 10, 29, 14, 32, c("#1a1a26"))
    box(d, 18, 29, 22, 32, c("#1a1a26"))

    # torso, a proper trapezoid so the neck is not a stalk
    poly(d, [(11, 18), (21, 18), (22, 24), (10, 24)], c("#3a3a4e"))
    poly(d, [(11, 18), (16, 18), (16, 24), (10, 24)], c("#4e4e66"))
    box(d, 14, 16, 18, 19, c("#2a2a3a"))
    # chest vent
    for y in (20, 22):
        line(d, [(13, y), (19, y)], c("#25253a"))

    # bezel
    box(d, 6, 3, 26, 18, SHELL)
    box(d, 6, 3, 26, 5, SHELL_HI)
    box(d, 6, 3, 8, 18, SHELL_HI)
    box(d, 24, 4, 26, 18, c("#2e2e3e"))
    box(d, 8, 14, 24, 17, c("#2e2e3e"))  # chin plate
    line(d, [(9, 15), (14, 16)], c("#3c3c50"))
    line(d, [(24, 6), (24, 17)], GLOW)  # bezel pilot light

    # screen
    box(d, 9, 5, 23, 14, SCREEN)
    box(d, 9, 5, 23, 6, c("#1b5a63"))

    # face: two flat lit eyes, a mouth line under them - reads at 32px
    line(d, [(11, 9), (16, 9)], GLOW, 2)
    line(d, [(18, 9), (22, 9)], GLOW, 2)
    px(d, 11, 9, c("#e8fffd"))
    px(d, 22, 9, c("#e8fffd"))
    line(d, [(14, 12), (18, 12)], c("#2fbfb0"))
    px(d, 14, 13, c("#2fbfb0"))
    px(d, 18, 13, c("#2fbfb0"))
    # scanlines over everything
    line(d, [(9, 7), (23, 7)], c("#12353d"))
    line(d, [(9, 11), (23, 11)], c("#12353d"))

    # knobs
    ell(d, 25, 10, 1.2, 1.2, SHELL_HI)
    ell(d, 25, 12.5, 1.2, 1.2, SHELL_HI)

    # antenna
    line(d, [(10, 3), (8, 0)], OUT)
    px(d, 8, 0, GLOW)
    return outline(im, OUT)


BOARD = [
    ("grub", grub()),
    ("raincoat", raincoat()),
    ("sweeper", sweeper()),
    ("shardling", shardling()),
    ("cathode", cathode()),
]

SCALE = 7
PAD = 16


def sheet() -> Image.Image:
    cols = 5
    cell = W * SCALE + PAD * 2
    rows = 1
    im = Image.new("RGBA", (cell * cols, cell * rows + 8), c("#12101c"))
    d = ImageDraw.Draw(im)
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 13)
    except OSError:
        font = ImageFont.load_default()
    for i, (name, fr) in enumerate(BOARD):
        big = fr.resize((W * SCALE, H * SCALE), Image.NEAREST)
        x = i * cell + PAD
        y = PAD + 8
        im.alpha_composite(big, (x, y))
        d.text((x, y + H * SCALE + 4), name, fill=c("#9c92b8"), font=font)
        # grid cell border, so the 32px frame is obvious
        d.rectangle([x - 1, y - 1, x + W * SCALE, y + H * SCALE],
                    outline=c("#2c2048"))
    return im


def frames() -> Image.Image:
    """Four-tick bob per creature, the way a strip would ship."""
    pad = 8
    cell = W + pad
    per = cell * 4
    im = Image.new("RGBA", (per, (H + pad) * len(BOARD)), c("#12101c"))
    for row, (name, fr) in enumerate(BOARD):
        for i in range(4):
            dy = (0, -1, -2, -1)[i]
            im.alpha_composite(fr, (i * cell + pad, row * (H + pad) + pad + dy))
    return im.resize((im.width * 3, im.height * 3), Image.NEAREST)


def main() -> int:
    OUT.mkdir(exist_ok=True)
    s = sheet()
    s.save(OUT / "monster_sketch.png")
    f = frames()
    f.save(OUT / "monster_frames.png")
    print("wrote", OUT / "monster_sketch.png", s.size)
    print("wrote", OUT / "monster_frames.png", f.size)
    return 0


if __name__ == "__main__":
    sys.exit(main())
