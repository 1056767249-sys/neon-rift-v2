"""Boss candidates: neon machines, hand-pixeled on an 80x80 grid.

The trash robots live on 32x32 and are blown up 3x, so their pixels are 3 screen
pixels wide.  Bosses must sit on the *same* pixel grid or they read as a
different game, so these are drawn 80x80 and also blown up 3x: 240px of art,
about 182px of body once the actor path scales them down.

Same house rules as the trash: four-step steel ramp, 1px dark contour, big head,
a brow plate cutting into the eye, triangular steel teeth -- plus one saturated
neon per boss, because a boss is the one thing on screen allowed to glow.

Each boss keeps the job its old sprite had, so the fight does not change:
  bell    winged bell, an eye in the bell mouth      -> floating siege bell
  monitor CRT on crab legs                          -> wide console on six legs
  wraith  hooded swordsman with a light blade        -> blade arm, armoured rags
  crown   bone priest under a crown of skulls        -> a crown of small heads
  veil    cloaked figure in permanent rain           -> hooded shroud, rain
"""

from __future__ import annotations

import math
import sys
from collections import namedtuple
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / ".preview"
W = H = 80
FOOT = 76

OUTL = (0x06, 0x07, 0x0D, 255)
DARK = (0x1B, 0x21, 0x31, 255)
MID = (0x3F, 0x4B, 0x69, 255)
LITE = (0x77, 0x88, 0xB4, 255)
HIGH = (0xC2, 0xCE, 0xEC, 255)
WHITE = (0xE8, 0xEE, 0xF8, 255)
VOID = (0x0A, 0x0C, 0x14, 255)


def c(h: str, a: int = 255):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def ell(d, cx, cy, rx, ry, col):
    d.ellipse([cx - rx, cy - ry, cx + rx - 1, cy + ry - 1], fill=col)


def box(d, x0, y0, x1, y1, col):
    if x1 > x0 and y1 > y0:
        d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=col)


def rrect(d, x0, y0, x1, y1, r, col):
    d.rounded_rectangle([x0, y0, x1 - 1, y1 - 1], radius=r, fill=col)


def poly(d, pts, col):
    d.polygon(pts, fill=col)


def line(d, pts, col, w=1):
    d.line(pts, fill=col, width=w)


def px(d, x, y, col):
    d.point([x, y], fill=col)


def outline(img, col=OUTL):
    alpha = img.split()[3].point(lambda v: 255 if v else 0)
    ring = ImageChops.subtract(alpha.filter(ImageFilter.MaxFilter(3)), alpha)
    layer = Image.new("RGBA", img.size, col)
    return Image.composite(layer, img, ring)


def glow_eye(d, cx, cy, r, acc, pupil=None, sclera=None):
    ell(d, cx, cy, r + 1.5, r + 1.5, OUTL)
    ell(d, cx, cy, r, r, sclera or WHITE)
    ell(d, cx, cy, r * 0.74, r * 0.74, acc)
    if pupil:
        ell(d, cx, cy, r * 0.24, r * 0.26, pupil)
    px(d, cx - r * 0.45, cy - r * 0.5, WHITE)
    px(d, cx - r * 0.45 + 1, cy - r * 0.5, WHITE)


def hexagon(d, cx, cy, r, col):
    pts = []
    for i in range(6):
        a = math.radians(60 * i - 90)
        pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r))
    poly(d, pts, col)


def teeth_row(d, x0, x1, y, h, up=False, col=WHITE, step=4):
    x = x0
    while x + 2 <= x1:
        if up:
            poly(d, [(x, y), (x + 2, y), (x + 1, y - h)], col)
        else:
            poly(d, [(x, y), (x + 2, y), (x + 1, y + h)], col)
        x += step


def bloom(im, radius=2.2, amount=0.55):
    """Neon spill: blur only the bright pixels, then screen them back on.

    Done at 80x80 before the 3x blow-up, so the glow carries the same chunky
    pixel grid as everything else instead of turning into a smooth halo.
    """
    rgb = im.convert("RGB")
    lum = rgb.convert("L")
    mask = lum.point(lambda v: 255 if v > 120 else 0)
    bright = Image.composite(rgb, Image.new("RGB", im.size, (0, 0, 0)), mask)
    glow = bright.filter(ImageFilter.GaussianBlur(radius))
    if amount < 1.0:
        glow = Image.eval(glow, lambda v: int(v * amount))
    out = ImageChops.screen(rgb, glow).convert("RGBA")
    out.putalpha(im.split()[3])
    return out


def rivets(d, pts, col=HIGH):
    for x, y in pts:
        px(d, x, y, col)


