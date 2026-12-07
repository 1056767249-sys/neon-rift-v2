"""Draw the heroine from scratch, frame by frame, with the cel pen.

Nothing is cut out of the reference sheets.  The sheets were measured once for
proportion and palette only:

    full height 266 px, head 34 % of it, head 1.35x wider than tall,
    shoulder line at 37 %, waist 56 %, hip 60 %, sole 100 %,
    palette  #785A5A hair / #FAFAE0 face / #1E828C jacket / #82E6DC glow
             #505A78 pants / #281446 boots

Those numbers are baked into ``L`` below and every part is drawn with flat cel
tones plus one outer contour, so the result is a clean pixel sprite rather than
a resample of the source art.

Run cycles are drawn fresh per frame: joints move, the limbs are rebuilt as
tapered capsules between them, so there is never a seam to line up.
"""

from __future__ import annotations

import math
from pathlib import Path

from PIL import Image

from art import Pen, curve

W, H = 160, 184
GROUND = 176.0
CX = 72.0

PAL = {
    "skin":      (246, 208, 186, 255),
    "skin_hi":   (255, 234, 219, 255),
    "skin_lo":   (204, 152, 134, 255),
    "hair":      (122, 84, 74, 255),
    "hair_hi":   (163, 118, 102, 255),
    "hair_lo":   (82, 52, 48, 255),
    "jacket":    (36, 138, 150, 255),
    "jacket_hi": (108, 214, 204, 255),
    "jacket_lo": (21, 74, 92, 255),
    "jacket_dk": (15, 46, 64, 255),
    "tee":       (23, 25, 37, 255),
    "tee_hi":    (46, 50, 66, 255),
    "pants":     (74, 82, 110, 255),
    "pants_hi":  (104, 112, 142, 255),
    "pants_lo":  (45, 47, 73, 255),
    "boot":      (60, 38, 92, 255),
    "boot_hi":   (100, 70, 134, 255),
    "boot_lo":   (34, 20, 58, 255),
    "glove":     (30, 32, 48, 255),
    "glove_hi":  (57, 61, 83, 255),
    "metal":     (72, 74, 104, 255),
    "metal_hi":  (127, 131, 161, 255),
    "metal_lo":  (40, 38, 64, 255),
    "core":      (132, 230, 220, 255),
    "core_hi":   (226, 252, 246, 255),
    "ink":       (16, 14, 22, 255),
}

# ---------------------------------------------------------------- rest pose
# Joint positions of the neutral stance, in final pixels.
L = {
    "neck":   (72.0, 80.0),
    "hip":    (72.0, 116.0),
    "head":   (72.0, 46.0),
    "sh_l":   (47.0, 89.0),   # screen left = far arm
    "el_l":   (42.0, 112.0),
    "hand_l": (44.0, 131.0),
    "sh_r":   (97.0, 89.0),   # screen right = gun arm
    "el_r":   (117.0, 97.0),
    "hand_r": (134.0, 101.0),
    "hip_l":  (63.0, 116.0),
    "knee_l": (60.0, 144.0),
    "ankle_l": (55.0, 166.0),
    "hip_r":  (81.0, 116.0),
    "knee_r": (84.0, 144.0),
    "ankle_r": (89.0, 166.0),
}


# ------------------------------------------------------------------ helpers
def _lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def _add(p, dx, dy):
    return (p[0] + dx, p[1] + dy)


