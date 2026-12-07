"""The hero, hand-drawn with the reference sheet's line-and-tone language.

Style rules taken straight from the sheet:
  * one heavy dark contour around every shape, uniform weight
  * flat cel tones, three steps max per surface (base, shadow, highlight)
  * hair, cloth and armour split into readable blocks, never gradients
  * no bloom - the neon feel comes from the palette, not from glow

Canvas 280x440, drawn at 4x and resolved down.  Proportions, off the reference:
    skull top 20    eyes 142    chin 198    shoulders 218    waist 284
    hip 296         knee 362    ankle 390   sole 422
    skull w 168   shoulder w 168   hip-to-sole 126
"""

from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageChops

import art
from art import Pen, limb

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

W, H = 280, 440

# ------------------------------------------------------------------ palette
INK = (18, 16, 26, 255)
JACKET = (48, 198, 182, 255)
JACKET_HI = (118, 238, 218, 255)
JACKET_LO = (22, 142, 136, 255)
JACKET_DK = (12, 96, 96, 255)
PLATE = (38, 50, 66, 255)
PLATE_HI = (74, 94, 116, 255)
PLATE_LO = (22, 30, 42, 255)
TROUSER = (62, 72, 88, 255)
TROUSER_HI = (98, 112, 130, 255)
TROUSER_LO = (38, 44, 58, 255)
BOOT = (44, 52, 68, 255)
BOOT_HI = (86, 100, 122, 255)
SOLE = (24, 26, 34, 255)
SKIN = (250, 220, 199, 255)
SKIN_HI = (255, 242, 227, 255)
SKIN_LO = (220, 172, 150, 255)
SKIN_DK = (183, 126, 106, 255)
HAIR = (92, 58, 42, 255)
HAIR_HI = (138, 92, 66, 255)
HAIR_MID = (74, 44, 32, 255)
HAIR_LO = (48, 26, 20, 255)
EYE = (96, 214, 140, 255)
EYE_HI = (226, 255, 236, 255)
EYE_DK = (26, 92, 62, 255)
CORE = (146, 255, 176, 255)
CORE_HI = (222, 255, 232, 255)
CORE_LO = (52, 186, 108, 255)
GLOVE = (30, 34, 44, 255)
GLOVE_HI = (66, 74, 88, 255)
RUST = (206, 120, 62, 255)

# ------------------------------------------------------------------ geometry
J = {
    "head_top": (140.0, 20.0),
    "neck": (140.0, 202.0),
    "chin": (140.0, 198.0),
    "shoulder_l": (72.0, 230.0),
    "shoulder_r": (208.0, 230.0),
    "elbow_l": (54.0, 274.0),
    "elbow_r": (238.0, 248.0),
    "hand_l": (86.0, 286.0),
    "hand_r": (262.0, 256.0),
    "hip": (140.0, 296.0),
    "hip_l": (107.0, 296.0),
    "hip_r": (173.0, 296.0),
    "knee_l": (103.0, 362.0),
    "knee_r": (177.0, 362.0),
    "ankle_l": (99.0, 390.0),
    "ankle_r": (181.0, 390.0),
    "toe_l": (99.0, 422.0),
    "toe_r": (181.0, 422.0),
}


def _pen() -> Pen:
    return Pen((W, H))