# ---------------------------------------------------------------- bell
def draw_bell(d, acc):
    """A siege bell that floats on a ring of violet thrust."""
    P = c("#B05CFF")
    P2 = c("#6A22C8")
    P3 = c("#E8B8FF")
    CAV = c("#2A1240")          # bell cavity: dark violet, so white reads on it

    # --- wings first, behind the bell: three long vanes a side, fanned out
    vanes = ((26, 22, 12, 12, 6, 20, MID, LITE),
             (25, 32, 7, 30, 4, 40, DARK, MID),
             (24, 44, 9, 48, 11, 58, MID, LITE))
    for side in (-1, 1):
        def mx(x):
            return x if side < 0 else 80 - x
        for ax, ay, bx, by, cx2, cy2, col, edge in vanes:
            poly(d, [(mx(ax), ay), (mx(bx), by), (mx(cx2), cy2), (mx(ax), ay + 10)], col)
            poly(d, [(mx(ax), ay), (mx(bx), by), (mx(bx + 3), by + 2), (mx(ax), ay + 3)], edge)
            px(d, mx(cx2), cy2, P)

    # --- bell body: a real bell curve, narrow at the crown, bulging at the
    #     waist, then flaring hard into the lip
    left = [(32, 20), (27, 25), (24, 31), (23, 38), (21, 44), (17, 50)]
    for side in (-1, 1):
        def mx(x):
            return x if side < 0 else 80 - x
        poly(d, [(mx(32), 20)] + [(mx(x), y) for x, y in left[1:]] +
             [(mx(17), 51)] + [(mx(x), 51) for x, y in left[1:]][::-1], MID)
    # barrel: a lit band down the front-left, a dark band down the right
    poly(d, [(32, 20), (26, 26), (23, 33), (22, 41), (19, 49), (26, 49), (28, 40), (29, 32), (34, 23)], LITE)
    poly(d, [(30, 21), (30, 48), (34, 48), (36, 24)], HIGH)
    poly(d, [(50, 20), (55, 26), (58, 33), (59, 41), (62, 49), (56, 49), (53, 40), (52, 32), (47, 23)], DARK)

    # --- lip: a thick flared band
    poly(d, [(20, 47), (60, 47), (60, 50), (20, 50)], HIGH)
    poly(d, [(20, 50), (60, 50), (58, 54), (22, 54)], MID)
    poly(d, [(20, 47), (60, 47), (59, 48), (21, 48)], WHITE)
    line(d, [(23, 54), (57, 54)], P)

    # --- dome cap
    ell(d, 40, 21, 16, 8, MID)
    ell(d, 40, 20, 13, 6, LITE)
    ell(d, 40, 19, 9, 4, HIGH)
    poly(d, [(31, 14), (49, 14), (47, 20), (33, 20)], DARK)
    # hanger: one cast ring on a narrow base
    box(d, 36, 12, 45, 15, DARK)
    box(d, 36, 12, 45, 13, MID)
    ell(d, 40, 6, 6.0, 5.2, OUTL)
    ell(d, 40, 6, 4.4, 3.6, MID)
    ell(d, 40, 6, 2.6, 2.0, (0, 0, 0, 0))
    px(d, 37, 4, HIGH)

    # --- eye window: a tall slot sunk into the bell face
    rrect(d, 29, 22, 52, 46, 6, OUTL)
    rrect(d, 30, 23, 51, 45, 5, CAV)
    # a lens, not a face: steel mount, white barrel, violet iris, black pupil
    ell(d, 40, 34, 9.6, 9.6, OUTL)
    ell(d, 40, 34, 8.8, 8.8, DARK)
    ell(d, 40, 34, 7.6, 7.6, WHITE)
    ell(d, 40, 34, 5.4, 5.4, P)
    ell(d, 40, 34, 2.6, 2.8, VOID)
    ell(d, 40, 34, 1.2, 1.4, P3)
    px(d, 37, 30, WHITE)
    px(d, 37, 31, WHITE)

    # --- brow plate, one piece dipped in the middle, sitting on the window top
    poly(d, [(27, 20), (53, 20), (52, 25), (41, 27), (39, 27), (28, 25)], DARK)
    poly(d, [(27, 20), (53, 20), (52, 22), (28, 22)], HIGH)

    # --- teeth hanging from the window's lower rim
    teeth_row(d, 33, 50, 43, 3, up=True, step=5)

    # --- bell mouth: a dark band with a row of hanging fangs
    box(d, 21, 54, 60, 62, CAV)
    box(d, 21, 54, 60, 56, DARK)
    for i, x in enumerate((26, 33, 40, 47, 54)):
        h = 5 if i in (1, 3) else 4
        poly(d, [(x, 55), (x + 3, 55), (x + 1.5, 55 + h)], WHITE)
    line(d, [(22, 61), (59, 61)], P2)

    # --- floating ring under the bell
    ell(d, 40, 68, 16, 5, OUTL)
    ell(d, 40, 68, 14, 4, P2)
    ell(d, 40, 68, 10, 3, P)
    ell(d, 40, 68, 6, 2, P3)
    for sx, sy, sz in ((20, 73, 3), (40, 75, 3), (60, 73, 3)):
        poly(d, [(sx, sy - sz), (sx + sz, sy), (sx, sy + sz), (sx - sz, sy)], DARK)
        px(d, sx, sy, P)

    rivets(d, [(23, 24), (57, 24), (18, 50), (62, 50)])