def capsule(pen, a, b, w0, w1, base, hi, lo, inset=1.5):
    """Tapered limb segment: flat base, shadow on the lower right, light upper left."""
    ax, ay = a
    bx, by = b
    dx, dy = bx - ax, by - ay
    ln = math.hypot(dx, dy) or 1.0
    nx, ny = -dy / ln, dx / ln
    pts = [
        (ax + nx * w0 * 0.5, ay + ny * w0 * 0.5),
        (bx + nx * w1 * 0.5, by + ny * w1 * 0.5),
        (bx - nx * w1 * 0.5, by - ny * w1 * 0.5),
        (ax - nx * w0 * 0.5, ay - ny * w0 * 0.5),
    ]
    from PIL import ImageChops
    m = pen.mask(pts, smooth=False)
    m = ImageChops.lighter(m, pen.mask_ellipse(ax, ay, w0 * 0.5, w1 * 0.5))
    m = ImageChops.lighter(m, pen.mask_ellipse(bx, by, w1 * 0.5, w1 * 0.5))
    pen.tone(m, base, lo, hi, offset=(2.0, 2.4), inset=inset,
             light_offset=(-1.8, -2.2))
    return m


def rounded(pen, x0, y0, x1, y1, r, base, hi, lo, inset=1.4):
    pts = [
        (x0 + r, y0), (x1 - r, y0), (x1, y0 + r), (x1, y1 - r),
        (x1 - r, y1), (x0 + r, y1), (x0, y1 - r), (x0, y0 + r),
    ]
    m = pen.mask(pts, smooth=True)
    pen.tone(m, base, lo, hi, offset=(1.8, 2.2), inset=inset,
             light_offset=(-1.6, -2.0))
    return m


# ------------------------------------------------------------------- pieces
def draw_leg(pen, hip, knee, ankle, far=False):
    """Thigh + shin + boot, rebuilt from the three joints."""
    p = PAL
    tone = 0.74 if far else 1.0

    def c(name):
        r, g, b, a = p[name]
        return (int(r * tone), int(g * tone), int(b * tone), a)

    thigh = capsule(pen, hip, knee, 19.0, 14.0, c("pants"), c("pants_hi"),
                    c("pants_lo"), inset=1.4)
    shin = capsule(pen, knee, ankle, 14.0, 11.0, c("pants"), c("pants_hi"),
                   c("pants_lo"), inset=1.4)
    # Knee pad: a small plate that also hides the thigh/shin seam.
    kx, ky = knee
    pen.tone(pen.mask_ellipse(kx, ky - 1, 6.4, 6.0), c("pants_hi"),
             c("pants_lo"), c("pants_hi"), offset=(1.0, 1.2), inset=1.0,
             light_offset=(-0.8, -1.0))

    # Boot: cuff, shaft, then the sole plate which sits on the ground line.
    bx = ankle[0]
    by = ankle[1]
    cuff = rounded(pen, bx - 8.5, by - 8, bx + 8.5, by - 1, 2.4,
                   c("boot_hi"), c("boot_hi"), c("boot_lo"), inset=1.0)
    shaft = rounded(pen, bx - 9.0, by - 4, bx + 9.0, GROUND - 7, 2.6,
                    c("boot"), c("boot_hi"), c("boot_lo"), inset=1.3)
    # Sole plate: wider than the shaft and lighter, so each foot reads as a foot.
    sole = rounded(pen, bx - 10.5, GROUND - 8, bx + 10.5, GROUND - 1, 2.0,
                   c("boot_hi"), c("boot_hi"), c("boot"), inset=1.0)
    pen.stroke([(bx - 8.5, GROUND - 7.6), (bx + 8.5, GROUND - 7.6)],
               c("boot_lo"), 1.1, smooth=False)
    pen.stroke([(bx - 10.0, GROUND - 2.2), (bx + 10.0, GROUND - 2.2)],
               c("boot_lo"), 1.0, smooth=False)
    for i in range(2):
        yy = by + 4 + i * 5
        pen.stroke([(bx - 7.0, yy), (bx + 7.0, yy - 1.2)], c("boot_lo"), 1.0,
                   smooth=False)
    return thigh, shin, cuff, shaft, sole


