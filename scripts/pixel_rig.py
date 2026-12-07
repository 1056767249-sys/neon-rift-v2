"""Hard-pixel character rig.

The concept sheets are illustration-style pixel art: fat dark outlines, two or
three tones per material, big heads and readable silhouettes. This module
reproduces that look by drawing every body part as a geometric primitive on a
4x supersampled canvas and then resolving each output pixel by majority colour,
so the result is true pixel art instead of a blurry downscale.

A pose is a set of joint angles in degrees. Down-pointing bones measure 0 as
straight down and grow positive towards the facing direction; up-pointing bones
measure 0 as straight up. Every character is drawn from the same skeleton
helpers, which is what keeps the whole cast on one style.
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

from PIL import Image, ImageDraw

SS = 4  # supersampling factor

# --- palette, sampled from the concept sheet --------------------------------

OUTLINE = (16, 8, 24, 255)

HAIR = ((70, 26, 20, 255), (119, 46, 34, 255), (172, 76, 50, 255))
SKIN = ((170, 106, 90, 255), (216, 152, 130, 255), (244, 194, 172, 255))
JACKET = ((13, 112, 108, 255), (35, 190, 176, 255), (104, 234, 214, 255))
SHIRT = ((20, 20, 28, 255), (38, 40, 52, 255), (62, 66, 82, 255))
PANTS = ((22, 23, 30, 255), (47, 50, 57, 255), (74, 78, 90, 255))
BOOT = ((16, 16, 24, 255), (34, 37, 48, 255), (62, 66, 80, 255))
GLOVE = ((18, 18, 26, 255), (40, 42, 54, 255), (68, 72, 88, 255))
METAL = ((58, 62, 76, 255), (108, 116, 136, 255), (176, 186, 206, 255))
LENS = ((16, 104, 120, 255), (66, 232, 236, 255), (238, 255, 255, 255))
MAGENTA = ((148, 26, 96, 255), (240, 52, 150, 255), (255, 156, 214, 255))
CYAN = ((16, 108, 124, 255), (58, 214, 226, 255), (196, 252, 255, 255))
YELLOW = ((150, 108, 26, 255), (246, 202, 78, 255), (255, 240, 178, 255))
ORANGE = ((156, 74, 24, 255), (246, 140, 52, 255), (255, 196, 128, 255))
TOXIC = ((34, 108, 44, 255), (96, 208, 92, 255), (188, 250, 150, 255))
VIOLET = ((58, 26, 96, 255), (128, 68, 190, 255), (196, 140, 245, 255))
RED = ((110, 18, 34, 255), (208, 46, 64, 255), (255, 138, 148, 255))


def mix(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(4))


def fade(color, alpha):
    return (color[0], color[1], color[2], alpha)


# --- canvas -----------------------------------------------------------------


class Canvas:
    """A small RGBA canvas that resolves to hard pixels on save."""

    def __init__(self, width: int, height: int):
        self.w = width
        self.h = height
        self.img = Image.new("RGBA", (width * SS, height * SS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.img)

    # -- primitives ---------------------------------------------------------

    def poly(self, pts, fill, outline=OUTLINE, width: float = 1.0):
        scaled = [(x * SS, y * SS) for x, y in pts]
        if outline is None:
            self.d.polygon(scaled, fill=fill)
        else:
            self.d.polygon(scaled, fill=fill, outline=outline, width=max(1, int(width * SS)))

    def ellipse(self, cx, cy, rx, ry, fill, outline=OUTLINE, width: float = 1.0):
        box = [(cx - rx) * SS, (cy - ry) * SS, (cx + rx) * SS, (cy + ry) * SS]
        if outline is None:
            self.d.ellipse(box, fill=fill)
        else:
            self.d.ellipse(box, fill=fill, outline=outline, width=max(1, int(width * SS)))

    def _line(self, p0, p1, width_px, color, round_caps=True):
        w = max(1, int(round(width_px * SS)))
        self.d.line([(p0[0] * SS, p0[1] * SS), (p1[0] * SS, p1[1] * SS)], fill=color, width=w)
        if round_caps:
            r = w / 2.0
            for p in (p0, p1):
                self.d.ellipse(
                    [p[0] * SS - r, p[1] * SS - r, p[0] * SS + r, p[1] * SS + r], fill=color
                )

    def dot(self, x, y, r, color):
        self.d.ellipse(
            [(x - r) * SS, (y - r) * SS, (x + r) * SS, (y + r) * SS], fill=color
        )

    def capsule(self, p0, p1, radius, tones, outline_w=1.0, light=(-1.0, -1.0)):
        """A limb: dark outline, dark base, mid body and a lit top-left edge."""
        dark, mid, lit = tones
        r_out = radius + outline_w
        self._line(p0, p1, 2 * r_out, OUTLINE)
        self._line(p0, p1, 2 * radius, dark)
        off = _unit(light)
        inner = max(0.6, radius - 1.0)
        self._line(
            (p0[0] + off[0] * 0.6, p0[1] + off[1] * 0.6),
            (p1[0] + off[0] * 0.6, p1[1] + off[1] * 0.6),
            2 * inner,
            mid,
        )
        if radius >= 2.4:
            self._line(
                (p0[0] + off[0] * 1.1, p0[1] + off[1] * 1.1),
                (p1[0] + off[0] * 1.1, p1[1] + off[1] * 1.1),
                max(1.0, radius * 0.8),
                lit,
            )

    # -- output -------------------------------------------------------------

    def resolve(self) -> Image.Image:
        """Majority-colour downsample: every output pixel picks one source colour."""
        src = self.img.load()
        out = Image.new("RGBA", (self.w, self.h), (0, 0, 0, 0))
        dst = out.load()
        for y in range(self.h):
            for x in range(self.w):
                counts: dict[tuple, int] = {}
                for dy in range(SS):
                    yy = y * SS + dy
                    for dx in range(SS):
                        c = src[x * SS + dx, yy]
                        if c[3] == 0:
                            continue
                        counts[c] = counts.get(c, 0) + 1
                if not counts:
                    continue
                best = max(counts.items(), key=lambda kv: (kv[1], kv[0][3]))[0]
                dst[x, y] = best
        return out


# --- skeleton helpers -------------------------------------------------------


def _unit(v):
    x, y = v
    n = math.hypot(x, y) or 1.0
    return (x / n, y / n)


def down(origin, angle_deg, length):
    """Bone pointing down the screen; positive angle swings towards +x."""
    a = math.radians(angle_deg)
    return (origin[0] + math.sin(a) * length, origin[1] + math.cos(a) * length)


def up(origin, angle_deg, length):
    """Bone pointing up the screen; positive angle leans towards +x."""
    a = math.radians(angle_deg)
    return (origin[0] + math.sin(a) * length, origin[1] - math.cos(a) * length)


def normal(p0, p1):
    """Unit normal pointing to the screen-left/up side of the bone."""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    return _unit((dy, -dx))


class Frame:
    """A local coordinate frame: `axis` points up the bone, `n` to screen-left."""

    def __init__(self, origin, angle_deg):
        a = math.radians(angle_deg)
        self.origin = origin
        self.axis = (math.sin(a), -math.cos(a))
        self.n = (-math.cos(a), -math.sin(a))

    def pt(self, u, v):
        return (
            self.origin[0] + self.axis[0] * u + self.n[0] * v,
            self.origin[1] + self.axis[1] * u + self.n[1] * v,
        )


@dataclass
class Leg:
    thigh: float = 0.0
    knee: float = 0.0
    foot: float = 0.0


@dataclass
class Arm:
    shoulder: float = 0.0
    elbow: float = 0.0


@dataclass
class Pose:
    """Joint angles plus a hip offset, all in model pixels / degrees."""

    hip_dx: float = 0.0
    hip_dy: float = 0.0
    torso: float = 0.0
    head: float = 0.0
    head_dx: float = 0.0
    head_dy: float = 0.0
    near_leg: Leg = field(default_factory=Leg)
    far_leg: Leg = field(default_factory=Leg)
    near_arm: Arm = field(default_factory=Arm)
    far_arm: Arm = field(default_factory=Arm)
    # Extra state used by specific characters (crouch, glow, muzzle, ...).
    crouch: float = 0.0
    alpha: int = 255
    extra: dict = field(default_factory=dict)


def lerp_pose(a: Pose, b: Pose, t: float) -> Pose:
    """Linear blend, used to turn sparse key poses into smooth frames."""
    def l(x, y):
        return x + (y - x) * t

    def leg(x, y):
        return Leg(l(x.thigh, y.thigh), l(x.knee, y.knee), l(x.foot, y.foot))

    def arm(x, y):
        return Arm(l(x.shoulder, y.shoulder), l(x.elbow, y.elbow))

    return Pose(
        hip_dx=l(a.hip_dx, b.hip_dx),
        hip_dy=l(a.hip_dy, b.hip_dy),
        torso=l(a.torso, b.torso),
        head=l(a.head, b.head),
        head_dx=l(a.head_dx, b.head_dx),
        head_dy=l(a.head_dy, b.head_dy),
        near_leg=leg(a.near_leg, b.near_leg),
        far_leg=leg(a.far_leg, b.far_leg),
        near_arm=arm(a.near_arm, b.near_arm),
        far_arm=arm(a.far_arm, b.far_arm),
        crouch=l(a.crouch, b.crouch),
        alpha=int(l(a.alpha, b.alpha)),
        extra=dict(a.extra),
    )


def mirror_pose(p: Pose) -> Pose:
    """Swap the near and far limbs, so one authored step gives both halves."""
    return Pose(
        hip_dx=-p.hip_dx,
        hip_dy=p.hip_dy,
        torso=p.torso,
        head=p.head,
        head_dx=-p.head_dx,
        head_dy=p.head_dy,
        near_leg=p.far_leg,
        far_leg=p.near_leg,
        near_arm=p.far_arm,
        far_arm=p.near_arm,
        crouch=p.crouch,
        alpha=p.alpha,
        extra=dict(p.extra),
    )


def strip(frames: list[Image.Image], path) -> None:
    """Pack frames left-to-right into one sheet."""
    w, h = frames[0].size
    sheet = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i * w, 0))
    sheet.save(path)


def glow_outline(frame: Image.Image, color=(60, 226, 230), strength=1) -> Image.Image:
    """Add the concept sheet's soft neon rim around the silhouette."""
    alpha = frame.getchannel("A")
    rim = alpha.filter(__import__("PIL.ImageFilter", fromlist=["MaxFilter"]).MaxFilter(strength * 2 + 1))
    halo = Image.new("RGBA", frame.size, (0, 0, 0, 0))
    halo.paste(fade(color, 90), (0, 0), rim)
    halo.paste(frame, (0, 0), frame)
    return halo