# ---------------------------------------------------------------- monitor
def draw_monitor(d, acc):
    """A wide console on six crab legs; the screen is the face."""
    A = c("#28E0D0")
    A2 = c("#0E5A58")
    A3 = c("#A8FFF6")

    # --- legs first: three per side, knee out, foot flat
    for side in (-1, 1):
        for i, (bx, kx, fx) in enumerate(((18, 4, 10), (28, 12, 18), (38, 22, 28))):
            bx = 40 + side * (40 - bx)
            kx = 40 + side * (40 - kx)
            fx = 40 + side * (40 - fx)
            top = 50 + i * 2
            line(d, [(bx, top), (kx, 62)], DARK, 3)
            line(d, [(kx, 62), (fx, 72)], DARK, 3)
            ell(d, kx, 62, 3, 3, MID)            # knee joint
            px(d, kx, 62, A)                     # a single knee lamp
            box(d, fx - 3, 72, fx + 4, 75, MID)  # foot

    # --- chassis under the screen
    poly(d, [(22, 42), (58, 42), (54, 58), (26, 58)], DARK)
    poly(d, [(22, 42), (34, 42), (32, 58), (26, 58)], MID)
    # port strip
    box(d, 28, 48, 52, 54, VOID)
    for x in (29, 33, 37, 41, 45, 49):
        px(d, x, 50, A)
        px(d, x, 52, A2)
    # vents
    for y in (44, 46):
        line(d, [(24, y), (30, y)], DARK)
        line(d, [(50, y), (56, y)], DARK)

    # --- antennae
    line(d, [(14, 16), (7, 3)], MID, 2)
    px(d, 6, 2, A)
    line(d, [(66, 16), (73, 3)], MID, 2)
    px(d, 74, 2, A)

    # --- bezel
    rrect(d, 10, 12, 70, 46, 4, DARK)
    rrect(d, 11, 13, 69, 45, 3, MID)
    box(d, 11, 13, 69, 15, LITE)
    box(d, 11, 13, 14, 45, LITE)
    box(d, 66, 14, 69, 45, DARK)
    # bezel bolts
    rivets(d, [(13, 14), (66, 14), (13, 43), (66, 43)])

    # --- tube
    box(d, 14, 16, 66, 44, VOID)
    box(d, 14, 16, 66, 18, A2)
    # scanlines
    for y in range(19, 43, 4):
        line(d, [(15, y), (65, y)], c("#123E42"))

    # --- the face: one big round eye, one saw-tooth mouth
    glow_eye(d, 40, 29, 9.0, A, VOID)
    line(d, [(16, 26), (26, 26)], A, 2)
    line(d, [(54, 26), (64, 26)], A, 2)
    # mouth: a dark slot with steel teeth, tilted at the corners
    rrect(d, 28, 37, 53, 42, 2, OUTL)
    teeth_row(d, 30, 51, 39, 4, up=True, step=4)
    px(d, 40, 41, A)

    # screen bloom along the bezel
    line(d, [(15, 16), (65, 16)], A3)


# ---------------------------------------------------------------- wraith
def draw_wraith(d, acc):
    """A tall thin frame under armoured rags, one arm ending in a light blade."""
    A = c("#7FE8FF")
    A2 = c("#1E6A9E")
    A3 = c("#E8FBFF")

    # --- skirt: five plates fanned from the waist ring all the way to the
    #     floor, each a wedge, so the hem is one ragged shape and not trousers
    fans = ((34, 49, 25, 63, 72, MID),
            (40, 49, 33, 51, 75, DARK),
            (31, 49, 22, 33, 74, DARK),
            (45, 49, 50, 59, 73, MID),
            (37, 49, 39, 43, 70, MID))
    for wx, wy, bl, br, by, col in fans:
        poly(d, [(wx - 3, wy), (wx + 3, wy), (br, by), (bl, by)], col)
        # lit left edge of each plate
        poly(d, [(wx - 3, wy), (wx - 1, wy), (bl + 2, by), (bl, by)], LITE if col is MID else c("#2A3244"))
        # torn hem
        poly(d, [(bl + 1, by - 1), (bl + 4, by - 7), (bl + 6, by - 1)], (0, 0, 0, 0))
    for x, y in ((25, 70), (39, 72), (52, 70)):
        px(d, x, y, A)

    # --- toes only: a thin strip of boot showing under the hem
    box(d, 30, 75, 36, 77, DARK)
    box(d, 48, 75, 54, 77, DARK)
    box(d, 29, 76, 37, 78, MID)
    box(d, 47, 76, 55, 78, MID)

    # --- torso: narrow, tall, with a chest plate
    poly(d, [(32, 26), (48, 26), (49, 40), (46, 48), (34, 48), (31, 40)], MID)
    poly(d, [(32, 26), (37, 26), (36, 48), (34, 48), (31, 40)], LITE)
    poly(d, [(46, 26), (48, 26), (49, 40), (46, 48), (45, 48)], DARK)
    # chest vent, three slots
    for y in (31, 34, 37):
        line(d, [(37, y), (43, y)], DARK)
    line(d, [(36, 28), (44, 28)], HIGH)
    px(d, 40, 40, A)

    # --- waist ring, then the skirt hangs from it
    poly(d, [(33, 46), (47, 46), (48, 51), (32, 51)], DARK)
    line(d, [(33, 47), (47, 47)], LITE)

    # --- shoulders: wide angular pauldrons, so the head looks small
    poly(d, [(31, 25), (20, 28), (18, 36), (31, 34)], LITE)
    poly(d, [(31, 25), (20, 28), (20, 30), (31, 28)], HIGH)
    poly(d, [(49, 25), (60, 28), (62, 36), (49, 34)], DARK)
    poly(d, [(49, 25), (60, 28), (60, 30), (49, 28)], MID)
    for cx in (25, 55):
        ell(d, cx, 32, 3.4, 3.4, OUTL)
        px(d, cx, 32, A)

    # --- head: a plain cube with one horizontal slit, on a short neck
    box(d, 35, 22, 46, 26, DARK)
    box(d, 33, 10, 48, 23, MID)
    box(d, 33, 10, 48, 12, LITE)
    box(d, 33, 10, 35, 23, LITE)
    box(d, 45, 11, 48, 23, DARK)
    box(d, 34, 13, 47, 20, VOID)
    line(d, [(36, 16), (45, 16)], A, 2)
    px(d, 36, 15, A3)
    px(d, 45, 15, A3)
    # jaw slots
    for x in (37, 40, 43):
        line(d, [(x, 21), (x, 22)], A2)
    rivets(d, [(34, 11), (47, 11)])

    # --- blade arm, right: shoulder -> elbow -> fist, blade off the fist
    line(d, [(62, 34), (67, 42), (66, 50)], MID, 3)
    ell(d, 67, 42, 3.4, 3.4, DARK)
    px(d, 67, 42, A2)
    ell(d, 66, 51, 3.6, 3.6, DARK)
    # blade: a straight edge, chisel tip, one hot line down the spine
    poly(d, [(65, 50), (71, 52), (80, 24), (78, 16)], A2)
    poly(d, [(66, 50), (70, 51), (78, 24), (77, 19)], A)
    line(d, [(68, 48), (77, 21)], A3)
    poly(d, [(78, 16), (80, 24), (77, 19)], A3)
    # crossguard
    box(d, 63, 49, 71, 51, MID)
    line(d, [(63, 49), (71, 49)], HIGH)

    # --- claw arm, left: three separate fingers off a palm disc
    line(d, [(18, 34), (13, 44), (15, 52)], MID, 3)
    ell(d, 13, 44, 3.4, 3.4, DARK)
    px(d, 13, 44, A2)
    ell(d, 15, 53, 4.0, 3.4, DARK)
    ell(d, 15, 53, 2.2, 2.0, MID)
    for tx, ty in ((8, 60), (15, 61), (22, 59)):
        line(d, [(15, 54), (tx, ty)], LITE, 2)
        line(d, [(tx, ty), (tx + (1 if tx > 15 else -1), ty + 3)], HIGH, 1)