def draw_arm(pen, sh, el, hand, far=False, glove=True):
    p = PAL
    tone = 0.78 if far else 1.0

    def c(name):
        r, g, b, a = p[name]
        return (int(r * tone), int(g * tone), int(b * tone), a)

    up = capsule(pen, sh, el, 15.0, 11.5, c("jacket"), c("jacket_hi"),
                 c("jacket_lo"), inset=1.3)
    fore = capsule(pen, el, hand, 11.5, 9.0, c("jacket"), c("jacket_hi"),
                   c("jacket_lo"), inset=1.3)
    if glove:
        gx, gy = hand
        pen.tone(pen.mask_ellipse(gx, gy, 6.2, 5.6), c("glove"), c("glove_hi"),
                 c("glove_hi"), offset=(1.4, 1.8), inset=1.2,
                 light_offset=(-1.2, -1.4))
    # Cuff ring where the sleeve meets the glove: a segment square to the forearm.
    dx, dy = hand[0] - el[0], hand[1] - el[1]
    ln = math.hypot(dx, dy) or 1.0
    nx, ny = -dy / ln, dx / ln
    px, py = _lerp(el, hand, 0.76)
    pen.stroke([(px + nx * 5.0, py + ny * 5.0), (px - nx * 5.0, py - ny * 5.0)],
               c("jacket_dk"), 1.1, smooth=False)
    return up, fore


def draw_torso(pen, neck, hip, dx=0.0, lean=0.0):
    p = PAL
    nx, ny = neck
    hx, hy = hip
    # Slight barrel: wide at the chest, tucked at the waist.
    pts = [
        (nx - 25, ny + 3),
        (nx - 27, ny + 16),
        (nx - 23, ny + 26),
        (hx - 18, hy - 2),
        (hx - 17, hy + 3),
        (hx + 17, hy + 3),
        (hx + 18, hy - 2),
        (nx + 24, ny + 26),
        (nx + 27, ny + 15),
        (nx + 26, ny + 3),
        (nx + 12, ny - 3),
        (nx - 12, ny - 3),
    ]
    body = pen.mask(pts, smooth=True)
    pen.tone(body, p["jacket"], p["jacket_lo"], p["jacket_hi"],
             offset=(3.0, 3.2), inset=2.2, light_offset=(-2.6, -2.8))

    # Inner shirt wedge at the neckline.
    v = pen.mask([(nx - 9, ny - 2), (nx + 9, ny - 2), (nx + 6, ny + 16),
                  (nx, ny + 22), (nx - 6, ny + 16)], smooth=True)
    pen.paint(v, p["tee"])
    pen.tone(v, p["tee"], p["tee"], p["tee_hi"], offset=(1.4, 1.6),
             inset=1.2, light_offset=(-1.2, -1.4))

    # Collar: two folded lapels framing that wedge.
    for sgn in (-1, 1):
        col = pen.mask([(nx + sgn * 10, ny - 3), (nx + sgn * 26, ny + 1),
                        (nx + sgn * 22, ny + 13), (nx + sgn * 8, ny + 19),
                        (nx + sgn * 7, ny + 8)], smooth=True)
        pen.tone(col, p["jacket_hi"], p["jacket"], p["jacket_hi"],
                 offset=(1.2, 1.6), inset=1.2, light_offset=(-1.2, -1.6))

    # Zip line and chest core.
    pen.stroke([(nx, ny + 20), (nx + 1, hy - 4)], p["jacket_dk"], 1.1, smooth=False)
    pen.tone(pen.mask_ellipse(nx + 1, ny + 22, 6.4, 6.0), p["core"],
             p["jacket_lo"], p["core_hi"], offset=(1.2, 1.2), inset=1.0,
             light_offset=(-1.0, -1.0))
    pen.tone(pen.mask_ellipse(nx + 1, ny + 22, 3.0, 2.8), p["core_hi"],
             p["core"], p["core_hi"], offset=(0.8, 0.8), inset=0.6,
             light_offset=(-0.6, -0.6))

    # Jacket hem + shoulder seams + zip pull give the garment some structure.
    pen.stroke([(hx - 17, hy - 3), (nx - 22, ny + 24)], p["jacket_dk"], 1.2,
               smooth=True)
    pen.stroke([(hx + 17, hy - 3), (nx + 23, ny + 25)], p["jacket_dk"], 1.2,
               smooth=True)
    pen.stroke([(hx - 16, hy - 4), (hx + 16, hy - 4)], p["jacket_dk"], 1.4,
               smooth=False)
    pen.paint(pen.mask_ellipse(nx + 1, hy - 10, 2.2, 2.8), p["metal_hi"])

    # Belt.
    belt = rounded(pen, hx - 18, hy - 1, hx + 18, hy + 5, 1.8,
                   p["boot"], p["boot_hi"], p["boot_lo"], inset=1.0)
    pen.paint(pen.mask_ellipse(hx, hy + 2, 3.2, 2.4), p["metal_hi"])
    return body, belt