# ====================================================================== head
def head_pen() -> Pen:
    p = _pen()

    # -- back hair: one mass, then block separations -------------------------
    hair = p.mask([
        (100, 26), (126, 14), (158, 14), (186, 28), (204, 52),
        (214, 86), (214, 122), (206, 156), (196, 190), (186, 210),
        (176, 206), (180, 178), (184, 142), (180, 108), (168, 78),
        (148, 60), (122, 60), (104, 78), (96, 110), (94, 146),
        (90, 180), (80, 202), (66, 196), (68, 170), (72, 130),
        (74, 92), (80, 54), (90, 34),
    ])
    p.tone(hair, HAIR, HAIR_LO, HAIR_HI, offset=(3.5, 5), inset=6.0,
           light_offset=(-4, -5))
    p.outline(hair, 2.4, INK)

    # Block shading, flat wedges like the sheet does it.
    p.paint(ImageChops.multiply(p.mask([
        (98, 96), (114, 64), (136, 52), (128, 96), (112, 138), (100, 158),
        (92, 132)]), hair), HAIR_MID)
    p.paint(ImageChops.multiply(p.mask([
        (150, 54), (180, 72), (190, 116), (182, 154), (174, 124), (164, 92),
        (146, 72)]), hair), HAIR_HI)
    p.paint(ImageChops.multiply(p.mask([
        (168, 156), (186, 176), (184, 206), (174, 208), (166, 180)]), hair),
        HAIR_MID)
    p.paint(ImageChops.multiply(p.mask([
        (70, 156), (84, 184), (78, 200), (66, 194), (68, 172)]), hair), HAIR_MID)
    for pts in ([(108, 60), (128, 84), (140, 116)],
                [(130, 56), (150, 86), (162, 120)],
                [(176, 96), (182, 128), (180, 158)],
                [(76, 110), (82, 142), (80, 172)]):
        p.stroke(pts, HAIR_LO, 1.6)

    # -- ear -----------------------------------------------------------------
    ear = p.mask([(82, 130), (70, 140), (68, 160), (76, 174), (88, 168),
                  (92, 146)])
    p.tone(ear, SKIN, SKIN_LO, SKIN_HI, offset=(1.4, 2.2), inset=1.6)
    p.outline(ear, 1.5, INK)
    p.stroke([(75, 144), (80, 158), (86, 162)], SKIN_DK, 1.2)

    # -- face ----------------------------------------------------------------
    face = p.mask([
        (140, 62), (176, 70), (196, 96), (202, 134), (198, 166),
        (178, 190), (140, 202), (102, 190), (82, 166), (78, 134),
        (84, 96), (104, 70),
    ])
    p.tone(face, SKIN, SKIN_LO, SKIN_HI, offset=(2.4, 3.4), inset=5.0,
           light_offset=(-2.2, -3.4))
    jaw = p.mask([(108, 176), (140, 200), (172, 176), (168, 192), (140, 208),
                  (112, 192)])
    p.paint(ImageChops.multiply(jaw, face),
            art.lerp_color(SKIN_LO, SKIN_DK, 0.45), 190)

    # -- eyes ----------------------------------------------------------------
    for cx in (113.0, 167.0):
        eye = p.mask([(cx - 21, 146), (cx - 17, 130), (cx - 6, 123),
                      (cx + 10, 124), (cx + 20, 132), (cx + 21, 144),
                      (cx + 13, 156), (cx - 4, 158), (cx - 17, 154)])
        p.paint(eye, (252, 251, 252, 255))
        iris = p.mask_ellipse(cx + 2, 141, 13.5, 15.0)
        p.paint(ImageChops.multiply(iris, eye), EYE)
        low = p.mask_ellipse(cx + 2, 150, 12.0, 8.0)
        p.paint(ImageChops.multiply(low, eye), art.shade(EYE, 1.15))
        pup = p.mask_ellipse(cx + 2, 142, 5.4, 8.2)
        p.paint(ImageChops.multiply(pup, eye), EYE_DK)
        gl = p.mask_ellipse(cx - 4, 132, 4.8, 5.6)
        p.paint(ImageChops.multiply(gl, eye), EYE_HI)
        gl2 = p.mask_ellipse(cx + 8, 150, 2.6, 2.6)
        p.paint(ImageChops.multiply(gl2, eye), EYE_HI, 170)
        lash = p.mask([(cx - 23, 146), (cx - 18, 126), (cx - 4, 118),
                       (cx + 12, 120), (cx + 22, 129), (cx + 22, 138),
                       (cx + 6, 128), (cx - 8, 130), (cx - 17, 141)], smooth=True)
        p.paint(lash, INK)
        p.stroke([(cx - 14, 156), (cx + 2, 159), (cx + 14, 153)], SKIN_DK, 1.2)

    # -- brows ---------------------------------------------------------------
    p.paint(p.mask([(94, 126), (110, 111), (134, 115), (135, 126), (112, 121),
                    (97, 136)], smooth=True), HAIR_LO)
    p.paint(p.mask([(186, 126), (170, 111), (146, 115), (145, 126), (168, 121),
                    (183, 136)], smooth=True), HAIR_LO)

    # -- nose, mouth ---------------------------------------------------------
    p.paint(p.mask([(143, 164), (150, 170), (146, 174), (141, 172)], smooth=False),
            art.lerp_color(SKIN_LO, SKIN_DK, 0.5), 210)
    p.stroke([(131, 185), (140, 189), (151, 185)], SKIN_DK, 2.0)
    p.paint(p.mask_ellipse(141, 191, 5.0, 1.8), SKIN_DK, 90)

    # -- front fringe: swept locks, brow left visible ------------------------
    fringe = p.mask([
        (94, 106), (108, 84), (120, 96), (132, 78), (142, 94),
        (156, 76), (168, 92), (182, 84), (192, 100), (188, 124),
        (172, 132), (150, 128), (128, 130), (108, 126), (96, 118),
    ])
    p.tone(fringe, HAIR, HAIR_MID, HAIR_HI, offset=(2.2, 3.2), inset=3.0,
           light_offset=(-2.2, -3.2))
    p.outline(fringe, 2.0, INK)
    for pts in ([(112, 92), (128, 112), (140, 120)],
                [(140, 88), (156, 110), (166, 118)],
                [(166, 90), (180, 108), (188, 116)]):
        p.stroke(pts, HAIR_LO, 1.8)

    return p