# ---------------------------------------------------------------- crown
def draw_crown(d, acc):
    """A cabinet wearing a crown of teeth, standing on four braced arms.

    The first two drafts hung five little heads off the shoulders and read as a
    robot with batteries taped to its head.  A crown has to be *part* of the
    head, so here the crown is five steel teeth growing straight out of the
    cabinet lid, with the neon showing through the gaps between them.
    """
    A = c("#FF4FD2")
    A2 = c("#7C1466")
    A3 = c("#FFC2F0")
    MOUTH = c("#3A0A2E")

    # --- arms: two per side, hydraulics with a visible elbow, planted on the floor
    arms = ((21, 43, 9, 54, 15, 73), (23, 54, 13, 63, 20, 75),
            (59, 43, 71, 54, 65, 73), (57, 54, 67, 63, 60, 75))
    for ax, ay, ex, ey, hx, hy in arms:
        line(d, [(ax, ay), (ex, ey), (hx, hy)], OUTL, 5)
        line(d, [(ax, ay), (ex, ey), (hx, hy)], MID, 3)
        line(d, [(ax, ay), (ex, ey)], LITE, 1)
        ell(d, ex, ey, 4.6, 4.6, OUTL)
        ell(d, ex, ey, 3.4, 3.4, LITE)
        ell(d, ex, ey, 1.4, 1.4, A)
        # foot pad
        box(d, hx - 4, hy - 1, hx + 5, hy + 3, DARK)
        box(d, hx - 4, hy + 2, hx + 5, hy + 3, MID)

    # --- crown teeth: five spikes off the cabinet lid, tallest in the middle
    teeth = ((20, 27, 26), (28, 35, 18), (36, 43, 13), (44, 51, 18), (52, 59, 26))
    for x0, x1, ytop in teeth:
        mid = (x0 + x1) // 2
        poly(d, [(x0, 37), (x1, 37), (x1 - 1, ytop + 6), (mid, ytop), (x0 + 1, ytop + 6)], MID)
        poly(d, [(x0, 37), (x0 + 3, 37), (x0 + 2, ytop + 8), (mid - 1, ytop + 3)], LITE)
        poly(d, [(x1 - 1, 37), (x1, 37), (x1 - 1, ytop + 6), (mid + 1, ytop + 3)], DARK)
        px(d, mid, ytop + 1, HIGH)
        px(d, mid - 1, ytop + 2, HIGH)
    # neon leaking out of the gaps between teeth
    for i, x in enumerate((27, 35, 43, 51)):
        top = (18, 13, 18, 26)[i] + 4
        line(d, [(x, 35), (x, top + 3)], A2)
        px(d, x, top + 4, A)
    # lid band the teeth are welded to
    poly(d, [(19, 36), (61, 36), (61, 39), (19, 39)], DARK)
    line(d, [(20, 36), (60, 36)], HIGH)
    for x in (22, 32, 42, 52, 58):
        px(d, x, 38, A2)

    # --- cabinet
    rrect(d, 20, 39, 60, 66, 7, MID)
    rrect(d, 20, 39, 30, 66, 7, LITE)
    rrect(d, 54, 40, 60, 66, 5, DARK)
    box(d, 20, 39, 60, 42, LITE)
    # side vents
    for y in (46, 50, 54):
        line(d, [(21, y), (26, y)], DARK)
        line(d, [(54, y), (59, y)], DARK)

    # --- face: two round eyes, a brow bar over them, a saw mouth
    glow_eye(d, 32, 49, 7.0, A, VOID)
    glow_eye(d, 48, 49, 7.0, A, VOID)
    poly(d, [(21, 41), (59, 41), (58, 44), (22, 44)], DARK)
    rrect(d, 29, 55, 51, 61, 2, OUTL)
    rrect(d, 30, 56, 50, 60, 1, MOUTH)
    teeth_row(d, 31, 49, 56, 4, up=True, step=4)
    px(d, 40, 61, A)

    # --- hip armour
    poly(d, [(21, 63), (59, 63), (56, 70), (24, 70)], DARK)
    line(d, [(22, 64), (58, 64)], LITE)

    # --- chest core between the arms
    ell(d, 40, 54, 4.2, 3.6, OUTL)
    ell(d, 40, 54, 2.8, 2.2, A)
    ell(d, 40, 54, 1.2, 0.9, A3)

    # --- short feet under the hip plate
    box(d, 28, 69, 36, 75, DARK)
    box(d, 44, 69, 52, 75, DARK)
    box(d, 26, 74, 37, 76, MID)
    box(d, 43, 74, 54, 76, MID)
    px(d, 32, 71, A)
    px(d, 48, 71, A)