def draw_head(pen, c, tilt=0.0):
    """Face, hair shell and features.  Everything is built in head-local space
    and offset once, so no shape is clipped by the canvas."""
    p = PAL
    cx, cy = c
    ca, sa = math.cos(tilt), math.sin(tilt)

    def A(pts):
        """Head-local -> canvas, with the tilt applied about the head centre."""
        out = []
        for dx, dy in pts:
            out.append((cx + ca * dx - sa * dy, cy + sa * dx + ca * dy))
        return out

    # Face plate.
    face = pen.mask_ellipse(cx, cy + 6, 25.0, 24.0)
    pen.tone(face, p["skin"], p["skin_lo"], p["skin_hi"],
             offset=(2.0, 2.4), inset=1.8, light_offset=(-1.6, -2.0))

    # Hair: one closed silhouette with a jagged crown and a bob that reaches the
    # jaw.  The face opening is punched out afterwards, which gives a hairline
    # that follows the skull exactly.
    from PIL import ImageChops, ImageDraw
    shell = pen.mask(A([
        (-36, 14), (-38, -6), (-33, -20), (-26, -13), (-19, -26),
        (-8, -18), (-1, -30), (8, -21), (16, -29), (25, -17),
        (33, -21), (38, -4), (38, 14), (34, 28), (26, 35), (16, 31),
        (8, 34), (-2, 31), (-12, 34), (-22, 31), (-31, 34), (-36, 24),
    ]), smooth=True)
    hole = Image.new("L", pen.img.size, 0)
    ImageDraw.Draw(hole).ellipse(
        ((cx - 24.5) * pen.ss, (cy - 2) * pen.ss,
         (cx + 24.5) * pen.ss, (cy + 31) * pen.ss), fill=255)
    shell = ImageChops.subtract(shell, hole)

    pen.tone(shell, p["hair"], p["hair_lo"], p["hair_hi"],
             offset=(2.6, 3.0), inset=2.0, light_offset=(-2.2, -2.6))

    # Part: one asymmetric lock sweeping across the forehead.
    lock = pen.mask(A([(-8, -13), (2, -14), (-6, 2), (-14, 8), (-15, -2)]),
                    smooth=True)
    pen.tone(lock, p["hair"], p["hair_lo"], p["hair_hi"],
             offset=(1.4, 1.8), inset=1.2, light_offset=(-1.2, -1.4))

    # Ears, tucked under the bob.
    for sgn in (-1, 1):
        ex, ey = A([(sgn * 25, 9)])[0]
        pen.tone(pen.mask_ellipse(ex, ey, 4.6, 6.2), p["skin"], p["skin_lo"],
                 p["skin_hi"], offset=(1.0, 1.2), inset=1.0,
                 light_offset=(-0.8, -1.0))

    # Brows.
    for sgn in (-1, 1):
        pts = A([(sgn * 8, -2), (sgn * 14, -4), (sgn * 20, -5)])
        pen.stroke(pts, p["hair_lo"], 2.1, smooth=True)

    # Eyes.
    for sgn in (-1, 1):
        ex, ey = A([(sgn * 12.5, 6)])[0]
        pen.paint(pen.mask_ellipse(ex, ey, 6.6, 7.8), (252, 250, 246, 255))
        iris = pen.mask_ellipse(ex - sgn * 0.6, ey + 1.2, 4.5, 5.5)
        pen.tone(iris, (52, 148, 138, 255), (28, 96, 96, 255),
                 (128, 224, 208, 255), offset=(1.0, 1.2), inset=0.8,
                 light_offset=(-0.8, -1.0))
        pen.paint(pen.mask_ellipse(ex - sgn * 0.6, ey + 1.6, 2.2, 2.9),
                  (18, 24, 34, 255))
        pen.dot(ex - 1.5, ey - 1.7, 1.6, (255, 255, 255, 240))
        # Upper lash line, slightly heavier on the outer corner.
        pen.stroke(A([(sgn * 6.4, 0.4), (sgn * 12.5, -2.0), (sgn * 18.6, -0.6)]),
                   p["hair_lo"], 1.7, smooth=True)

    # Nose + mouth.
    pen.dot(cx + 0.5, cy + 17.0, 1.1, p["skin_lo"])
    mx, my = A([(0, 24)])[0]
    pen.stroke([(mx - 4.5, my), (mx - 1.0, my + 1.7), (mx + 3.2, my - 0.5)],
               (152, 98, 94, 255), 1.6, smooth=True)