# ===================================================================== torso
def torso_pen() -> Pen:
    p = _pen()

    neck = p.mask([(124, 186), (156, 186), (158, 214), (122, 214)], smooth=False)
    p.tone(neck, SKIN_LO, SKIN_DK, SKIN, offset=(1.4, 2.2), inset=1.8)

    body = p.mask([
        (58, 224), (86, 206), (116, 214), (140, 208), (164, 214), (194, 206),
        (222, 224), (226, 252), (216, 278), (208, 300), (140, 306),
        (72, 300), (64, 278), (54, 252),
    ])
    p.tone(body, JACKET, JACKET_LO, JACKET_HI, offset=(3.5, 5), inset=5.0,
           light_offset=(-3.5, -5))
    p.outline(body, 2.4, INK)

    inner = p.mask([(124, 216), (156, 216), (156, 298), (124, 298)], smooth=False)
    p.tone(inner, PLATE, PLATE_LO, PLATE_HI, offset=(1.8, 2.6), inset=2.0,
           light_offset=(-1.8, -2.6))

    for sgn in (-1, 1):
        pl = p.mask([(140 + sgn * 16, 222), (140 + sgn * 46, 226),
                     (140 + sgn * 48, 254), (140 + sgn * 16, 258),
                     (140 + sgn * 12, 240)], smooth=False)
        p.tone(pl, JACKET_LO, JACKET_DK, JACKET, offset=(2.0, 2.8), inset=2.0)
        p.outline(pl, 1.8, INK)
        p.stroke([(140 + sgn * 20, 232), (140 + sgn * 42, 236)], JACKET_DK, 1.4)

    core = p.mask([(140, 228), (160, 240), (160, 264), (140, 278),
                   (120, 264), (120, 240)], smooth=False)
    p.tone(core, CORE_LO, art.shade(CORE_LO, 0.68), CORE, offset=(1.6, 2.2),
           inset=1.6)
    p.outline(core, 1.8, INK)
    p.paint(p.mask([(140, 234), (153, 242), (153, 262), (140, 269),
                    (127, 262), (127, 242)], smooth=False), CORE, 240)
    p.paint(p.mask([(140, 240), (147, 245), (147, 255), (140, 259),
                    (133, 255), (133, 245)], smooth=False), CORE_HI, 230)

    for sgn in (-1, 1):
        col = p.mask([(140 + sgn * 8, 208), (140 + sgn * 34, 204),
                      (140 + sgn * 38, 218), (140 + sgn * 32, 236),
                      (140 + sgn * 14, 226)], smooth=True)
        p.tone(col, JACKET_HI, JACKET, JACKET_HI, offset=(1.4, 2.2), inset=1.8)
        p.outline(col, 1.7, INK)

    for sgn in (-1, 1):
        sh = p.mask([(140 + sgn * 24, 210), (140 + sgn * 52, 216),
                     (140 + sgn * 60, 238), (140 + sgn * 52, 258),
                     (140 + sgn * 26, 254), (140 + sgn * 18, 232)], smooth=True)
        p.tone(sh, PLATE, PLATE_LO, PLATE_HI, offset=(2.6, 3.4), inset=2.4,
               light_offset=(-2.6, -3.4))
        p.outline(sh, 2.0, INK)
        p.stroke([(140 + sgn * 22, 226), (140 + sgn * 54, 232)], PLATE_LO, 1.6)

    p.stroke([(140, 222), (140, 282)], JACKET_DK, 2.0)

    belt = p.mask([(66, 282), (214, 282), (216, 304), (64, 304)], smooth=False)
    p.tone(belt, PLATE, PLATE_LO, PLATE_HI, offset=(1.8, 2.4), inset=1.8,
           light_offset=(-1.8, -2.4))
    p.outline(belt, 2.0, INK)
    buckle = p.mask([(126, 284), (154, 284), (154, 302), (126, 302)], smooth=False)
    p.tone(buckle, (150, 164, 182, 255), (92, 104, 120, 255), (206, 218, 232, 255),
           offset=(1.2, 1.8), inset=1.3)
    p.outline(buckle, 1.5, INK)
    p.paint(p.mask([(136, 289), (144, 289), (144, 297), (136, 297)], smooth=False),
            (56, 64, 78, 255))
    for x in (78, 92, 190, 204):
        p.stroke([(x, 285), (x, 301)], PLATE_LO, 1.3)
    for cx in (78, 202):
        po = p.mask([(cx - 12, 302), (cx + 12, 302), (cx + 11, 324), (cx - 11, 324)],
                    smooth=True)
        p.tone(po, PLATE, PLATE_LO, PLATE_HI, offset=(1.8, 2.4), inset=1.6)
        p.outline(po, 1.6, INK)

    return p


