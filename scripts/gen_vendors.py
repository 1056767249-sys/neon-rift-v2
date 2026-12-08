"""Draw the six shelter vendors with the same rig as the cast.

The hub used to answer with a board and an icon.  Now each stall has a person
behind the counter: the route guide, the archivist, the keeper of the fire, the
supplier, the scribe and the tinker.  They share the rig's Q proportions, fat
outline, two-or-three tones per material and cyan rim light, so a vendor reads
as the same art as the hero at the end of the counter.

Every vendor gets two tracks: a slow idle while nobody is at the stall, and a
bow (hand to chest, weight forward, head down) while the hero is talking to
them.  All six wear the same horizontal visor strip, so the faces read as one
crew instead of six pairs of round eyes.

Outputs one sheet per vendor plus the table in ``src/vendor_frames.rs``.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from PIL import Image, ImageDraw, ImageEnhance  # noqa: E402

import rig  # noqa: E402
from gen_actors import compose  # noqa: E402
from rig import (  # noqa: E402
    Arm,
    Build,
    Frame,
    Leg,
    Pose,
    Style,
    BOOT,
    CYAN,
    GLOVE,
    HAIR,
    LENS,
    MAGENTA,
    METAL,
    ORANGE,
    PANTS,
    SHIRT,
    SKIN,
    TOXIC,
    VIOLET,
    YELLOW,
)

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

# --- own palette ------------------------------------------------------------
# Materials the rig does not own: paper, canvas, wood, warm tin.

PAPER = ((122, 112, 92, 255), (196, 186, 158, 255), (240, 234, 212, 255))
CANVAS = ((58, 50, 44, 255), (104, 92, 78, 255), (150, 136, 116, 255))
WOOD = ((60, 38, 26, 255), (112, 74, 44, 255), (168, 118, 74, 255))
TIN = ((58, 62, 70, 255), (108, 116, 128, 255), (176, 184, 196, 255))
GLASS = ((20, 40, 48, 255), (52, 96, 104, 255), (128, 188, 192, 255))

SLATE = ((26, 30, 44, 255), (52, 60, 86, 255), (96, 110, 146, 255))
TEAL = ((14, 36, 48, 255), (28, 72, 92, 255), (64, 132, 150, 255))
RUST = ((34, 20, 20, 255), (78, 44, 36, 255), (134, 80, 62, 255))
OLIVE = ((26, 30, 28, 255), (56, 64, 52, 255), (104, 116, 92, 255))
PLUM = ((24, 16, 44, 255), (56, 34, 92, 255), (104, 66, 148, 255))
ASH = ((28, 30, 38, 255), (62, 66, 80, 255), (108, 114, 132, 255))


# --- small 1x helpers, for the cloth that has to sit over the torso ---------


def rect(d, x, y, w, h, c):
    d.rectangle([x, y, x + w - 1, y + h - 1], fill=c)


def poly(d, pts, c, outline=None):
    d.polygon([(round(x), round(y)) for x, y in pts], fill=c, outline=outline)


def strap(d, p0, p1, c):
    d.line([(round(p0[0]), round(p0[1])), (round(p1[0]), round(p1[1]))], fill=c)


# --- held props, drawn inside the 4x canvas so they keep hard pixels --------


def prop_map(cv, b, s, pose, wrist, weapon):
    """Rolled survey map: a paper tube with two orange straps."""
    accent = s.accent
    x, y = wrist[0] + 2.0, wrist[1] - 1.0
    cv.capsule((x, y), (x + 1.2, y - 10.0), 2.6, PAPER)
    cv.line((x - 1.0, y - 0.6), (x + 3.4, y - 0.8), 1.0, PAPER[0])
    for t in (0.26, 0.66):
        cv.line((x - 2.2, y - t * 10.0 - 0.4), (x + 4.6, y - t * 10.0 - 1.2), 1.2, accent[1])
    cv.dot(x + 1.2, y - 10.6, 1.8, PAPER[0])
    cv.dot(x + 1.2, y - 10.6, 0.9, accent[1])


def prop_clipboard(cv, b, s, pose, wrist, weapon):
    accent = s.accent
    """Board of case notes: paper on a steel clip, three ruled lines."""
    x, y = wrist[0] - 4.0, wrist[1] - 8.0
    cv.poly([(x, y), (x + 8.6, y + 0.6), (x + 8.2, y + 11.0), (x - 0.4, y + 10.4)], PAPER[1])
    cv.poly([(x + 1.4, y + 2.0), (x + 7.6, y + 2.4), (x + 7.4, y + 8.6), (x + 1.2, y + 8.4)], PAPER[2], None)
    for k in range(3):
        cv.line((x + 2.0, y + 3.8 + k * 1.9), (x + 6.6, y + 4.0 + k * 1.9), 0.6, PAPER[0], round_caps=False)
    cv.poly([(x + 2.2, y - 1.2), (x + 6.4, y - 1.0), (x + 6.2, y + 1.4), (x + 2.0, y + 1.2)], METAL[1])
    cv.dot(x + 4.2, y - 0.8, 1.1, accent[1])


def prop_shard(cv, b, s, pose, wrist, weapon):
    accent = s.accent
    """A talent shard hovering over the open palm."""
    x, y = wrist[0] + 1.4, wrist[1] - 8.0
    cv.dot(x, y, 7.0, (accent[1][0], accent[1][1], accent[1][2], 46))
    cv.poly([(x, y - 8.0), (x + 4.2, y - 0.4), (x, y + 7.0), (x - 4.2, y - 0.4)], accent[1])
    cv.poly([(x, y - 5.8), (x + 2.2, y - 0.4), (x, y + 4.6), (x - 2.2, y - 0.4)], accent[2], None)
    for k in range(3):
        a = -0.6 + k * 1.9
        cv.dot(x + math.cos(a) * 6.4, y + math.sin(a) * 6.8, 1.1, accent[2])


def prop_tin(cv, b, s, pose, wrist, weapon):
    accent = s.accent
    """Supply tin, lid ajar, one data coin balanced on the rim."""
    x, y = wrist[0] - 3.0, wrist[1] - 9.0
    cv.poly([(x, y + 1.4), (x + 8.4, y + 1.8), (x + 8.0, y + 9.6), (x + 0.4, y + 9.2)], WOOD[1])
    cv.poly([(x + 0.4, y + 1.4), (x + 8.0, y + 1.8), (x + 8.0, y + 3.2), (x + 0.4, y + 2.8)], WOOD[2], None)
    cv.line((x + 4.0, y + 3.4), (x + 4.0, y + 8.6), 1.2, WOOD[0], round_caps=False)
    cv.poly([(x - 0.6, y - 1.4), (x + 7.8, y - 1.0), (x + 7.6, y + 1.0), (x - 0.8, y + 0.6)], WOOD[0])
    cv.dot(x + 5.6, y - 2.0, 1.4, accent[2])


def prop_tablet(cv, b, s, pose, wrist, weapon):
    accent = s.accent
    """Field terminal: dark slab, cyan screen, one scan line."""
    x, y = wrist[0] - 4.6, wrist[1] - 9.4
    cv.poly([(x, y), (x + 9.4, y + 1.0), (x + 8.8, y + 11.0), (x - 0.6, y + 10.0)], METAL[0])
    cv.poly([(x + 1.4, y + 1.8), (x + 8.0, y + 2.6), (x + 7.6, y + 8.2), (x + 1.0, y + 7.6)], GLASS[1], None)
    for k in range(3):
        cv.line((x + 2.0, y + 3.2 + k * 1.7), (x + 6.6, y + 3.6 + k * 1.7), 0.6, accent[2], round_caps=False)
    cv.dot(x + 4.6, y + 9.4, 0.9, accent[1])


def prop_wrench(cv, b, s, pose, wrist, weapon):
    accent = s.accent
    """Adjustable wrench held muzzle-up, jaw open."""
    x, y = wrist[0] + 1.4, wrist[1] - 2.0
    cv.capsule((x, y), (x + 0.6, y - 7.4), 1.5, METAL)
    cv.poly([(x - 1.8, y - 7.4), (x + 2.8, y - 7.6), (x + 3.0, y - 11.0), (x + 0.8, y - 11.2),
             (x + 0.6, y - 9.0), (x - 1.6, y - 9.2), (x - 1.8, y - 11.0), (x - 4.0, y - 10.8)], METAL[1])
    cv.dot(x + 0.6, y - 6.2, 0.9, accent[1])


# --- heads ------------------------------------------------------------------


def mask(cv, center, k, tone, edge=None, vents=True):
    """Respirator over the lower face: the one shape that kills the doll look."""
    cx, cy = center
    cv.poly([(cx - 9.6 * k, cy + 4.4 * k), (cx + 9.6 * k, cy + 4.4 * k),
             (cx + 8.0 * k, cy + 13.0 * k), (cx, cy + 15.4 * k),
             (cx - 8.0 * k, cy + 13.0 * k)], tone)
    if edge:
        cv.poly([(cx - 9.6 * k, cy + 4.4 * k), (cx + 9.6 * k, cy + 4.4 * k),
                 (cx + 9.2 * k, cy + 5.8 * k), (cx - 9.2 * k, cy + 5.8 * k)], edge, None)
    if vents:
        for side in (-1, 1):
            cv.dot(cx + side * 5.4 * k, cy + 9.6 * k, 1.5 * k, (tone[0], tone[1], tone[2], 255))
    cv.dot(cx, cy + 12.4 * k, 1.8 * k, METAL[0])


def mix(a, b, t):
    """Blend two tones, `t` of the way from `a` to `b`.  Takes RGB or RGBA."""
    if len(a) == 3:
        a = (*a, 255)
    if len(b) == 3:
        b = (*b, 255)
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(4))


def visor_bar(cv, f, k, lens, clamp=None, halo=None, beat=0, scan=None):
    """One horizontal lens band across both eyes.

    All six keepers wear the same silhouette — a single wide strip with a dark
    shell, a bright scan line along the top and clamped ends — so six faces read
    as one crew kitting out of the same crate; only the lens colour changes.
    The band also covers the rig's two big round eyes, which at 0.55 scale are
    what made these faces look like frogs.

    It is the only part of a keeper that moves without a joint, so it carries
    the "powered" beat: a lit glint travels the glass while the body holds its
    pose.  The glint is deliberately chunky — at the 0.55 scale the hub draws
    these at, a one-pixel highlight lands between screen pixels and reads as a
    glitch rather than a sweep.  `scan` picks the travel: "ltr", "rtl", "ping"
    (two stops, steady for the rest of the loop) or None for a keeper whose
    glass should sit still.
    """
    half, top, bot = 11.4 * k, 3.6 * k, -3.8 * k
    # A shallow arc on both edges: a flat rectangle reads as a sticker, a band
    # that bulges in the middle reads as a lens wrapped round the face.
    bow = 1.0 * k
    # The glass keeps its tone: a band that brightens for half of a four-frame
    # loop strobes at 1.5 Hz and reads as a fault, not as a scan.  Only the halo
    # behind it breathes, and only the glint travels.
    lit = beat % 4 in (1, 2)
    glass = lens[1]
    if halo:
        cv.dot(*f.pt(0.0, 0.0), 7.0 * k * (1.28 if lit else 1.0), halo)
    outline = [(top, -half), (top + bow, 0.0), (top, half),
               (bot, half), (bot + bow, 0.0), (bot, -half)]
    # Shell, one unit proud of the glass on every side.
    shell = [(top + 1.1 * k, -half - 0.9 * k), (top + bow + 1.1 * k, 0.0),
             (top + 1.1 * k, half + 0.9 * k), (bot - 1.1 * k, half + 0.9 * k),
             (bot + bow - 1.1 * k, 0.0), (bot - 1.1 * k, -half - 0.9 * k)]
    cv.poly([f.pt(u, v) for u, v in shell], METAL[0])
    cv.poly([f.pt(u, v) for u, v in outline], glass, None)
    # Scan line on the glass, shade underneath: the two strokes that say
    # "lit lens" instead of "painted stripe".
    cv.line(f.pt(top - 0.9 * k, -half + 1.2 * k), f.pt(top + bow - 0.5 * k, 0.0), 0.9 * k, lens[2],
            round_caps=False)
    cv.line(f.pt(top + bow - 0.5 * k, 0.0), f.pt(top - 0.9 * k, half - 1.2 * k), 0.9 * k, lens[2],
            round_caps=False)
    cv.line(f.pt(bot + 1.1 * k, -half + 1.0 * k), f.pt(bot + bow + 0.3 * k, 0.0), 1.0 * k, lens[0],
            round_caps=False)
    cv.line(f.pt(bot + bow + 0.3 * k, 0.0), f.pt(bot + 1.1 * k, half - 1.0 * k), 1.0 * k, lens[0],
            round_caps=False)
    # The travelling glint: four stops across the glass, two and a half pixels
    # wide, so it survives being drawn at half size.
    if scan:
        inset = 3.6 * k
        span = (half - inset) * 2.0
        i = beat % 4
        if scan == "rtl":
            t = (3 - i) / 3.0
        elif scan == "ping":
            t = {1: 0.32, 2: 0.68}.get(i)
        else:
            t = i / 3.0
        if t is not None:
            v = -half + inset + span * t
            # Dimmer at the ends, brighter mid-glass: a glint arriving and
            # leaving, rather than a white block sliding along the strip.  It
            # whitens the glass instead of using the palette highlight, which
            # for most lenses is already pure white and reads as a hole.
            glow = mix(glass, (255, 255, 255, 255), 0.18 + 0.42 * math.sin(math.pi * t))
            cv.line(f.pt(bot + 1.3 * k, v), f.pt(top - 1.5 * k, v), 2.6 * k, glow,
                    round_caps=False)
    # Clamped ends, so the strip reads as equipment and not a stripe of paint.
    c = clamp or METAL[1]
    for side in (-1, 1):
        v_in, v_out = side * (half - 1.3 * k), side * (half + 0.7 * k)
        cv.poly([f.pt(top + 0.8 * k, v_in), f.pt(top + 0.8 * k, v_out),
                 f.pt(bot - 0.8 * k, v_out), f.pt(bot - 0.8 * k, v_in)], c, None)


def head_goggles(cv, b, s, center, f, k):
    """Guide: survey goggles, filter mask under them."""
    mask(cv, center, k, CANVAS[0], CANVAS[2])
    visor_bar(cv, f, k, LENS, clamp=ORANGE[1], beat=s.beat, scan="ltr")


def head_monocle(cv, b, s, center, f, k):
    """Archivist: green read-out visor and a data plug at the temple."""
    px, py = f.pt(-0.8 * k, -12.4 * k)
    cv.capsule((px, py), (px + 0.6 * k, py + 5.0 * k), 1.0 * k, METAL)
    cv.dot(px + 0.6 * k, py + 5.4 * k, 1.2 * k, TOXIC[1] if s.beat % 4 in (1, 2) else TOXIC[0])
    mask(cv, center, k, ASH[0], ASH[2], vents=False)
    visor_bar(cv, f, k, TOXIC, clamp=METAL[2], beat=s.beat, scan="ping")


def head_shadow(cv, b, s, center, f, k):
    """Keeper: the hood swallows the face, one ember slit looks out."""
    cx, cy = center
    cv.poly([(cx - 11.4 * k, cy - 2.0 * k), (cx + 11.4 * k, cy - 2.0 * k),
             (cx + 9.0 * k, cy + 12.0 * k), (cx, cy + 15.0 * k),
             (cx - 9.0 * k, cy + 12.0 * k)], (14, 8, 22, 255))
    cv.line((cx - 10.4 * k, cy - 2.4 * k), (cx + 10.4 * k, cy - 2.4 * k), 1.0 * k, PLUM[2])
    # The halo breathes and the glint hesitates: an ember, not a scanner.
    visor_bar(cv, f, k, MAGENTA, clamp=PLUM[2], halo=(217, 59, 255, 52), beat=s.beat, scan="ping")


def head_beard(cv, b, s, center, f, k):
    """Supplier: heavy beard and a strip of pipe, warm and unbothered."""
    cx, cy = center
    cv.poly([(cx - 10.0 * k, cy + 6.4 * k), (cx + 10.0 * k, cy + 6.4 * k),
             (cx + 7.4 * k, cy + 14.6 * k), (cx, cy + 16.6 * k),
             (cx - 7.4 * k, cy + 14.6 * k)], CANVAS[0])
    cv.poly([(cx - 5.0 * k, cy + 13.4 * k), (cx + 5.0 * k, cy + 13.4 * k),
             (cx + 2.6 * k, cy + 15.4 * k), (cx - 2.6 * k, cy + 15.4 * k)], CANVAS[1], None)
    # The supplier's glass sits still: he is the calm one, and one steady band
    # among five moving ones is what keeps the row from reading as a light show.
    visor_bar(cv, f, k, ORANGE, clamp=CANVAS[1], beat=s.beat)
    # Brows heavy over the goggles, pipe clamped in the teeth.
    cv.poly([(cx - 11.0 * k, cy + 4.6 * k), (cx + 11.0 * k, cy + 4.6 * k),
             (cx + 10.6 * k, cy + 6.2 * k), (cx - 10.6 * k, cy + 6.2 * k)], CANVAS[0])
    cv.capsule((cx + 6.0 * k, cy + 10.4 * k), (cx + 12.4 * k, cy + 8.6 * k), 1.2 * k, CANVAS)
    cv.dot(cx + 12.8 * k, cy + 8.4 * k, 1.4 * k, ORANGE[1])


def head_hoodlamp(cv, b, s, center, f, k):
    """Scribe: hood, lamp clipped to the brim, violet visor under it."""
    cx, cy = center
    lx, ly = cx - 8.4 * k, cy - 9.0 * k
    cv.capsule((lx, ly), (lx + 3.0 * k, ly + 0.8 * k), 1.5 * k, METAL)
    cv.dot(lx + 3.2 * k, ly + 0.8 * k, 1.5 * k, CYAN[1])
    cv.dot(lx + 3.2 * k, ly + 0.8 * k, 3.6 * k, (56, 212, 224, 55))
    mask(cv, center, k, ASH[0], CYAN[1], vents=False)
    # Read-out runs right to left, like a log scrolling back.
    # The palette tuple straight: filling with the highlight tone made the band
    # the palest of the six, and a glint has nowhere to go on near-white glass.
    visor_bar(cv, f, k, VIOLET, clamp=METAL[1], beat=s.beat, scan="rtl")
    for k2 in range(3):
        cv.line((cx - 5.0 * k, cy + 7.6 * k + k2 * 1.4 * k), (cx + 5.0 * k, cy + 7.6 * k + k2 * 1.4 * k),
                0.5 * k, ASH[2], round_caps=False)


def head_earcup(cv, b, s, center, f, k):
    """Tinker: ear cup, whip antenna, grease across the cheek."""
    cx, cy = center
    visor_bar(cv, f, k, YELLOW, clamp=METAL[2], beat=s.beat, scan="ltr")
    for side in (-1, 1):
        cv.ellipse(cx + side * 12.2 * k, cy + 1.6 * k, 2.6 * k, 3.2 * k, METAL[1])
        cv.dot(cx + side * 12.2 * k, cy + 1.6 * k, 1.0 * k, YELLOW[1])
    cv.capsule((cx + 10.4 * k, cy - 9.0 * k), (cx + 12.8 * k, cy - 16.0 * k), 0.7 * k, METAL)
    cv.dot(cx + 13.0 * k, cy - 16.4 * k, 1.2 * k,
           ORANGE[1] if s.beat % 4 == 2 else ORANGE[0])
    cv.poly([(cx - 8.0 * k, cy + 5.4 * k), (cx + 2.0 * k, cy + 5.8 * k),
             (cx + 1.0 * k, cy + 8.4 * k), (cx - 8.0 * k, cy + 8.0 * k)], CANVAS[0], None)
    cv.dot(cx + 5.0 * k, cy + 6.8 * k, 1.2 * k, CANVAS[1])


# --- builds, styles, props --------------------------------------------------

VENDOR_SPECS = []


def vendor(key, name, build, style, prop, cloth=None):
    VENDOR_SPECS.append({"key": key, "name": name, "build": build, "style": style,
                         "prop": prop, "cloth": cloth})


vendor(
    "guide", "路线向导",
    Build(width=64, height=100, ground=96.0, cx=32.0, ankle=4.0, shin=12.0, thigh=10.0, torso=24.0,
          head_w=12.6, head_h=14.2, head_lift=12.0, leg_r=5.2, arm_r=4.2, arm_upper=10.0,
          arm_lower=8.0, shoulder_r=11.2, hip_r=9.2),
    Style(hair=((40, 30, 26, 255), (86, 62, 48, 255), (140, 106, 78, 255)),
          skin=((120, 82, 70, 255), (188, 134, 112, 255), (226, 176, 148, 255)),
          coat=TEAL, shirt=PANTS, pants=SLATE, boots=BOOT, gloves=GLOVE,
          accent=ORANGE, trim=YELLOW, rim=(120, 236, 240), visor=None, eyes=False, hair_style="bob"),
    prop_map,
    cloth="scarf",
)
vendor(
    "archivist", "档案员",
    Build(width=64, height=102, ground=98.0, cx=32.0, ankle=4.0, shin=12.4, thigh=10.4, torso=24.0,
          head_w=12.8, head_h=14.4, head_lift=12.2, leg_r=5.0, arm_r=4.0, arm_upper=10.2,
          arm_lower=8.2, shoulder_r=10.8, hip_r=8.8),
    Style(hair=((28, 28, 34, 255), (58, 58, 70, 255), (100, 100, 118, 255)),
          skin=((126, 92, 84, 255), (196, 154, 134, 255), (232, 194, 170, 255)),
          coat=SLATE, shirt=SHIRT, pants=SLATE, boots=BOOT, gloves=GLOVE,
          accent=CYAN, trim=MAGENTA, rim=(120, 236, 240), visor=None, eyes=False, hair_style="bob"),
    prop_clipboard,
    cloth="collar",
)
vendor(
    "keeper", "守火人",
    Build(width=64, height=100, ground=96.0, cx=32.0, ankle=4.0, shin=11.6, thigh=9.6, torso=23.0,
          head_w=12.4, head_h=13.8, head_lift=11.8, leg_r=5.0, arm_r=4.2, arm_upper=9.6,
          arm_lower=7.8, shoulder_r=11.0, hip_r=10.4),
    Style(hair=PLUM, skin=((96, 72, 88, 255), (146, 108, 126, 255), (190, 148, 164, 255)),
          coat=PLUM, shirt=SHIRT, pants=PLUM, boots=BOOT, gloves=GLOVE,
          accent=MAGENTA, trim=YELLOW, rim=(210, 140, 255), visor=None, eyes=False, hair_style="hood"),
    prop_shard,
    cloth="robe",
)
vendor(
    "merchant", "补给商",
    Build(width=78, height=104, ground=100.0, cx=39.0, ankle=4.0, shin=12.0, thigh=10.0, torso=25.0,
          head_w=14.0, head_h=15.2, head_lift=12.6, leg_r=6.0, arm_r=5.0, arm_upper=10.4,
          arm_lower=8.4, shoulder_r=14.4, hip_r=12.4),
    Style(hair=((28, 24, 22, 255), (56, 46, 38, 255), (92, 74, 58, 255)),
          skin=((116, 78, 66, 255), (178, 126, 104, 255), (216, 168, 140, 255)),
          coat=RUST, shirt=SHIRT, pants=PANTS, boots=BOOT, gloves=GLOVE,
          accent=ORANGE, trim=YELLOW, rim=(255, 170, 110), visor=None, eyes=False, hair_style="bob"),
    prop_tin,
    cloth="apron",
)
vendor(
    "scribe", "记录官",
    Build(width=64, height=98, ground=94.0, cx=32.0, ankle=4.0, shin=11.6, thigh=9.8, torso=23.0,
          head_w=12.4, head_h=14.0, head_lift=11.8, leg_r=5.0, arm_r=4.0, arm_upper=9.6,
          arm_lower=7.8, shoulder_r=10.8, hip_r=9.0),
    Style(hair=ASH, skin=((104, 84, 86, 255), (158, 128, 126, 255), (200, 170, 164, 255)),
          coat=ASH, shirt=SHIRT, pants=SLATE, boots=BOOT, gloves=GLOVE,
          accent=CYAN, trim=MAGENTA, rim=(120, 236, 240), visor=None, eyes=False, hair_style="hood"),
    prop_tablet,
    cloth="tabard",
)
vendor(
    "tinker", "调校师",
    Build(width=70, height=98, ground=94.0, cx=35.0, ankle=4.0, shin=11.8, thigh=9.8, torso=23.0,
          head_w=12.6, head_h=13.8, head_lift=11.8, leg_r=5.4, arm_r=4.4, arm_upper=9.8,
          arm_lower=7.8, shoulder_r=12.0, hip_r=10.0),
    Style(hair=OLIVE, skin=((112, 84, 68, 255), (172, 130, 104, 255), (212, 172, 140, 255)),
          coat=OLIVE, shirt=SHIRT, pants=PANTS, boots=BOOT, gloves=GLOVE,
          accent=YELLOW, trim=ORANGE, rim=(255, 220, 120), visor=None, eyes=False, hair_style="helmet"),
    prop_wrench,
    cloth="belt",
)

HEADS = {
    "guide": head_goggles,
    "archivist": head_monocle,
    "keeper": head_shadow,
    "merchant": head_beard,
    "scribe": head_hoodlamp,
    "tinker": head_earcup,
}

for spec in VENDOR_SPECS:
    spec["style"].head_extra = HEADS[spec["key"]]
    spec["style"].arm_extra = spec["prop"]


# --- cloth over the torso ---------------------------------------------------


def draw_cloth(img, b, s, pose, kind):
    """Scarf, open collar, robe front, apron, tabard or work belt.

    Drawn on the resolved 1x frame: these sit over the jacket and none of them
    needs the 4x canvas, they need exact pixels.
    """
    d = ImageDraw.Draw(img)
    hip = (b.cx + pose.hip_dx, b.hip_y + pose.hip_dy)
    top = hip[1] - b.torso
    cx = hip[0]
    coat_lit = s.coat[2]
    coat_dark = s.coat[0]
    accent = s.accent

    if kind == "scarf":
        rect(d, cx - 9, top + 1, 18, 3, accent[0])
        rect(d, cx - 9, top + 1, 18, 1, accent[1])
        poly(d, [(cx + 4, top + 3), (cx + 8, top + 4), (cx + 7, top + 10), (cx + 3, top + 9)],
             accent[0], outline=None)
        rect(d, cx + 5, top + 9, 3, 1, accent[2])
    elif kind == "collar":
        poly(d, [(cx - 6, top + 1), (cx + 6, top + 1), (cx + 4, top + 7), (cx - 4, top + 7)], s.shirt[0])
        for side in (-1, 1):
            strap(d, (cx + side * 6, top + 1), (cx + side * 4, top + 7), coat_lit)
        rect(d, cx - 1, top + 8, 2, 2, accent[1])
    elif kind == "robe":
        poly(d, [(cx - 8, top + 2), (cx + 8, top + 2), (cx + 9, hip[1] + 3), (cx - 9, hip[1] + 3)],
             coat_shade(s.coat, 0.86), outline=None)
        strap(d, (cx, top + 2), (cx, hip[1] + 2), coat_lit)
        for k in range(3):
            rect(d, cx - 5, top + 8 + k * 4, 10, 1, coat_dark)
        rect(d, cx - 3, top + 4, 6, 1, accent[1])
    elif kind == "apron":
        poly(d, [(cx - 5, top + 5), (cx + 5, top + 5), (cx + 8, hip[1] + 2), (cx - 8, hip[1] + 2)],
             CANVAS[1], outline=CANVAS[0])
        for side in (-1, 1):
            strap(d, (cx + side * 5, top + 5), (cx + side * 8, top - 1), CANVAS[0])
        rect(d, cx - 5, top + 5, 10, 1, CANVAS[2])
        rect(d, cx - 2, top + 9, 4, 3, CANVAS[0])
    elif kind == "tabard":
        poly(d, [(cx - 6, top + 2), (cx + 6, top + 2), (cx + 7, hip[1] + 4), (cx - 7, hip[1] + 4)],
             coat_shade(s.coat, 0.78), outline=None)
        for k in range(3):
            rect(d, cx - 4, top + 6 + k * 4, 8, 1, accent[0])
        rect(d, cx - 2, top + 3, 4, 2, accent[1])
    elif kind == "belt":
        rect(d, cx - 10, hip[1] - 5, 20, 3, CANVAS[0])
        rect(d, cx - 2, hip[1] - 5, 4, 3, accent[1])
        rect(d, cx + 7, hip[1] - 4, 3, 6, CANVAS[1])
        rect(d, cx + 7, hip[1] - 4, 3, 1, CANVAS[2])


def coat_shade(tones, k):
    return tuple(
        (min(255, int(t[0] * k)), min(255, int(t[1] * k)), min(255, int(t[2] * k)), t[3])
        for t in tones
    )[1]


# --- poses ------------------------------------------------------------------


def idle_poses(hold: float, amp: float = 1.0, period: float = 1.0,
               chore: dict | None = None) -> list[Pose]:
    """Weight settling on both feet; the held hand keeps working the prop.

    `chore` gives each keeper their own hand travel: a big slow sweep for the
    guide unrolling a map, quick small ticks for the archivist writing, a
    two-beat turn for the tinker's wrench.  Four frames sample a full cycle, so
    every loop closes on itself.
    """
    chore = chore or {}
    arm = chore.get("arm", 2.5)
    elbow = chore.get("elbow", 0.0)
    out = []
    for i in range(4):
        t = i / 4.0 * math.tau * period
        s = math.sin(t)
        s2 = math.sin(t * 2.0)
        out.append(Pose(
            hip_dy=1.1 * amp * s,
            torso=1.5 * amp * s,
            head=(-1.4 * amp * s) - 1.2 * chore.get("head", 0.0) * s2,
            near_leg=Leg(0.0, 0.0, 0.0),
            far_leg=Leg(0.0, 0.0, 0.0),
            near_arm=Arm(hold + arm * s, elbow * s2),
            far_arm=Arm(hold * 0.35 - 2.0 * s, 0.0),
        ))
    return out


def greet_poses(hold: float) -> list[Pose]:
    """A keeper's bow: hand to the chest, weight forward, head down.

    The rig tops the arm out at chest height, so a wave is not on the table —
    a market bow is, and it reads at 0.55 scale where a raised fist does not.
    """
    return [
        Pose(hip_dy=0.5, torso=1.0, head=1.0,
             near_arm=Arm(hold + 10.0, 0.0), far_arm=Arm(hold * 0.35, 0.0)),
        Pose(hip_dy=-2.0, torso=15.0, head=-9.0, head_dy=1.0,
             near_arm=Arm(96.0, 0.0), far_arm=Arm(40.0, 0.0)),
        Pose(hip_dy=-3.4, torso=22.0, head=-14.0, head_dy=1.8,
             near_arm=Arm(100.0, 0.0), far_arm=Arm(32.0, 0.0)),
        Pose(hip_dy=-1.2, torso=11.0, head=-5.0, head_dy=0.6,
             near_arm=Arm(92.0, 0.0), far_arm=Arm(38.0, 0.0)),
    ]


# Brightness lift applied to every vendor frame, so they do not sink into the
# camp's dark boards.
LIFT = 1.28

HOLD = {"guide": 52.0, "archivist": 56.0, "keeper": 62.0, "merchant": 48.0,
        "scribe": 54.0, "tinker": 46.0}

# Each keeper works while they wait, on their own hand travel and tempo: the
# guide unrolls a survey map slowly, the archivist writes in short ticks, the
# firekeeper lifts the shard, the supplier sorts tins, the scribe taps a
# terminal, the tinker turns a wrench.  `period` is whole numbers only so the
# four-frame loop closes.
CHORE = {
    "guide": dict(arm=17.0, elbow=0.0, period=1.0, head=1.4),
    "archivist": dict(arm=10.0, elbow=9.0, period=2.0, head=2.0),
    "keeper": dict(arm=20.0, elbow=0.0, period=1.0, head=1.0),
    "merchant": dict(arm=12.0, elbow=8.0, period=2.0, head=1.2),
    "scribe": dict(arm=8.0, elbow=10.0, period=3.0, head=1.6),
    "tinker": dict(arm=13.0, elbow=12.0, period=2.0, head=1.0),
}

TRACK_FPS = {"idle": 6.0, "greet": 5.0}


def build_frames(spec):
    """Both tracks for one vendor, each frame already dressed."""
    b, s = spec["build"], spec["style"]
    frames, meta = [], []
    tracks = {
        "idle": idle_poses(HOLD[spec["key"]], chore=CHORE[spec["key"]]),
        "greet": greet_poses(HOLD[spec["key"]]),
    }
    for name, poses in tracks.items():
        start = len(frames)
        for i, pose in enumerate(poses):
            # Frame-locked beat for the head_extra: the visor's own animation
            # is driven from here, so it loops with the pose and never drifts.
            s.beat = i
            img = compose(b, s, pose, weapon="hold")
            if spec["cloth"]:
                draw_cloth(img, b, s, pose, spec["cloth"])
            # The camp is lamplit, and a keeper stands under their own sign:
            # lift the whole sheet so a dark coat still reads at 0.55 scale.
            frames.append(ImageEnhance.Brightness(img).enhance(LIFT))
        meta.append((name, start, len(poses), TRACK_FPS[name]))
    return frames, meta


def main():
    PREVIEW.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    table = []
    for spec in VENDOR_SPECS:
        frames, meta = build_frames(spec)
        rig.strip(frames, OUT / f"npc_{spec['key']}.png")
        table.append((spec, meta))
        print(spec["key"], len(frames), frames[0].size, meta)

    # Contact sheet at 3x: idle row over greet row, all six side by side.
    fw, fh = VENDOR_SPECS[0]["build"].width, VENDOR_SPECS[0]["build"].height
    cell_w, cell_h = 78, 106
    sheet = Image.new("RGBA", (cell_w * 4 * 3, cell_h * len(VENDOR_SPECS) * 3), (20, 16, 30, 255))
    for row, (spec, meta) in enumerate(table):
        path = OUT / f"npc_{spec['key']}.png"
        art = Image.open(path).convert("RGBA")
        for i in range(8):
            frame = art.crop((i * spec["build"].width, 0, (i + 1) * spec["build"].width,
                              spec["build"].height))
            frame = frame.resize((frame.width * 3, frame.height * 3), Image.NEAREST)
            col = i if i < 4 else i - 4
            y = (row * 2 + (0 if i < 4 else 1)) * cell_h * 3 + 3
            sheet.alpha_composite(frame, (col * cell_w * 3 + 3, y))
    sheet.save(PREVIEW / "vendors.png")
    print("preview", sheet.size)

    lines = [
        "// Generated by scripts/gen_vendors.py. Do not edit by hand.",
        "",
        "use crate::actor_frames::{Sheet, Track};",
        "",
        "/// One vendor per shelter stall, in `HUB_STATIONS` order.",
        f"pub const VENDOR_COUNT: usize = {len(table)};",
        "",
        "pub static VENDORS: [Sheet; VENDOR_COUNT] = [",
    ]
    for spec, meta in table:
        b = spec["build"]
        lines.append("    Sheet {")
        lines.append(f'        key: "{spec["key"]}",')
        lines.append(f"        frame_w: {b.width}.0,")
        lines.append(f"        frame_h: {b.height}.0,")
        lines.append(f"        anchor_y: {b.ground:.1f},")
        lines.append("        tracks: &[")
        for name, start, count, fps in meta:
            lines.append(
                f'            Track {{ name: "{name}", start: {start}, count: {count}, fps: {fps} }},'
            )
        lines.append("        ],")
        lines.append("    },")
    lines.append("];")
    lines.append("")
    lines.append("/// Display names, in stall order.")
    lines.append("pub static VENDOR_NAMES: [&str; VENDOR_COUNT] = [")
    lines.append("    " + ", ".join(f'"{spec["name"]}"' for spec, _ in table) + ",")
    lines.append("];")
    lines.append("")
    (ROOT / "src" / "vendor_frames.rs").write_text("\n".join(lines), encoding="utf-8")
    print("wrote vendor_frames.rs")


if __name__ == "__main__":
    main()