def draw_gun(pen, hand):
    p = PAL
    hx, hy = hand
    # Slide + frame, barrel lying along +x.
    slide = rounded(pen, hx - 2, hy - 9, hx + 21, hy - 1, 1.8,
                    p["metal"], p["metal_hi"], p["metal_lo"], inset=1.1)
    frame = rounded(pen, hx - 1, hy - 2, hx + 14, hy + 3, 1.4,
                    p["metal_lo"], p["metal_hi"], p["metal_lo"], inset=1.0)
    grip = pen.mask([(hx - 2, hy + 2), (hx + 6, hy + 2), (hx + 4, hy + 13),
                     (hx - 4, hy + 12)], smooth=True)
    pen.tone(grip, p["metal_lo"], p["metal_lo"], p["metal_hi"],
             offset=(1.2, 1.4), inset=1.0, light_offset=(-1.0, -1.2))
    pen.stroke([(hx + 1, hy - 7.5), (hx + 19, hy - 7.5)], p["metal_lo"], 1.0,
               smooth=False)
    pen.dot(hx + 18.0, hy - 4.5, 1.6, p["core_hi"])
    return slide, frame, grip


# -------------------------------------------------------------------- frame
def render(j: dict, tilt: float = 0.0, gun_arm_front: bool = True) -> Image.Image:
    pen = Pen((W, H))
    # Far side first.
    draw_arm(pen, j["sh_l"], j["el_l"], j["hand_l"], far=True)
    draw_leg(pen, j["hip_l"], j["knee_l"], j["ankle_l"], far=True)
    draw_torso(pen, j["neck"], j["hip"])
    draw_leg(pen, j["hip_r"], j["knee_r"], j["ankle_r"])
    # Separation crease between the two legs keeps them from merging.
    pen.paint(pen.mask([(j["hip"][0] - 5, j["hip"][1] - 2),
                        (j["hip"][0] + 5, j["hip"][1] - 2),
                        (j["hip"][0], j["hip"][1] + 11)], smooth=True),
              PAL["boot_lo"])
    pen.stroke([(j["hip"][0], j["hip"][1] + 4),
                (j["hip"][0], j["hip"][1] + 13)], PAL["boot_lo"], 2.2, smooth=False)
    draw_head(pen, j["head"], math.radians(tilt))
    draw_arm(pen, j["sh_r"], j["el_r"], j["hand_r"], far=False)
    draw_gun(pen, j["hand_r"])
    return pen.resolve(outline_px=1.7)


def _base():
    return {k: v for k, v in L.items()}