# ================================================================ arms/legs
def uarm_pen(side: str) -> Pen:
    p = _pen()
    sh, el = J[f"shoulder_{side}"], J[f"elbow_{side}"]
    m = limb(p, sh, el, 48, 36, JACKET, JACKET_LO, JACKET_HI, bow=1.5)
    p.outline(m, 2.0, INK)
    pad = ImageChops.multiply(p.mask_ellipse(el[0], el[1] - 2, 20, 16), m)
    p.tone(pad, PLATE, PLATE_LO, PLATE_HI, offset=(2.0, 2.6), inset=1.8)
    p.outline(pad, 1.6, INK)
    p.stroke([(sh[0] + (el[0] - sh[0]) * 0.3, sh[1] + (el[1] - sh[1]) * 0.3 + 10),
              (sh[0] + (el[0] - sh[0]) * 0.8, sh[1] + (el[1] - sh[1]) * 0.8 + 8)],
             JACKET_DK, 1.4)
    return p


def farm_pen(side: str) -> Pen:
    p = _pen()
    el, hd = J[f"elbow_{side}"], J[f"hand_{side}"]
    a = (el[0] + (hd[0] - el[0]) * 0.12, el[1] + (hd[1] - el[1]) * 0.12)
    b = (el[0] + (hd[0] - el[0]) * 1.04, el[1] + (hd[1] - el[1]) * 1.04)
    m = limb(p, a, b, 32, 26, JACKET_LO, JACKET_DK, JACKET, bow=0.5)
    p.outline(m, 1.9, INK)
    c = (el[0] + (hd[0] - el[0]) * 0.46, el[1] + (hd[1] - el[1]) * 0.46)
    d = (el[0] + (hd[0] - el[0]) * 0.98, el[1] + (hd[1] - el[1]) * 0.98)
    br = limb(p, c, d, 27, 23, PLATE, PLATE_LO, PLATE_HI)
    p.outline(br, 1.7, INK)
    p.stroke([(c[0], c[1] - 7), (d[0], d[1] - 6)], PLATE_LO, 1.4)
    return p