# ---------------------------------------------------------------- veil
def draw_veil(d, acc):
    """A shroud of layered armour plates, floating, lit only by a vertical seam.

    Plain tent-shape failed: a single triangle reads as a garbage bag.  Layers
    are what sell a shroud -- hood, shoulder mantles, a skirt of torn plates,
    each overlapping the one below so the light only leaks at the seams.
    """
    A = c("#9CFF5A")
    A2 = c("#2E6A18")
    A3 = c("#E4FFC8")
    SKIN = c("#1A3410")

    # --- rain behind everything, thin and broken
    for x, y0, y1 in ((13, 3, 11), (20, 9, 17), (26, 0, 7), (32, 5, 13),
                      (47, 7, 15), (54, 0, 8), (60, 10, 18), (67, 4, 12),
                      (71, 16, 25), (9, 20, 29)):
        line(d, [(x, y0), (x - 1, y1)], c("#3E7030", 140))

    # --- skirt: five torn plates, each with a single leak at the hem
    fans = ((24, 56, 14, 78, MID), (32, 58, 24, 34, LITE),
            (40, 58, 33, 47, MID), (48, 58, 45, 56, LITE),
            (56, 56, 62, 76, MID))
    for wx, wy, bl, br, col in fans:
        hgt = 72 + (br % 3)
        poly(d, [(wx - 5, wy), (wx + 5, wy), (br, hgt), (bl, hgt - 2)], col)
        if col is MID:
            poly(d, [(wx - 5, wy), (wx - 2, wy), (bl, hgt - 2), (bl + 3, hgt - 3)], c("#2A3444"))
        poly(d, [(bl + 2, hgt - 2), (bl + 5, hgt - 9), (bl + 7, hgt - 2)], (0, 0, 0, 0))

    # --- shoulder mantles, wide so the hood looks small and mean
    poly(d, [(18, 26), (34, 24), (34, 36), (16, 38)], DARK)
    poly(d, [(18, 26), (34, 24), (34, 27), (18, 29)], LITE)
    poly(d, [(62, 26), (46, 24), (46, 36), (64, 38)], DARK)
    poly(d, [(62, 26), (46, 24), (46, 27), (61, 29)], MID)

    # --- shroud body: a curved wall, lit on the left, shaded on the right
    poly(d, [(32, 24), (48, 24), (56, 40), (58, 58), (22, 58), (24, 40)], MID)
    poly(d, [(32, 24), (37, 24), (36, 58), (22, 58), (24, 40)], LITE)
    poly(d, [(46, 24), (48, 24), (56, 40), (58, 58), (50, 58), (50, 40)], DARK)
    # panel seams, one per plate edge
    line(d, [(30, 28), (26, 57)], DARK)
    line(d, [(50, 28), (54, 57)], DARK)
    for y in (44, 50):
        line(d, [(23, y), (29, y)], DARK)
        line(d, [(52, y), (58, y)], DARK)

    # --- hood: a deep funnel, and the cavity behind it
    poly(d, [(40, 8), (52, 20), (49, 34), (31, 34), (28, 20)], MID)
    poly(d, [(40, 8), (31, 20), (31, 30), (35, 30), (36, 20)], LITE)
    poly(d, [(48, 16), (52, 20), (49, 34), (45, 34), (46, 20)], DARK)
    poly(d, [(40, 12), (48, 21), (45, 36), (35, 36), (32, 21)], SKIN)
    poly(d, [(40, 14), (45, 22), (43, 35), (37, 35), (35, 22)], VOID)

    # --- the one lit thing: a slit pupil, not a tube.  Widest at the middle,
    #     tapering to a point at both ends so it reads as an eye.
    poly(d, [(40, 20), (43, 25), (43, 32), (40, 37), (37, 32), (37, 25)], A2)
    poly(d, [(40, 22), (42, 26), (42, 31), (40, 35), (38, 31), (38, 26)], A)
    poly(d, [(40, 24), (41, 27), (41, 30), (40, 33), (39, 30), (39, 27)], A3)
    # brow shadow over the top of the seam
    poly(d, [(33, 18), (48, 18), (46, 23), (34, 23)], OUTL)

    # --- teeth in the shadow under the pupil
    for x in (35, 38, 41, 44):
        poly(d, [(x, 39), (x + 2, 39), (x + 1, 42)], WHITE)
    # jaw plate
    box(d, 34, 37, 46, 40, OUTL)
    line(d, [(35, 39), (45, 39)], A2)

    # --- it floats: one ember under the hem, no feet
    ell(d, 40, 70, 10, 2, c("#16300E", 190))
    px(d, 40, 70, A2)

    rivets(d, [(20, 28), (60, 28)], A3)