# ------------------------------------------------------------------- motion
def idle_frames():
    out = []
    n = 6
    for i in range(n):
        t = i / n
        b = math.sin(2 * math.pi * t)
        sway = math.sin(2 * math.pi * t * 0.5) * 0.8
        j = _base()
        for k in ("neck", "hip", "head"):
            j[k] = _add(j[k], 0, -1.6 * b)
        for k in ("sh_l", "el_l", "hand_l", "sh_r", "el_r", "hand_r"):
            j[k] = _add(j[k], 0, -1.1 * b)
        for k in ("hip_l", "knee_l", "ankle_l", "hip_r", "knee_r", "ankle_r"):
            j[k] = _add(j[k], 0, -0.5 * b)
        j["hip"] = _add(j["hip"], sway, 0)
        j["neck"] = _add(j["neck"], sway * 0.6, 0)
        j["head"] = _add(j["head"], sway * 0.8, 0)
        out.append(render(j, tilt=0.4 * b))
    return out


def _leg_swing(j, side, phase, lift=15.0, reach=30.0):
    """Two-beat stride.  phase 0 strike, .25 stance, .5 toe-off, .75 peak swing."""
    hip_k, knee_k, ank_k = f"hip_{side}", f"knee_{side}", f"ankle_{side}"
    out = -1.0 if side == "l" else 1.0

    if phase < 0.5:                      # foot planted: weight rolls forward
        st = math.sin(math.pi * phase / 0.5)
        j[knee_k] = _add(j[knee_k], -out * 1.0 * st, 2.6 * st)
        j[ank_k] = _add(j[ank_k], 0, 1.2 * st)
        return 0.0
    sw = math.sin(math.pi * (phase - 0.5) / 0.5)     # 0 -> 1 -> 0 across swing
    sw = max(0.0, sw) ** 0.8
    # Knee climbs, the shin folds under it, the foot passes the body centre.
    j[knee_k] = (j[knee_k][0] + out * 5.0 * sw, j[knee_k][1] - lift * sw)
    j[ank_k] = (j[ank_k][0] - out * 3.0 * sw, j[ank_k][1] - reach * sw)
    return sw


def _arm_swing(j, side, phase, amp=13.0):
    sh_k, el_k, hand_k = f"sh_{side}", f"el_{side}", f"hand_{side}"
    out = -1.0 if side == "l" else 1.0
    s = math.sin(2 * math.pi * phase)
    fwd = max(0.0, s) ** 0.8
    back = max(0.0, -s) ** 0.8
    j[sh_k] = _add(j[sh_k], 0, -fwd * 2.0 + back * 1.0)
    j[el_k] = _add(j[el_k], out * (-back * 3.2), -fwd * amp * 0.45 + back * amp * 0.55)
    j[hand_k] = _add(j[hand_k], out * (-fwd * 4.0), -fwd * amp + back * amp * 0.75)


def run_frames():
    out = []
    n = 8
    for i in range(n):
        p = i / n
        j = _base()
        _leg_swing(j, "l", p)
        _leg_swing(j, "r", (p + 0.5) % 1.0)
        _arm_swing(j, "l", (p + 0.5) % 1.0, amp=14.0)
        # Gun arm stays levelled; it only takes the body's bounce.
        bob = 6.0 * math.cos(4 * math.pi * p)     # lowest at both foot strikes
        for k in ("neck", "hip", "head", "sh_l", "el_l", "hand_l",
                  "sh_r", "el_r", "hand_r", "hip_l", "hip_r", "knee_l",
                  "knee_r", "ankle_l", "ankle_r"):
            j[k] = _add(j[k], 0, bob)
        # Forward lean grows with speed; hips drive a little ahead of the head.
        lean_x = 2.6
        for k in ("neck", "head"):
            j[k] = _add(j[k], lean_x, 0)
        j["sh_r"] = _add(j["sh_r"], lean_x, 0)
        j["el_r"] = _add(j["el_r"], lean_x * 0.8, 0)
        j["hand_r"] = _add(j["hand_r"], lean_x * 0.7, 0)
        j["sh_l"] = _add(j["sh_l"], lean_x * 0.7, 0)
        out.append(render(j, tilt=-3.0 + 1.2 * math.sin(2 * math.pi * p)))
    return out