def glove_pen(side: str) -> Pen:
    p = _pen()
    hd = J[f"hand_{side}"]
    is_l = side == "l"
    fist = p.mask([
        (hd[0] - 17, hd[1] - 14), (hd[0] + 13, hd[1] - 17),
        (hd[0] + 21, hd[1] - 1), (hd[0] + 12, hd[1] + 16),
        (hd[0] - 13, hd[1] + 15), (hd[0] - 21, hd[1] - 2),
    ])
    p.tone(fist, GLOVE, art.shade(GLOVE, 0.62), GLOVE_HI, offset=(2.2, 2.8),
           inset=2.2, light_offset=(-2.2, -2.8))
    p.outline(fist, 1.9, INK)
    for i in range(3):
        x = hd[0] - 8 + i * 8
        p.stroke([(x, hd[1] - 8), (x + 1, hd[1] + 6)], art.shade(GLOVE, 0.5), 1.3)
    cuff = p.mask_ellipse(hd[0] + (-20 if is_l else 20), hd[1] - 12, 10, 11)
    p.tone(cuff, PLATE, PLATE_LO, PLATE_HI, offset=(1.3, 1.8), inset=1.4)
    p.outline(cuff, 1.5, INK)
    return p


def thigh_pen(side: str) -> Pen:
    p = _pen()
    hp, kn = J[f"hip_{side}"], J[f"knee_{side}"]
    m = limb(p, (hp[0], hp[1] - 10), kn, 58, 44, TROUSER, TROUSER_LO, TROUSER_HI,
             bow=0.5)
    p.outline(m, 2.2, INK)
    p.stroke([(hp[0] - 16, hp[1] + 10), (kn[0] - 13, kn[1] - 6)], TROUSER_LO, 1.6)
    a = (hp[0] + (kn[0] - hp[0]) * 0.52, hp[1] + (kn[1] - hp[1]) * 0.52)
    b = (hp[0] + (kn[0] - hp[0]) * 0.64, hp[1] + (kn[1] - hp[1]) * 0.64)
    st = limb(p, a, b, 51, 51, PLATE, PLATE_LO, PLATE_HI)
    p.outline(st, 1.6, INK)
    return p


def shin_pen(side: str) -> Pen:
    p = _pen()
    kn, an = J[f"knee_{side}"], J[f"ankle_{side}"]
    m = limb(p, kn, (an[0], an[1] + 6), 44, 34, TROUSER, TROUSER_LO, TROUSER_HI,
             bow=0.5)
    p.outline(m, 2.0, INK)
    pad = p.mask([(kn[0] - 20, kn[1] - 12), (kn[0] + 20, kn[1] - 12),
                  (kn[0] + 21, kn[1] + 10), (kn[0], kn[1] + 22),
                  (kn[0] - 21, kn[1] + 10)], smooth=True)
    p.tone(pad, PLATE, PLATE_LO, PLATE_HI, offset=(2.0, 2.6), inset=1.8)
    p.outline(pad, 1.7, INK)
    p.stroke([(kn[0] - 12, kn[1] + 2), (kn[0] + 12, kn[1] + 2)], PLATE_LO, 1.4)
    return p


def boot_pen(side: str) -> Pen:
    p = _pen()
    an = J[f"ankle_{side}"]
    shaft = p.mask([
        (an[0] - 20, an[1] - 12), (an[0] + 20, an[1] - 12),
        (an[0] + 22, an[1] + 10), (an[0] + 24, an[1] + 26),
        (an[0] - 24, an[1] + 26), (an[0] - 22, an[1] + 10),
    ])
    p.tone(shaft, BOOT, art.shade(BOOT, 0.62), BOOT_HI, offset=(2.2, 3.0),
           inset=2.4, light_offset=(-2.2, -3.0))
    p.outline(shaft, 2.0, INK)
    toe = p.mask([(an[0] - 24, an[1] + 18), (an[0] + 27, an[1] + 18),
                  (an[0] + 25, an[1] + 32), (an[0] - 25, an[1] + 32)], smooth=True)
    p.tone(toe, BOOT, art.shade(BOOT, 0.62), BOOT_HI, offset=(1.8, 2.4), inset=1.8)
    p.outline(toe, 1.8, INK)
    sole = p.mask([(an[0] - 26, an[1] + 30), (an[0] + 28, an[1] + 30),
                   (an[0] + 25, an[1] + 38), (an[0] - 26, an[1] + 38)], smooth=False)
    p.tone(sole, SOLE, art.shade(SOLE, 0.6), art.shade(SOLE, 1.7), offset=(1.6, 2),
           inset=1.4)
    p.outline(sole, 1.6, INK)
    tab = p.mask([(an[0] - 9, an[1] - 4), (an[0] + 9, an[1] - 4),
                  (an[0] + 9, an[1] + 3), (an[0] - 9, an[1] + 3)], smooth=False)
    p.tone(tab, RUST, art.shade(RUST, 0.7), art.shade(RUST, 1.4), offset=(1, 1.4),
           inset=1.0)
    p.outline(tab, 1.2, INK)
    for i in range(3):
        y = an[1] - 9 + i * 7
        p.stroke([(an[0] - 12, y), (an[0] + 12, y)], art.shade(BOOT, 0.5), 1.2)
    return p