# ---------------------------------------------------------------- rail
def draw_rail(d, acc):
    """A quadruped whose mouth *is* the rail gun: two jaws, one coil, one eye.

    The first draft read as a locomotive with legs because the barrel sat on
    top of a face-less cab.  Here the upper and lower rails become the upper
    and lower jaws, teeth grow off both, and the eye sits on the hinge behind
    them, aiming down its own barrel.
    """
    A = c("#FFA23C")
    A2 = c("#8A4A0E")
    A3 = c("#FFE0A8")
    RUST = c("#4A3220")

    # --- legs behind everything: four thick legs, knees at 62, pads on the floor
    for bx, kx, fx in ((18, 14, 10), (30, 26, 30), (50, 54, 58), (62, 68, 72)):
        line(d, [(bx, 50), (kx, 62), (fx, 76)], OUTL, 6)
        line(d, [(bx, 50), (kx, 62), (fx, 76)], MID, 4)
        line(d, [(kx, 62), (fx, 76)], DARK, 2)
        ell(d, kx, 62, 3.4, 3.4, OUTL)
        ell(d, kx, 62, 2.4, 2.4, LITE)
        px(d, kx, 62, A)
        box(d, fx - 4, 74, fx + 5, 77, DARK)
        box(d, fx - 4, 76, fx + 5, 77, MID)

    # --- chassis under the jaws
    poly(d, [(12, 44), (64, 42), (68, 50), (66, 58), (14, 58)], MID)
    poly(d, [(12, 44), (26, 43), (28, 58), (14, 58)], LITE)
    poly(d, [(60, 44), (64, 42), (68, 50), (66, 58), (58, 58)], DARK)
    poly(d, [(12, 44), (56, 43), (56, 46), (12, 47)], HIGH)
    poly(d, [(15, 52), (65, 52), (64, 58), (16, 58)], OUTL)
    for x in (19, 30, 41, 52):
        box(d, x, 53, x + 4, 57, A2)
    px(d, 23, 55, A)
    px(d, 60, 55, A)

    # --- upper jaw: the top rail, lit along its face
    poly(d, [(2, 24), (48, 20), (58, 24), (58, 33), (2, 33)], MID)
    poly(d, [(2, 24), (48, 20), (48, 23), (2, 26)], HIGH)
    poly(d, [(2, 28), (50, 25), (50, 27), (2, 30)], LITE)
    # --- lower jaw
    poly(d, [(2, 38), (56, 38), (56, 46), (6, 46)], MID)
    poly(d, [(2, 38), (56, 38), (56, 40), (2, 40)], LITE)
    poly(d, [(40, 40), (56, 40), (56, 46), (40, 46)], DARK)

    # --- mouth cavity between the jaws, with the charge glowing in the throat
    box(d, 4, 33, 56, 38, VOID)
    box(d, 40, 34, 56, 37, A2)
    line(d, [(44, 35), (55, 35)], A)
    line(d, [(50, 36), (55, 36)], A3)
    for x in (8, 14, 20, 26, 32):
        poly(d, [(x, 33), (x + 3, 33), (x + 1.5, 37)], WHITE)
    for x in (11, 17, 23, 29):
        poly(d, [(x, 38), (x + 3, 38), (x + 1.5, 35)], c("#C8D2E8"))

    # --- muzzle prongs and the bead of charge held between them
    poly(d, [(0, 24), (4, 25), (4, 31), (1, 31)], DARK)
    poly(d, [(0, 40), (4, 40), (4, 46), (1, 46)], DARK)
    px(d, 2, 32, A3)
    line(d, [(2, 33), (2, 36)], A)

    # --- hinge block at the back of the jaws, and the eye that aims them
    rrect(d, 48, 18, 68, 42, 4, MID)
    rrect(d, 50, 20, 66, 40, 3, DARK)
    for y in (24, 28, 32, 36):
        line(d, [(51, y), (65, y)], A2)
    ell(d, 58, 28, 6.4, 6.4, OUTL)
    ell(d, 58, 28, 5.4, 5.4, WHITE)
    ell(d, 58, 28, 3.8, 3.8, A)
    ell(d, 58, 28, 1.6, 1.7, VOID)
    px(d, 56, 25, WHITE)
    poly(d, [(49, 19), (69, 21), (68, 26), (58, 24), (49, 25)], DARK)
    poly(d, [(49, 19), (69, 21), (68, 22), (49, 20)], HIGH)

    # --- exhaust stack on the hinge: the rear end needs a silhouette, and a
    #     stub sticking out of the side read as a handle
    rrect(d, 58, 8, 68, 19, 2, DARK)
    box(d, 58, 8, 68, 11, MID)
    box(d, 59, 9, 67, 11, LITE)
    line(d, [(60, 13), (66, 13)], OUTL)
    line(d, [(60, 16), (66, 16)], OUTL)
    px(d, 63, 7, A2)
    px(d, 63, 6, A3)
    rivets(d, [(49, 20), (66, 20), (49, 41), (66, 41)])