def jump_frames():
    """Crouch, launch, apex tuck, fall reach."""
    specs = [
        # hip_dy, knee_lift, foot_lift, arm_pull
        (7.0, 0.0, 0.0, 3.0),
        (-3.0, 12.0, 22.0, 20.0),
        (-6.0, 24.0, 40.0, 26.0),
        (2.0, 8.0, 14.0, 10.0),
    ]
    out = []
    for hip_dy, kl, fl, pull in specs:
        j = _base()
        for k in ("neck", "hip", "head", "hip_l", "hip_r"):
            j[k] = _add(j[k], 0, hip_dy)
        for k in ("sh_l", "sh_r"):
            j[k] = _add(j[k], 0, hip_dy)
        for side in ("l", "r"):
            out_s = -1.0 if side == "l" else 1.0
            j[f"knee_{side}"] = _add(j[f"knee_{side}"], out_s * 2.0, hip_dy - kl)
            j[f"ankle_{side}"] = _add(j[f"ankle_{side}"], out_s * 3.0, hip_dy - fl)
        j["el_l"] = _add(j["el_l"], -4.0, -pull * 0.5)
        j["hand_l"] = _add(j["hand_l"], -6.0, -pull)
        j["el_r"] = _add(j["el_r"], 2.0, -pull * 0.35)
        j["hand_r"] = _add(j["hand_r"], 1.0, -pull * 0.6)
        out.append(render(j, tilt=-4.0 + hip_dy * 0.35))
    return out


def dash_frames():
    out = []
    for i in range(3):
        k = [0.0, -3.0, 3.0][i]
        j = _base()
        for key in ("hip", "neck", "head", "hip_l", "hip_r", "sh_l", "sh_r",
                    "el_l", "hand_l", "el_r", "hand_r"):
            j[key] = _add(j[key], 4.0 if key in ("neck", "head") else 2.0, 3.0)
        j["knee_l"] = _add(j["knee_l"], -6.0, -12.0 + k)
        j["ankle_l"] = _add(j["ankle_l"], -10.0, -20.0 + k)
        j["knee_r"] = _add(j["knee_r"], 7.0, 5.0 - k)
        j["ankle_r"] = _add(j["ankle_r"], 10.0, 7.0 - k)
        out.append(render(j, tilt=-9.0 + i * 1.2))
    return out


# --------------------------------------------------------------------- pack
def main():
    root = Path(__file__).resolve().parent.parent
    out_dir = root / "assets" / "sprites"
    prev = root / ".preview"

    tracks = [("idle", idle_frames(), 6.0), ("run", run_frames(), 14.0),
              ("jump", jump_frames(), 10.0), ("dash", dash_frames(), 18.0)]

    frames = []
    table = []
    start = 0
    for name, fs, fps in tracks:
        table.append((name, start, len(fs), fps))
        start += len(fs)
        frames.extend(fs)

    sheet = Image.new("RGBA", (W * len(frames), H), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        sheet.alpha_composite(f, (i * W, 0))
    sheet.save(out_dir / "actor_karen.png")
    print("sheet", sheet.size, "frame", W, H)
    print("tracks", table)

    # Contact sheet for review.
    cols = 8
    rows = (len(frames) + cols - 1) // cols
    contact = Image.new("RGBA", (cols * (W + 4), rows * (H + 4)), (26, 22, 38, 255))
    for i in range(len(frames)):
        contact.alpha_composite(frames[i], ((i % cols) * (W + 4), (i // cols) * (H + 4)))
    contact.save(prev / "karen_frames.png")
    print("contact", contact.size)


if __name__ == "__main__":
    main()
