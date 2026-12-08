"""Robot monster candidates, 32x32, built to read as "mean but cute".

The recipe is deliberately mechanical, not organic:
  * big head, short stubby limbs          -> cute
  * eye takes a third of the face         -> cute
  * a brow plate cutting into the eye     -> mean
  * triangular steel teeth in the mouth   -> mean
  * rounded corners, rivets, antenna      -> clearly a machine

Every creature is drawn on the same 32x32 grid with the same four-step steel
ramp, and gets exactly one neon accent so a whole wave can share a colour.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / ".preview"
W = H = 32

# steel ramp, one ramp for every robot so a group looks like one production line
OUTL = (0x06, 0x07, 0x0D, 255)
DARK = (0x1B, 0x21, 0x31, 255)
MID = (0x3F, 0x4B, 0x69, 255)
LITE = (0x77, 0x88, 0xB4, 255)
HIGH = (0xC2, 0xCE, 0xEC, 255)
WHITE = (0xE8, 0xEE, 0xF8, 255)
VOID = (0x10, 0x12, 0x1C, 255)


def c(h: str, a: int = 255):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def ell(d, cx, cy, rx, ry, col):
    d.ellipse([cx - rx, cy - ry, cx + rx - 1, cy + ry - 1], fill=col)


def box(d, x0, y0, x1, y1, col):
    d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=col)


def rrect(d, x0, y0, x1, y1, r, col):
    d.rounded_rectangle([x0, y0, x1 - 1, y1 - 1], radius=r, fill=col)


def poly(d, pts, col):
    d.polygon(pts, fill=col)


def line(d, pts, col, w=1):
    d.line(pts, fill=col, width=w)


def px(d, x, y, col):
    d.point([x, y], fill=col)


def outline(img, col):
    alpha = img.split()[3].point(lambda v: 255 if v else 0)
    ring = ImageChops.subtract(alpha.filter(ImageFilter.MaxFilter(3)), alpha)
    layer = Image.new("RGBA", img.size, col)
    return Image.composite(layer, img, ring)


def glow_eye(d, cx, cy, r, acc, pupil=None):
    """A big round eye: dark socket, white sclera, hot iris, one catchlight."""
    ell(d, cx, cy, r + 1.2, r + 1.2, OUTL)
    ell(d, cx, cy, r, r, WHITE)
    ell(d, cx, cy, r * 0.62, r * 0.62, acc)
    if pupil:
        ell(d, cx, cy, r * 0.3, r * 0.3, pupil)
    px(d, cx - r * 0.35, cy - r * 0.4, WHITE)


def teeth(d, xs, y_top, h, up=True):
    """Steel triangles along a mouth line."""
    for x in xs:
        if up:
            poly(d, [(x, y_top + h), (x + 2, y_top + h), (x + 1, y_top)], WHITE)
        else:
            poly(d, [(x, y_top), (x + 2, y_top), (x + 1, y_top + h)], WHITE)


# --------------------------------------------------------------------------
# 1. roller - a ball with one huge eye and a brow plate jammed over it
# --------------------------------------------------------------------------
def roller():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    R = c("#ff3b5c")

    # stubby legs and boots
    box(d, 9, 26, 13, 32, DARK)
    box(d, 19, 26, 23, 32, DARK)
    box(d, 8, 30, 14, 32, MID)
    box(d, 18, 30, 24, 32, MID)

    # body
    ell(d, 16, 17, 12, 11.5, DARK)
    ell(d, 16, 17, 10.5, 10, MID)
    ell(d, 13, 13, 7, 6, LITE)
    ell(d, 10, 9, 2.6, 2, HIGH)

    glow_eye(d, 16, 15, 4.5, R, (0xFF, 0xB0, 0xBD, 255))

    # two brows bolted over the eye, inner ends dropped: the whole face changes
    poly(d, [(9, 8), (15, 10), (15, 13), (9, 11)], OUTL)
    poly(d, [(23, 8), (17, 10), (17, 13), (23, 11)], OUTL)
    px(d, 10, 8, HIGH)
    px(d, 22, 8, HIGH)

    # mouth: a dark slot with teeth hanging off the upper lip
    rrect(d, 11, 21, 21, 26, 2, OUTL)
    for x in (12, 15, 18):
        poly(d, [(x, 22), (x + 2, 22), (x + 1, 25.2)], WHITE)
    px(d, 12, 25, c("#ff8fa8"))
    px(d, 20, 25, c("#ff8fa8"))

    for x, y in ((6, 22), (26, 22), (8, 26), (24, 26)):
        px(d, x, y, HIGH)

    line(d, [(21, 6), (24, 2)], MID)
    ell(d, 24, 1.5, 1.5, 1.5, R)
    return outline(im, OUTL)


# --------------------------------------------------------------------------
# 2. buzz - box head, two slanted brows, a circular saw held overhead
# --------------------------------------------------------------------------
def buzz():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    A = c("#ff9a3c")

    box(d, 11, 25, 15, 32, DARK)
    box(d, 17, 25, 21, 32, DARK)
    box(d, 10, 29, 16, 32, MID)
    box(d, 16, 29, 22, 32, MID)

    # small torso under a huge head
    box(d, 12, 19, 20, 26, MID)
    box(d, 12, 19, 16, 26, LITE)
    line(d, [(13, 22), (19, 22)], DARK)

    # head
    rrect(d, 5, 3, 27, 20, 3, DARK)
    rrect(d, 6, 4, 26, 19, 3, MID)
    rrect(d, 7, 5, 20, 12, 2, LITE)
    box(d, 7, 5, 12, 8, HIGH)

    # slanted brows, inner ends low
    poly(d, [(6, 8), (15, 12), (15, 15), (6, 11)], OUTL)
    poly(d, [(26, 8), (17, 12), (17, 15), (26, 11)], OUTL)

    box(d, 9, 13, 14, 18, VOID)
    box(d, 10, 14, 13, 17, A)
    px(d, 10, 14, WHITE)
    box(d, 18, 13, 23, 18, VOID)
    box(d, 19, 14, 22, 17, A)
    px(d, 19, 14, WHITE)

    # mouth slot with a row of teeth
    rrect(d, 10, 17, 21, 21, 2, OUTL)
    for x in (10, 13, 16, 19):
        poly(d, [(x, 20), (x + 2, 20), (x + 1, 17.4)], WHITE)

    # arm + saw
    line(d, [(22, 3), (24, 8)], MID, 2)
    star = []
    for i in range(12):
        a = math.radians(i * 30 - 90)
        rad = 6.2 if i % 2 == 0 else 4.6
        star.append((25 + math.cos(a) * rad, 7 + math.sin(a) * rad))
    poly(d, star, HIGH)
    ell(d, 25, 7, 3.2, 3.2, LITE)
    ell(d, 25, 7, 1.4, 1.4, VOID)

    line(d, [(9, 3), (7, 0)], MID)
    px(d, 7, 0, A)
    return outline(im, OUTL)


# --------------------------------------------------------------------------
# 3. hoover - a wide duck-billed maw full of triangular teeth, tiny eyes
# --------------------------------------------------------------------------
def hoover():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    A = c("#28e0d0")
    MAW = c("#3c1626")

    # wheels
    ell(d, 9, 28, 3.5, 3.5, DARK)
    ell(d, 9, 28, 1.4, 1.4, HIGH)
    ell(d, 23, 28, 3.5, 3.5, DARK)
    ell(d, 23, 28, 1.4, 1.4, HIGH)

    # body, a rounded hood
    rrect(d, 4, 7, 28, 27, 7, DARK)
    rrect(d, 5, 8, 27, 26, 6, MID)
    rrect(d, 6, 9, 19, 18, 4, LITE)
    box(d, 6, 9, 13, 13, HIGH)

    # tiny close-set eyes above the maw
    for cx in (11, 19):
        box(d, cx - 2, 10, cx + 2, 14, VOID)
        box(d, cx - 1, 11, cx + 1, 13, A)
        px(d, cx - 1, 11, WHITE)

    # hose loop over the top
    line(d, [(26, 14), (29, 11), (27, 6), (22, 5)], DARK, 2)
    line(d, [(26, 14), (29, 11), (27, 6), (22, 5)], MID, 1)
    ell(d, 22, 5, 1.6, 1.6, DARK)
    px(d, 21, 4, A)

    # the maw
    rrect(d, 7, 16, 25, 25, 3, OUTL)
    rrect(d, 8, 17, 24, 24, 3, MAW)
    # upper and lower teeth, staggered so they interlock
    for x in (9, 13, 17, 21):
        poly(d, [(x, 17), (x + 2, 17), (x + 1, 21)], WHITE)
    for x in (11, 15, 19):
        poly(d, [(x, 24), (x + 2, 24), (x + 1, 21)], c("#c8d2e8"))
    px(d, 10, 23, c("#ff8fa8"))
    px(d, 22, 23, c("#ff8fa8"))
    return outline(im, OUTL)


# --------------------------------------------------------------------------
# 4. crowbot - a crouching machine cat, big ears, cable tail
# --------------------------------------------------------------------------
def crow():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    A = c("#d93bff")

    # legs, splayed like a cat about to pounce
    line(d, [(10, 24), (10, 30)], DARK, 2)
    line(d, [(13, 25), (14, 30)], DARK, 2)
    # hind legs fold back, so the pose is a crouch and not a table
    line(d, [(22, 24), (25, 27), (25, 31)], DARK, 2)
    line(d, [(25, 23), (28, 26), (28, 31)], DARK, 2)
    for x in (9, 14, 24, 27):
        box(d, x, 30, x + 3, 32, MID)

    # cable tail, curling up behind
    line(d, [(26, 21), (30, 19), (31, 14), (28, 11)], DARK, 2)
    line(d, [(26, 21), (30, 19), (31, 14), (28, 11)], MID, 1)
    ell(d, 28, 10, 1.8, 1.8, A)

    # body
    ell(d, 18, 21, 7.5, 5, DARK)
    ell(d, 18, 20.5, 6.5, 4, MID)
    ell(d, 17, 19, 4.5, 2.2, LITE)

    # head, oversized
    ell(d, 11, 14, 7.5, 7, DARK)
    ell(d, 11, 14, 6.2, 5.8, MID)
    ell(d, 9, 12, 4, 3.4, LITE)

    # ears, antennae with tips
    poly(d, [(6, 9), (5, 2), (11, 7)], DARK)
    poly(d, [(6.5, 9), (6, 4), (10, 7.5)], MID)
    px(d, 6, 3, A)
    poly(d, [(14, 7), (18, 2), (17, 9)], DARK)
    poly(d, [(14.5, 7), (17, 3), (16.5, 8.5)], MID)
    px(d, 17, 3, A)

    # eyes: vertical slits, the meanest shape there is
    for cx in (8, 14):
        box(d, cx - 2, 11, cx + 2, 17, VOID)
        box(d, cx - 1, 12, cx + 1, 16, A)
        box(d, cx - 0.5, 12, cx + 0.5, 15, (0x2A, 0x08, 0x36, 255))
        px(d, cx - 1, 12, WHITE)

    # muzzle: a small snout with two fangs
    rrect(d, 8, 17, 15, 20, 1, LITE)
    px(d, 9, 18, VOID)
    px(d, 13, 18, VOID)
    poly(d, [(9, 20), (10, 20), (9.5, 22)], WHITE)
    poly(d, [(12, 20), (13, 20), (12.5, 22)], WHITE)
    return outline(im, OUTL)


# --------------------------------------------------------------------------
# 5. hammer - a T-shaped head with one slit eye at each end
# --------------------------------------------------------------------------
def hammer():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    A = c("#a8ff3e")

    box(d, 12, 22, 16, 32, DARK)
    box(d, 17, 22, 21, 32, DARK)
    box(d, 11, 28, 17, 32, MID)
    box(d, 16, 28, 22, 32, MID)

    box(d, 13, 17, 19, 23, MID)
    box(d, 13, 17, 16, 23, LITE)

    # the hammer bar
    rrect(d, 1, 7, 31, 17, 4, DARK)
    rrect(d, 2, 8, 30, 16, 3, MID)
    rrect(d, 3, 8, 22, 12, 2, LITE)
    box(d, 3, 8, 9, 10, HIGH)
    # end caps, heavier than the shaft
    rrect(d, 1, 6, 8, 18, 3, LITE)
    rrect(d, 2, 7, 7, 10, 2, HIGH)
    rrect(d, 24, 6, 31, 18, 3, DARK)
    rrect(d, 25, 7, 30, 17, 2, MID)
    line(d, [(25, 8), (30, 8)], LITE)
    # struck faces on both ends
    box(d, 1, 9, 2, 15, HIGH)
    box(d, 30, 9, 31, 15, LITE)

    # eyes at both ends: narrow slits
    for x0, acc in ((3, A), (25, A)):
        box(d, x0, 9, x0 + 4, 15, VOID)
        box(d, x0 + 1, 10, x0 + 3, 14, acc)
        px(d, x0 + 1, 10, WHITE)

    # central mouth, a wide slot with teeth on the upper lip
    rrect(d, 11, 11, 22, 16, 2, OUTL)
    for x in (11, 14, 17, 20):
        poly(d, [(x, 15), (x + 2, 15), (x + 1, 12.4)], WHITE)
    line(d, [(13, 13), (19, 13)], c("#ff6a8a"))

    for x, y in ((10, 4), (22, 4), (10, 20), (22, 20)):
        px(d, x, y, HIGH)
    return outline(im, OUTL)


# --------------------------------------------------------------------------
# 6. boom - a speaker cabinet, the cone doubles as a mouth full of teeth
# --------------------------------------------------------------------------
def boom():
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    A = c("#28e0d0")
    CONE = c("#2b1a30")

    box(d, 9, 26, 13, 32, DARK)
    box(d, 19, 26, 23, 32, DARK)
    box(d, 8, 30, 14, 32, MID)
    box(d, 18, 30, 24, 32, MID)

    # cabinet
    rrect(d, 4, 7, 28, 28, 3, DARK)
    rrect(d, 5, 8, 27, 27, 3, MID)
    rrect(d, 6, 9, 16, 18, 2, LITE)
    box(d, 6, 9, 10, 12, HIGH)

    # carry handle
    d.arc([10, 2, 22, 12], 180, 360, fill=DARK, width=2)
    d.arc([10, 2, 22, 12], 180, 360, fill=MID, width=1)

    # eyes on the top corners, clear of the cone
    for cx in (8, 24):
        box(d, cx - 2, 11, cx + 2, 15, VOID)
        box(d, cx - 1, 12, cx + 1, 14, A)
        px(d, cx - 1, 12, WHITE)

    # cone: concentric rings, the innermost is the hot core
    for r, col in ((8, OUTL), (7, DARK), (5.5, c("#5a4466")), (4.2, CONE)):
        ell(d, 16, 21, r, r, col)
    # six big teeth hanging off the outer ring
    for i in range(6):
        a = math.radians(i * 60 + 30)
        tx = 16 + math.cos(a) * 7
        ty = 21 + math.sin(a) * 7
        poly(d, [(tx - 1.6, ty - 1.6), (tx + 1.6, ty - 1.6), (tx, ty + 2.2)], WHITE)
    ell(d, 16, 21, 3.2, 3.2, DARK)
    ell(d, 16, 21, 2.2, 2.2, c("#ffe666"))
    ell(d, 15, 20, 0.9, 0.9, WHITE)

    # rivets
    for x, y in ((6, 24), (26, 24), (6, 26), (26, 26), (16, 8)):
        px(d, x, y, HIGH)
    return outline(im, OUTL)


BOARD = [
    ("roller", roller()),
    ("buzz", buzz()),
    ("hoover", hoover()),
    ("crowbot", crow()),
    ("hammer", hammer()),
    ("boom", boom()),
]

SCALE = 7
PAD = 16


def sheet():
    cols = 6
    cell = W * SCALE + PAD
    im = Image.new("RGBA", (cell * cols + PAD, cell + 30), c("#12101c"))
    d = ImageDraw.Draw(im)
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/consola.ttf", 14)
    except OSError:
        font = ImageFont.load_default()
    for i, (name, fr) in enumerate(BOARD):
        big = fr.resize((W * SCALE, H * SCALE), Image.NEAREST)
        x = PAD + i * cell
        y = 12
        im.alpha_composite(big, (x, y))
        d.text((x, y + H * SCALE + 4), name, fill=c("#9c92b8"), font=font)
        d.rectangle([x - 1, y - 1, x + W * SCALE, y + H * SCALE], outline=c("#2c2048"))
    return im


def frames():
    pad = 6
    cell = W + pad
    im = Image.new("RGBA", (cell * 4, (H + pad) * len(BOARD)), c("#12101c"))
    for row, (name, fr) in enumerate(BOARD):
        for i in range(4):
            dy = (0, -1, -2, -1)[i]
            im.alpha_composite(fr, (i * cell + 2, row * (H + pad) + 2 + dy))
    return im.resize((im.width * 4, im.height * 4), Image.NEAREST)


def main() -> int:
    OUT.mkdir(exist_ok=True)
    s = sheet()
    s.save(OUT / "robot_sketch.png")
    f = frames()
    f.save(OUT / "robot_frames.png")
    print("wrote", OUT / "robot_sketch.png", s.size)
    print("wrote", OUT / "robot_frames.png", f.size)
    return 0


if __name__ == "__main__":
    sys.exit(main())