# ---------------------------------------------------------------- hive
def draw_hive(d, acc):
    """A floating hive: a panelled hex shell, one round eye, a mouth below.

    Two escorts ride on spars beside it.  The first draft's nozzles floated
    clear of the shell and read as boots and a puddle, so they are welded to
    the bottom now and the plume is short and bright.
    """
    A = c("#B8FF3C")
    A2 = c("#4E7A10")
    A3 = c("#ECFFC4")

    # --- escort pods, tied to the shell by a lit spar
    for cx, cy, sx in ((16, 28, 24), (64, 32, 56)):
        line(d, [(sx, cy), (cx + (6 if cx > 40 else -6), cy)], OUTL)
        line(d, [(sx, cy), (cx + (6 if cx > 40 else -6), cy)], LITE)
        hexagon(d, cx, cy, 8, MID)
        hexagon(d, cx, cy, 6, DARK)
        hexagon(d, cx, cy - 1, 4, c("#26324A"))
        px(d, cx, cy, A)
        line(d, [(cx - 3, cy + 3), (cx + 3, cy + 3)], A2)
        px(d, cx, cy - 3, A3)

    # --- main shell, lit on the left, shaded on the right
    hexagon(d, 40, 34, 20, MID)
    poly(d, [(40, 14), (22, 25), (22, 43), (40, 54)], LITE)
    poly(d, [(40, 14), (36, 17), (36, 51), (40, 54)], HIGH)
    poly(d, [(58, 25), (58, 43), (40, 54), (46, 41), (46, 23)], DARK)

    # cell seams: each with a lit top edge, so the shell reads as panelled
    for y in (30, 38):
        line(d, [(24, y), (56, y)], c("#2A3550"))
        line(d, [(25, y - 1), (55, y - 1)], c("#5A6A90"))
    for x in (32, 48):
        line(d, [(x, 18), (x, 50)], c("#2A3550"))
        line(d, [(x - 1, 19), (x - 1, 48)], c("#5A6A90"))

    # --- brow plate, dipped in the middle
    poly(d, [(22, 20), (58, 20), (56, 25), (41, 26), (39, 26), (24, 25)], DARK)
    poly(d, [(22, 20), (58, 20), (57, 22), (23, 22)], HIGH)

    # --- the eye
    glow_eye(d, 40, 31, 8.0, A, VOID)

    # --- mouth: interlocking teeth, white above, cold steel below
    rrect(d, 29, 40, 51, 51, 3, OUTL)
    rrect(d, 30, 41, 50, 50, 2, VOID)
    for x in (31, 36, 41, 46):
        poly(d, [(x, 41), (x + 3, 41), (x + 1.5, 45)], WHITE)
    for x in (33, 38, 43):
        poly(d, [(x, 49), (x + 3, 49), (x + 1.5, 46)], c("#C8D2E8"))

    # --- antennae
    line(d, [(33, 15), (30, 7)], MID, 2)
    px(d, 29, 6, A)
    line(d, [(47, 15), (50, 7)], MID, 2)
    px(d, 51, 6, A)

    # --- hover skirt welded under the shell: one plate, three slits, three
    #     short flames.  Two separate nozzles read as boots; a wide ring under
    #     them read as a puddle.
    poly(d, [(26, 50), (54, 50), (50, 58), (30, 58)], DARK)
    line(d, [(26, 50), (54, 50)], LITE)
    line(d, [(27, 51), (53, 51)], MID)
    for x in (33, 40, 47):
        line(d, [(x, 54), (x, 57)], OUTL)
    for x in (33, 40, 47):
        box(d, x - 1, 58, x + 1, 61, A)
        px(d, x, 61, A2)
        px(d, x, 62, c("#4E7A10", 210))
        px(d, x, 58, A3)


# ---------------------------------------------------------------- stitch
def draw_stitch(d, acc):
    """Two machines welded down the middle: a clean unit and a rusted block.

    Nothing about the two halves agrees -- eye, teeth, arm, leg -- yet the
    weld holds the silhouette together.  The clean side is mid-tone with a lit
    top-left band, not flat white, or it turns into one unreadable slab.
    """
    A = c("#9FE8FF")
    A2 = c("#2E6A86")
    B = c("#FF5030")
    RUST = c("#6A4A2A")

    # --- legs: one slim and clean, one heavy and rusted
    line(d, [(28, 60), (26, 78)], OUTL, 6)
    line(d, [(28, 60), (26, 78)], LITE, 3)
    box(d, 21, 76, 32, 79, OUTL)
    box(d, 22, 77, 31, 79, HIGH)
    line(d, [(52, 60), (54, 78)], OUTL, 8)
    line(d, [(52, 60), (54, 78)], MID, 5)
    line(d, [(53, 62), (54, 76)], DARK, 2)
    box(d, 46, 76, 61, 79, OUTL)
    box(d, 47, 77, 60, 79, MID)

    # --- body: mid-tone base, so the clean half keeps its shading
    rrect(d, 15, 26, 65, 64, 8, MID)
    rrect(d, 15, 26, 42, 64, 8, LITE)
    rrect(d, 16, 27, 41, 50, 7, HIGH)
    poly(d, [(16, 46), (41, 46), (41, 63), (23, 63), (16, 56)], LITE)
    line(d, [(20, 34), (37, 34)], c("#8E9EBC"))
    line(d, [(20, 50), (33, 50)], c("#8E9EBC"))
    # rusted half, with rust blooms instead of pasted-on rectangles
    rrect(d, 50, 26, 64, 64, 6, DARK)
    for pts in ([(52, 32), (60, 30), (62, 36), (54, 38)],
                [(57, 46), (63, 44), (64, 52), (58, 54)],
                [(46, 56), (52, 54), (53, 61), (47, 62)]):
        poly(d, pts, RUST)
    for y in (44, 48):
        line(d, [(52, y), (62, y)], OUTL)

    # --- the weld: a hard seam with staples crossing it
    box(d, 40, 26, 43, 64, OUTL)
    box(d, 41, 27, 42, 63, c("#5A6580"))
    line(d, [(43, 27), (43, 63)], c("#3E4760"))
    for y in range(30, 62, 6):
        box(d, 38, y, 45, y + 2, HIGH)
        px(d, 38, y + 2, c("#8A96B4"))
        px(d, 44, y, c("#8A96B4"))

    # --- left head: a dome on a short neck (the cute half)
    box(d, 26, 22, 36, 30, MID)
    box(d, 27, 23, 35, 29, LITE)
    ell(d, 30, 18, 11, 8, MID)
    ell(d, 29, 17, 9, 6, HIGH)
    ell(d, 30, 19, 4.6, 4.2, VOID)
    glow_eye(d, 30, 19, 3.8, A, VOID)
    line(d, [(23, 22), (27, 22)], c("#8E9EBC"))

    # --- right head: a sensor block on its own neck (the mean half)
    box(d, 44, 22, 58, 30, DARK)
    line(d, [(44, 22), (44, 29)], c("#5A6580"))
    box(d, 44, 12, 60, 28, OUTL)
    box(d, 45, 13, 59, 27, MID)
    box(d, 46, 14, 58, 16, LITE)
    line(d, [(47, 20), (57, 20)], B, 2)
    px(d, 47, 20, c("#FFC0B0"))
    px(d, 57, 20, c("#FFC0B0"))
    poly(d, [(44, 10), (60, 13), (60, 16), (44, 14)], DARK)

    # --- mouth: one dark slot, teeth of two sizes inside it
    rrect(d, 23, 48, 57, 58, 3, OUTL)
    rrect(d, 24, 49, 56, 57, 2, VOID)
    for x in (25, 29, 33, 37):
        poly(d, [(x, 50), (x + 2, 50), (x + 1, 53)], WHITE)
    for x in (45, 51):
        poly(d, [(x, 50), (x + 4, 50), (x + 2, 56)], WHITE)
    line(d, [(25, 57), (55, 57)], c("#3A4258"))

    # --- left arm off the body: thin, cyan joints, three fingers
    line(d, [(16, 33), (9, 41), (12, 51)], LITE, 3)
    ell(d, 9, 41, 3, 3, OUTL)
    px(d, 9, 41, A2)
    for tx, ty in ((7, 59), (12, 61), (17, 60)):
        line(d, [(12, 52), (tx, ty)], HIGH, 2)
        px(d, tx, ty + 1, c("#8E9EBC"))

    # --- right arm: a steel piston ending in a clamp (steel, not rust: the
    #     brown version read as a plank nailed to the shoulder)
    line(d, [(63, 32), (70, 44), (66, 56)], OUTL, 8)
    line(d, [(63, 32), (70, 44), (66, 56)], MID, 5)
    line(d, [(64, 33), (70, 43)], LITE, 1)
    ell(d, 70, 44, 4, 4, OUTL)
    ell(d, 70, 44, 2.6, 2.6, LITE)
    px(d, 70, 44, B)
    box(d, 61, 56, 72, 63, OUTL)
    box(d, 62, 57, 71, 62, MID)
    poly(d, [(60, 63), (64, 63), (63, 68)], LITE)
    poly(d, [(69, 63), (73, 63), (71, 68)], LITE)

    # --- chest marks: a cyan cross on the clean side, a red lamp on the other
    line(d, [(26, 45), (30, 45)], A2, 2)
    line(d, [(28, 42), (28, 48)], A2, 2)
    px(d, 53, 38, B)