# ==================================================================== weapon
def pulse_pistol_pen() -> Pen:
    p = Pen((122, 74))
    body = p.mask([(12, 24), (58, 20), (76, 26), (80, 42), (58, 46), (28, 50),
                   (14, 42)])
    p.tone(body, (62, 76, 94, 255), (32, 40, 52, 255), (116, 136, 158, 255),
           offset=(2.2, 2.8), inset=2.2)
    p.outline(body, 1.8, INK)
    grip = p.mask([(18, 46), (38, 44), (40, 68), (26, 72), (16, 64)])
    p.tone(grip, (44, 52, 66, 255), (24, 30, 38, 255), (78, 92, 108, 255),
           offset=(1.8, 2.4), inset=1.8)
    p.outline(grip, 1.7, INK)
    core = p.mask([(58, 24), (74, 26), (78, 42), (58, 44)], smooth=False)
    p.tone(core, JACKET, JACKET_LO, JACKET_HI, offset=(1.3, 1.8), inset=1.3)
    p.outline(core, 1.4, INK)
    p.dot(81, 34, 2.4, CORE_HI, 240)
    p.stroke([(22, 24), (56, 20)], (158, 176, 196, 255), 1.4)
    return p


# ================================================================== assemble
PARTS = ["thigh_l", "shin_l", "boot_l", "thigh_r", "shin_r", "boot_r",
         "torso", "uarm_r", "farm_r", "glove_r", "uarm_l", "farm_l", "glove_l",
         "head"]


def build_layers() -> dict[str, Image.Image]:
    layers: dict[str, Image.Image] = {"head": head_pen().resolve(),
                                      "torso": torso_pen().resolve()}
    for s in ("l", "r"):
        layers[f"uarm_{s}"] = uarm_pen(s).resolve()
        layers[f"farm_{s}"] = farm_pen(s).resolve()
        layers[f"glove_{s}"] = glove_pen(s).resolve()
        layers[f"thigh_{s}"] = thigh_pen(s).resolve()
        layers[f"shin_{s}"] = shin_pen(s).resolve()
        layers[f"boot_{s}"] = boot_pen(s).resolve()
    return layers


def flatten(layers: dict[str, Image.Image]) -> Image.Image:
    flat = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for name in PARTS:
        flat.alpha_composite(layers[name])
    return flat


def main() -> None:
    layers = build_layers()
    flat = flatten(layers)
    OUT.mkdir(parents=True, exist_ok=True)
    flat.save(OUT / "hero_body.png")

    stage = Image.new("RGBA", (W, H), (24, 22, 36, 255))
    stage.alpha_composite(flat)
    stage.resize((W * 2, H * 2), Image.LANCZOS).save(PREVIEW / "hero_big.png")

    s = 152 / H
    gw = int(W * s)
    small = stage.resize((gw, 152), Image.LANCZOS)
    small.resize((gw * 4, 152 * 4), Image.NEAREST).save(PREVIEW / "hero_game.png")

    gun = pulse_pistol_pen().resolve()
    gun.save(OUT / "weapon_pistol.png")
    print("hero", flat.size, "game", (gw, 152))


if __name__ == "__main__":
    main()