# ---------------------------------------------------------------- board
Boss = namedtuple("Boss", "key fn cn accent muzzle fx")

BOSSES = [
    Boss("bell", draw_bell, "钟渊", "#B05CFF", (40, 34), "burst"),
    Boss("monitor", draw_monitor, "阴极", "#28E0D0", (40, 29), "burst"),
    Boss("wraith", draw_wraith, "霜刃", "#7FE8FF", (76, 22), "slash"),
    Boss("crown", draw_crown, "骸冠", "#FF4FD2", (40, 49), "burst"),
    Boss("veil", draw_veil, "雨幕", "#9CFF5A", (40, 28), "rain"),
    Boss("rail", draw_rail, "轨噬", "#FFA23C", (4, 32), "beam"),
    Boss("hive", draw_hive, "巢母", "#B8FF3C", (40, 45), "swarm"),
    Boss("stitch", draw_stitch, "双生", "#9FE8FF", (40, 54), "burst"),
]


def render(fn, acc=None):
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    fn(d, acc)
    return bloom(outline(im))


def label_font(size):
    for name in (r"C:/Windows/Fonts/msyhbd.ttc", r"C:/Windows/Fonts/msyh.ttc",
                 r"C:/Windows/Fonts/simhei.ttf", "DejaVuSans-Bold.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default()


def board(name="boss_sketch"):
    cell = W + 16
    tag = 26
    im = Image.new("RGBA", (cell * len(BOSSES), H + tag + 16), (0x12, 0x10, 0x1C, 255))
    d = ImageDraw.Draw(im)
    font = label_font(18)
    for i, boss in enumerate(BOSSES):
        fr = render(boss.fn)
        im.alpha_composite(fr, (i * cell + 8, tag))
        d.text((i * cell + 8 + W // 2, 4), boss.cn, fill=(0xC8, 0xD0, 0xE8, 255),
               font=font, anchor="ma")
    return im.resize((im.width * 3, im.height * 3), Image.NEAREST)


def frames(boss):
    """Four-frame float strip, so we can check the idle bob stays in silhouette."""
    cell = W + 10
    im = Image.new("RGBA", (cell * 4, H + 10), (0x12, 0x10, 0x1C, 255))
    fr = render(boss.fn)
    for i in range(4):
        dy = (0, -1, -2, -1)[i]
        im.alpha_composite(fr, (i * cell + 5, 5 + dy))
    return im.resize((im.width * 3, im.height * 3), Image.NEAREST)


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    b = board()
    b.save(OUT / "boss_sketch.png")
    print("boss_sketch", b.size)

    row = frames(BOSSES[0])
    strip = Image.new("RGBA", (row.width, row.height * len(BOSSES)), (0x12, 0x10, 0x1C, 255))
    for i, boss in enumerate(BOSSES):
        f = frames(boss)
        strip.alpha_composite(f, (0, i * f.height))
    strip.save(OUT / "boss_frames.png")
    print("boss_frames", strip.size)
