"""Q-version pixel character rig.

One hand-authored skeleton draws the whole cast so the style stays consistent:
big head, stubby limbs, fat dark outline, two or three tones per material and a
cyan rim light on the lit edge. The reference sheet supplies palette and outline
weight; per-actor extras (visor glint, zip glow, sole thruster, orbiting data
shards) are this project's own design so nobody reads as a generic blob.

Drawing happens at 4x and resolves by majority colour, which keeps every edge a
hard pixel instead of a blurred downscale.
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SS = 4

# --- palette ----------------------------------------------------------------

OUTLINE = (15, 8, 22, 255)

HAIR = ((66, 24, 18, 255), (119, 46, 34, 255), (176, 80, 52, 255))
SKIN = ((158, 96, 82, 255), (214, 148, 126, 255), (245, 196, 172, 255))
JACKET = ((11, 108, 104, 255), (33, 188, 174, 255), (108, 236, 214, 255))
SHIRT = ((18, 18, 26, 255), (38, 40, 52, 255), (66, 70, 86, 255))
PANTS = ((20, 21, 28, 255), (46, 49, 56, 255), (76, 80, 92, 255))
BOOT = ((14, 14, 22, 255), (33, 36, 47, 255), (68, 72, 88, 255))
GLOVE = ((16, 16, 24, 255), (39, 41, 53, 255), (70, 74, 90, 255))
METAL = ((52, 56, 70, 255), (104, 112, 132, 255), (178, 188, 208, 255))
LENS = ((14, 96, 112, 255), (62, 228, 234, 255), (240, 255, 255, 255))
MAGENTA = ((140, 24, 90, 255), (238, 50, 148, 255), (255, 158, 214, 255))
CYAN = ((14, 104, 120, 255), (56, 212, 224, 255), (198, 252, 255, 255))
YELLOW = ((146, 104, 24, 255), (244, 200, 76, 255), (255, 242, 180, 255))
ORANGE = ((150, 70, 22, 255), (244, 136, 50, 255), (255, 198, 130, 255))
TOXIC = ((30, 102, 42, 255), (94, 206, 90, 255), (190, 252, 152, 255))
VIOLET = ((54, 24, 92, 255), (126, 66, 188, 255), (198, 142, 246, 255))
RED = ((106, 16, 32, 255), (206, 44, 62, 255), (255, 140, 150, 255))
ROSE = (150, 62, 74, 255)
BLUSH = (228, 150, 140, 255)


def fade(color, alpha):
    return (color[0], color[1], color[2], alpha)


def dim(tones, k):
    out = []
    for t in tones:
        out.append((min(255, int(t[0] * k)), min(255, int(t[1] * k)), min(255, int(t[2] * k)), t[3]))
    return tuple(out)


# --- canvas -----------------------------------------------------------------


class Canvas:
    def __init__(self, width: int, height: int):
        self.w = width
        self.h = height
        self.img = Image.new("RGBA", (width * SS, height * SS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.img)

    def poly(self, pts, fill, outline=OUTLINE, width: float = 1.0):
        scaled = [(x * SS, y * SS) for x, y in pts]
        if len(scaled) < 3:
            return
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

    def line(self, p0, p1, width_px, color, round_caps=True):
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

    def capsule(self, p0, p1, radius, tones, outline_w=1.0):
        dark, mid, lit = tones
        self.line(p0, p1, 2 * (radius + outline_w), OUTLINE)
        self.line(p0, p1, 2 * radius, dark)
        ox, oy = _unit((p1[1] - p0[1], -(p1[0] - p0[0])))
        ox, oy = -abs(ox) * 0.5 if ox else 0.0, -abs(oy) if oy else -0.5
        self.line(
            (p0[0] + ox * 0.9, p0[1] + oy * 0.9),
            (p1[0] + ox * 0.9, p1[1] + oy * 0.9),
            2 * max(0.8, radius - 1.1),
            mid,
        )
        if radius >= 2.6:
            self.line(
                (p0[0] + ox * 1.5, p0[1] + oy * 1.5),
                (p1[0] + ox * 1.5, p1[1] + oy * 1.5),
                max(1.0, radius * 0.72),
                lit,
            )

    def resolve(self, rim=None) -> Image.Image:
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
        if rim is not None:
            out = add_rim(out, rim)
        return out


def add_rim(frame: Image.Image, color) -> Image.Image:
    """Cyan light on the top-right silhouette edge, as on the concept sheet."""
    alpha = frame.getchannel("A")
    inner = ImageChops.subtract(alpha, ImageChops.offset(alpha, 1, -1))
    mask = inner.filter(ImageFilter.MinFilter(3))
    layer = Image.new("RGBA", frame.size, fade(color, 200))
    out = frame.copy()
    out.paste(layer, (0, 0), mask)
    return out


def add_glow(frame: Image.Image, color, alpha=80, radius=2) -> Image.Image:
    halo_alpha = frame.getchannel("A").filter(ImageFilter.MaxFilter(radius * 2 + 1))
    halo = Image.new("RGBA", frame.size, fade(color, alpha))
    halo.paste(frame, (0, 0), frame)
    return halo


# --- geometry ---------------------------------------------------------------


def _unit(v):
    n = math.hypot(*v) or 1.0
    return (v[0] / n, v[1] / n)


def down(origin, angle_deg, length):
    a = math.radians(angle_deg)
    return (origin[0] + math.sin(a) * length, origin[1] + math.cos(a) * length)


def up(origin, angle_deg, length):
    a = math.radians(angle_deg)
    return (origin[0] + math.sin(a) * length, origin[1] - math.cos(a) * length)


class Frame:
    """Local frame: `axis` points up the bone, `n` points to screen-left."""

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
class Build:
    width: int = 64
    height: int = 104
    ground: float = 100.0
    cx: float = 32.0
    ankle: float = 4.0
    shin: float = 12.0
    thigh: float = 10.0
    torso: float = 24.0
    head_w: float = 13.0
    head_h: float = 15.0
    head_lift: float = 12.4
    neck: float = 2.0
    leg_r: float = 5.4
    arm_r: float = 4.2
    arm_upper: float = 10.0
    arm_lower: float = 8.0
    shoulder_r: float = 11.6
    hip_r: float = 9.6

    @property
    def hip_y(self):
        return self.ground - self.ankle - self.shin - self.thigh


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
    alpha: int = 255
    extra: dict = field(default_factory=dict)


def lerp_pose(a: Pose, b: Pose, t: float) -> Pose:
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
        alpha=int(l(a.alpha, b.alpha)),
        extra=dict(a.extra),
    )


def mirror_pose(p: Pose) -> Pose:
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
        alpha=p.alpha,
        extra=dict(p.extra),
    )


@dataclass
class Style:
    hair: tuple = HAIR
    skin: tuple = SKIN
    coat: tuple = JACKET
    shirt: tuple = SHIRT
    pants: tuple = PANTS
    boots: tuple = BOOT
    gloves: tuple = GLOVE
    accent: tuple = MAGENTA
    trim: tuple = YELLOW
    rim: tuple = (90, 236, 240)
    visor: tuple | None = LENS
    # Off for faces whose eyes are covered by the head_extra (a visor strip, a
    # hood shadow): drawing the rig's round eyes first would only leave slivers
    # of white poking out from under the band.
    eyes: bool = True
    hair_style: str = "bob"
    # Index of the frame inside its own loop.  A head_extra that carries a light
    # (a visor band, a lamp) reads it to drive an effect without touching the
    # pose: the joints stay where the track put them and only the glass moves.
    beat: int = 0
    head_extra: callable = None
    body_extra: callable = None
    back_extra: callable = None
    arm_extra: callable = None


# --- parts ------------------------------------------------------------------


def leg_points(b: Build, hip, leg: Leg, side: float):
    hip = (hip[0] + side, hip[1])
    knee = down(hip, leg.thigh, b.thigh)
    ankle = down(knee, leg.thigh + leg.knee, b.shin)
    return hip, knee, ankle


def draw_leg(cv: Canvas, b: Build, s: Style, hip, leg: Leg, side: float, far=False):
    k = 0.62 if far else 1.0
    pants = dim(s.pants, k)
    boots = dim(s.boots, k)
    hip_p, knee, ankle = leg_points(b, hip, leg, side)

    cv.capsule(hip_p, knee, b.leg_r, pants)
    cv.capsule(knee, ankle, b.leg_r * 0.86, pants)

    if not far:
        a = math.radians(leg.thigh)
        n = (math.cos(a), -math.sin(a))
        mid = down(hip_p, leg.thigh, b.thigh * 0.60)
        cv.line((mid[0] - n[0] * b.leg_r * 0.95, mid[1] - n[1] * b.leg_r * 0.95),
                (mid[0] + n[0] * b.leg_r * 0.95, mid[1] + n[1] * b.leg_r * 0.95),
                1.3, dim(s.pants, 0.5)[0])

    cv.ellipse(knee[0], knee[1] + 0.6, b.leg_r * 0.78, b.leg_r * 0.64, dim(METAL, k)[1])
    cv.ellipse(knee[0] - 0.9, knee[1] - 0.3, b.leg_r * 0.34, b.leg_r * 0.26, dim(METAL, k)[2], None)

    draw_boot(cv, b, s, leg, ankle, boots)


def draw_boot(cv: Canvas, b: Build, s: Style, leg: Leg, ankle, tones):
    """High-top sneaker with a lit air sole, aimed along the foot angle."""
    fa = leg.thigh + leg.knee + leg.foot
    ang = 90.0 + fa * 0.5
    rad = math.radians(ang)
    fwd = (math.sin(rad), math.cos(rad))
    thick = (-fwd[1], fwd[0])

    def at(along, off):
        return (ankle[0] + fwd[0] * along + thick[0] * off,
                ankle[1] + fwd[1] * along + thick[1] * off)

    cv.poly([at(-3.4, -2.9), at(10.8, -2.6), at(11.0, -0.4), at(-3.4, -0.7)], tones[0], None)
    cv.poly([at(-3.2, -0.7), at(10.6, -0.4), at(10.6, 0.9), at(-3.2, 0.7)], tones[2], None)
    cv.poly([at(-0.2, 0.0), at(5.0, 0.2), at(5.0, 0.8), at(-0.2, 0.6)], fade(s.rim, 220), None)
    cv.poly([at(-3.0, 0.7), at(9.0, 0.9), at(9.6, 3.0), at(7.0, 3.9), at(-2.8, 4.0)], tones[1])
    cv.poly([at(7.4, 0.9), at(9.6, 2.9), at(7.2, 3.9), at(6.2, 1.6)], tones[0], None)
    cv.poly([at(-0.6, 1.0), at(5.4, 1.4), at(5.4, 2.6), at(-0.6, 2.4)], tones[2], None)
    for i in range(2):
        x0 = 0.6 + i * 2.2
        cv.line(at(x0, 1.1), at(x0 + 0.8, 2.5), 0.7, tones[0], round_caps=False)
    cv.capsule(at(-2.2, 0.6), at(-2.2, 4.2), 2.6, tones)
    cv.dot(at(0.4, 4.0)[0], at(0.4, 4.0)[1], 1.2, s.trim[2])


def draw_arm(cv: Canvas, b: Build, s: Style, shoulder, arm: Arm, far=False):
    k = 0.64 if far else 1.0
    coat = dim(s.coat, k)
    glove = dim(s.gloves, k)

    elbow = down(shoulder, arm.shoulder, b.arm_upper)
    wrist = down(elbow, arm.shoulder + arm.elbow, b.arm_lower)

    cv.capsule(shoulder, elbow, b.arm_r, coat)
    cv.capsule(elbow, wrist, b.arm_r * 0.78, coat)

    a = math.radians(arm.shoulder + arm.elbow)
    n = (math.cos(a), -math.sin(a))
    cuff = down(elbow, arm.shoulder + arm.elbow, b.arm_lower * 0.70)
    cv.line((cuff[0] - n[0] * b.arm_r * 0.9, cuff[1] - n[1] * b.arm_r * 0.9),
            (cuff[0] + n[0] * b.arm_r * 0.9, cuff[1] + n[1] * b.arm_r * 0.9),
            1.5, dim(s.shirt, k)[0])

    cv.dot(wrist[0], wrist[1], b.arm_r * 0.94, glove[1])
    cv.dot(wrist[0] - 0.9, wrist[1] - 0.9, b.arm_r * 0.56, glove[2])
    cv.line((wrist[0] - b.arm_r * 0.5, wrist[1] + 0.6),
            (wrist[0] + b.arm_r * 0.4, wrist[1] + 1.0), 0.6, dim(s.gloves, 0.5)[0], round_caps=False)
    if not far:
        cv.dot(wrist[0] + 0.3, wrist[1] - b.arm_r * 0.95, 1.0, s.accent[1])
    return wrist


def draw_torso(cv: Canvas, b: Build, s: Style, pose: Pose):
    hip = (b.cx + pose.hip_dx, b.hip_y + pose.hip_dy)
    shoulder = up(hip, pose.torso, b.torso)
    hip_f = Frame(hip, pose.torso)

    def tp(u, v):
        return hip_f.pt(u, v)

    body = [
        tp(0, -b.hip_r), tp(b.torso * 0.5, -(b.shoulder_r - 1.0)),
        tp(b.torso, -b.shoulder_r), tp(b.torso - 1.0, b.shoulder_r - 0.6),
        tp(b.torso * 0.5, b.shoulder_r - 1.6), tp(0, b.hip_r),
    ]
    cv.poly(body, s.coat[1])
    cv.poly([tp(b.torso * 0.55, -b.shoulder_r + 1.4), tp(b.torso - 0.6, -b.shoulder_r + 1.2),
             tp(b.torso - 0.6, -b.shoulder_r + 3.8), tp(b.torso * 0.5, -(b.shoulder_r - 3.6))], s.coat[2], None)
    cv.poly([tp(b.torso * 0.5, b.shoulder_r - 1.6), tp(b.torso - 1.0, b.shoulder_r - 0.6),
             tp(b.torso - 1.0, b.shoulder_r - 2.8), tp(b.torso * 0.5, b.shoulder_r - 3.4)], s.coat[0], None)

    cv.poly([tp(b.torso - 1.2, -2.4), tp(b.torso - 1.2, 2.6), tp(1.4, 3.0), tp(1.4, -2.8)], s.shirt[1], None)
    cv.poly([tp(b.torso - 1.2, 0.2), tp(1.2, 0.4), tp(1.2, 2.6), tp(b.torso - 1.2, 2.2)], s.shirt[0], None)
    cv.line(tp(b.torso - 1.0, -1.6), tp(1.4, -1.8), 0.7, s.coat[2], round_caps=False)
    cv.poly([tp(b.torso * 0.74, -1.9), tp(b.torso * 0.74, -0.5),
             tp(b.torso * 0.66, -0.5), tp(b.torso * 0.66, -1.9)], s.trim[1], None)

    cv.poly([tp(b.torso - 0.4, -2.6), tp(b.torso - 3.4, -4.6), tp(b.torso - 3.6, -1.6)], s.coat[2])
    cv.poly([tp(b.torso - 0.4, 2.6), tp(b.torso - 3.4, 4.6), tp(b.torso - 3.6, 1.6)], s.coat[0])

    cv.poly([tp(b.torso * 0.58, 2.6), tp(b.torso * 0.58, 7.0),
             tp(b.torso * 0.34, 7.2), tp(b.torso * 0.34, 2.8)], s.coat[0])
    cv.poly([tp(b.torso * 0.56, 5.6), tp(b.torso * 0.56, 6.6),
             tp(b.torso * 0.36, 6.8), tp(b.torso * 0.36, 5.8)], s.accent[1], None)
    cv.poly([tp(b.torso * 0.84, -b.shoulder_r + 2.6), tp(b.torso * 0.84, -b.shoulder_r + 6.2),
             tp(b.torso * 0.66, -b.shoulder_r + 6.4), tp(b.torso * 0.66, -b.shoulder_r + 2.8)], s.trim[1])

    cv.poly([tp(-0.4, -b.hip_r), tp(1.4, -b.hip_r + 0.6),
             tp(1.4, b.hip_r - 0.6), tp(-0.4, b.hip_r)], s.coat[0], None)

    cv.poly([tp(0.0, -b.hip_r + 0.4), tp(3.4, -b.hip_r + 0.8),
             tp(3.4, b.hip_r - 0.8), tp(0.0, b.hip_r - 0.4)], s.shirt[1])
    cv.poly([tp(1.0, -2.6), tp(1.0, 2.6), tp(3.0, 2.6), tp(3.0, -2.6)], METAL[1])
    cv.poly([tp(1.4, 1.4), tp(1.4, 2.2), tp(2.6, 2.2), tp(2.6, 1.4)], s.accent[1], None)
    cv.poly([tp(-0.6, 4.0), tp(2.6, 4.2), tp(2.4, 7.4), tp(-0.4, 7.2)], s.shirt[0])
    cv.poly([tp(-0.6, -7.2), tp(2.6, -7.0), tp(2.8, -4.0), tp(-0.4, -4.2)], s.shirt[0])

    if s.body_extra:
        s.body_extra(cv, b, s, pose, hip, shoulder, hip_f)
    return hip, shoulder


def draw_visor(cv: Canvas, b: Build, s: Style, f: Frame, k):
    """Wide wraparound visor: 11px tall band, two lenses, one glint each."""
    lens = s.visor

    def p(u, v):
        return f.pt(u * k, v * k)

    # Strap around the back of the skull
    cv.capsule(p(1.0, 13.4), p(1.0, -10.4), 1.9 * k, METAL)
    # Shell, only a hair thicker than the lenses
    cv.poly([p(4.4, -12.8), p(4.4, 12.8), p(-7.2, 12.2), p(-7.2, -13.4)], OUTLINE, None)
    cv.poly([p(3.8, -11.8), p(3.8, 11.8), p(-6.5, 11.2), p(-6.5, -12.4)], METAL[0], None)
    # Lenses: front (screen-right) is larger in the three-quarter view
    fx, fy = p(-1.0, -6.6)
    bx, by = p(-1.0, 5.8)
    cv.ellipse(fx, fy, 5.7 * k, 4.5 * k, lens[1])
    cv.ellipse(bx, by, 4.7 * k, 4.0 * k, lens[1])
    cv.ellipse(fx + 0.5 * k, fy + 1.5 * k, 2.8 * k, 1.6 * k, lens[0], None)
    cv.ellipse(bx + 0.4 * k, by + 1.3 * k, 2.1 * k, 1.2 * k, lens[0], None)
    cv.dot(fx - 2.0 * k, fy - 1.4 * k, 1.7 * k, lens[2])
    cv.dot(bx - 1.4 * k, by - 1.1 * k, 1.3 * k, lens[2])
    cv.dot(fx + 2.6 * k, fy - 0.4 * k, 0.7 * k, lens[2])
    # Bridge and temple clamp
    cv.poly([p(0.4, -1.2), p(0.4, 1.2), p(-3.4, 1.2), p(-3.4, -1.2)], METAL[2], None)
    cv.poly([p(3.0, -13.0), p(3.0, -10.6), p(1.0, -10.4), p(1.0, -13.2)], s.accent[1], None)
    cv.poly([p(4.6, 12.6), p(4.6, 10.4), p(3.2, 10.2), p(3.2, 12.8)], s.accent[0], None)




def draw_eyes(cv: Canvas, b: Build, s: Style, f: Frame, k):
    """Big anime eyes for actors without a visor."""
    def p(u, v):
        return f.pt(u * k, v * k)

    for side, scale in ((-1.0, 1.0), (1.0, 0.88)):
        ex, ey = p(-0.4, side * 6.4)
        cv.poly([p(4.6, (-11.6) if side < 0 else (5.0)),
                 p(4.6, (-6.0) if side < 0 else (11.0)),
                 p(-4.0, (-6.0) if side < 0 else (11.0)),
                 p(-4.0, (-11.6) if side < 0 else (5.0))], (238, 246, 255, 255))
        cv.dot(ex, ey, 2.0 * scale, s.accent[0])
        cv.dot(ex, ey, 1.2 * scale, s.accent[1])
        cv.dot(ex - 0.6, ey - 0.8, 0.6 * scale, (250, 252, 255, 255))
        cv.line(p(4.6, side * 11.6 if side < 0 else side * 5.0),
                p(4.4, side * 6.0 if side < 0 else side * 10.6), 0.8, OUTLINE, round_caps=False)




def draw_hair(cv: Canvas, b: Build, s: Style, center, f: Frame, k):
    """Hair laid over the visor top: three big masses, not a row of spikes."""
    cx, cy = center
    style = s.hair_style

    def p(u, v):
        return f.pt(u * k, v * k)

    if style == "bob":
        # Fringe: one broad sweep with two locks falling over the visor edge
        cv.poly([p(13.2, -12.0), p(15.2, -2.0), p(13.0, 5.4), p(11.0, 2.0),
                 p(9.4, 6.8), p(7.0, 3.0), p(5.6, 7.2), p(6.4, -6.0)], s.hair[1])
        cv.poly([p(13.0, -8.4), p(14.4, -0.6), p(12.6, 4.2), p(10.8, 0.4),
                 p(8.6, 2.4), p(9.4, -4.8)], s.hair[2], None)
        # Side masses that frame the jaw
        cv.poly([p(5.0, 14.0), p(-3.0, 15.2), p(-7.2, 9.0), p(-4.0, 2.0), p(-1.0, 8.0)], s.hair[1])
        cv.poly([p(5.0, -14.2), p(-2.6, -15.4), p(-7.0, -9.2), p(-3.8, -2.0), p(-1.0, -8.0)], s.hair[0])
        # Two blocky tips behind the ears
        cv.poly([p(-1.0, 12.8), p(-7.6, 16.0), p(-7.4, 9.0), p(-11.6, 5.4)], s.hair[0])
        cv.poly([p(-1.0, -12.6), p(-7.8, -15.8), p(-7.6, -8.8), p(-11.8, -5.2)], s.hair[0])
        # Crown highlight
        cv.poly([p(12.2, -7.0), p(11.0, 1.4), p(8.0, 5.0), p(9.0, -3.0)], s.hair[2], None)
    elif style == "spiky":
        for i in range(7):
            a = -0.95 + i * 0.32
            tip = (cx + math.sin(a) * (b.head_w * k + 4.2), cy - math.cos(a) * (b.head_h * k + 3.4))
            s1 = (cx + math.sin(a - 0.30) * (b.head_w * 0.94 * k), cy - math.cos(a - 0.30) * (b.head_h * 0.90 * k))
            s2 = (cx + math.sin(a + 0.30) * (b.head_w * 0.94 * k), cy - math.cos(a + 0.30) * (b.head_h * 0.90 * k))
            cv.poly([tip, s1, s2], s.hair[0] if i % 2 else s.hair[1])
    elif style == "hood":
        cv.poly([p(13.0, -12.0), p(13.0, 12.0), p(6.0, 15.0), p(4.0, -10.0)], s.coat[0])
        cv.poly([p(11.4, -9.0), p(11.4, 9.0), p(7.0, 11.4), p(6.2, -8.0)], s.coat[1], None)
    elif style == "helmet":
        cv.ellipse(cx, cy - 2.0 * k, b.head_w * k + 2.0, b.head_h * 0.92 * k, s.coat[1])
        cv.ellipse(cx - b.head_w * 0.34 * k, cy - b.head_h * 0.44 * k,
                   b.head_w * 0.5 * k, b.head_h * 0.24 * k, s.coat[2], None)
        cv.poly([p(-2.0, 3.2), p(-2.0, -3.2), p(-b.head_h * 0.9, -1.6), p(-b.head_h * 0.9, 1.6)], s.accent[1], None)




def draw_head(cv: Canvas, b: Build, s: Style, pose: Pose, shoulder):
    """Q head in absolute pixels: big hair mass, wide visor, clear lower face.

    All features are expressed relative to the head centre in screen pixels so
    the same numbers work for a 26px-wide hero head and a 38px-wide boss head
    scaled through `head_w`.
    """
    neck = up(shoulder, pose.torso, b.neck)
    center = up(neck, pose.head + pose.torso, b.head_lift)
    cx = center[0] + pose.head_dx
    cy = center[1] + pose.head_dy
    f = Frame((cx, cy), pose.head + pose.torso)
    k = b.head_w / 13.0

    def p(u, v):
        return f.pt(u * k, v * k)

    # Thick neck under the oversized head
    cv.capsule((neck[0], neck[1] - 0.4), (cx, cy + b.head_h * 0.35 * k),
               b.head_w * 0.36, s.skin)

    # Hair back mass: taller than the face and pushed up, so the crown reads thick
    cv.ellipse(cx, cy - 4.0 * k, 15.6 * k, 17.6 * k, s.hair[1])
    # Face
    cv.ellipse(cx, cy + 3.2 * k, 12.4 * k, 14.0 * k, s.skin[1])
    # Cheek light, kept small so it does not bleach the whole face
    cv.ellipse(cx - 3.2 * k, cy + 3.0 * k, 5.2 * k, 6.4 * k, s.skin[2], None)
    # Jaw shadow on the back side and under the chin
    cv.poly([p(-2.0, 9.0), p(-9.0, 12.4), p(-13.0, 6.4), p(-8.0, 0.0)], s.skin[0], None)
    cv.ellipse(cx + 1.0 * k, cy + 14.4 * k, 6.2 * k, 2.4 * k, s.skin[0], None)

    if s.visor:
        draw_visor(cv, b, s, f, k)
    else:
        draw_eyes(cv, b, s, f, k)

    # Nose, mouth, blush
    nx, ny = p(-8.2, -8.6)
    cv.dot(nx, ny, 0.9 * k, s.skin[0])
    cv.poly([p(-11.2, -4.6), p(-11.2, -3.2), p(-15.0, -3.6), p(-15.0, -5.0)], ROSE, None)
    mx, my = p(-8.0, -6.0)
    cv.dot(mx, my, 1.3 * k, (238, 160, 150, 255))
    bx, by = p(-9.6, -11.4)
    cv.dot(bx, by, 1.3 * k, fade(BLUSH, 120))

    draw_hair(cv, b, s, (cx, cy), f, k)
    if s.head_extra:
        s.head_extra(cv, b, s, (cx, cy), f, k)




def drone_body(cv, b, s, pose, hip, shoulder, f):
    """Hover pods under the chassis and a rotor wash ring."""
    glow = pose.extra.get("glow", 0.0)
    r = 3.2 + glow * 1.8
    for sx in (-b.hip_r * 0.85, b.hip_r * 0.85):
        px = b.cx + sx
        py = b.hip_y + b.torso * 0.55
        cv.ellipse(px, py, r, r * 0.5, s.trim[1])
        cv.ellipse(px, py, r * 0.45, r * 0.26, s.trim[2], None)


def drone_head(cv, b, s, center, f, S):
    """Single scanning eye in a dark housing, plus a whip antenna."""
    ex, ey = center[0] + 3.0, center[1] - 1.0
    cv.ellipse(ex, ey, 3.4, 3.0, OUTLINE)
    cv.ellipse(ex, ey, 2.4, 2.0, s.accent[1])
    cv.dot(ex - 0.6, ey - 0.6, 1.1, s.accent[2])
    cv.line((center[0] + 1.0, center[1] - b.head_h * 0.7),
            (center[0] + 5.0, center[1] - b.head_h - 3.0), 1.0, METAL[0])
    cv.dot(center[0] + 5.4, center[1] - b.head_h - 3.4, 1.2, s.trim[1])


def blade_body(cv, b, s, pose, hip, shoulder, f):
    """Scarf ribbons streaming behind the dash."""
    wave = pose.extra.get("scarf", 0.0)
    base = f.pt(b.torso * 0.88, 2.0)
    for i in range(4):
        x = base[0] - 2.4 - i * 4.0
        y = base[1] + 1.6 + math.sin(wave + i * 0.9) * 2.4 + i * 1.0
        cv.ellipse(x, y, 2.8 - i * 0.35, 2.1 - i * 0.22,
                   s.accent[1] if i % 2 == 0 else s.accent[0], None)


def zombie_body(cv, b, s, pose, hip, shoulder, f):
    """Torn hem strips and a cable stub where the spine plugs in."""
    stub, stub_y = f.pt(b.torso * 0.94, 4.2)
    cv.capsule((stub, stub_y), (stub - 3.2, stub_y + 4.4), 1.2, s.accent)
    cv.dot(stub - 3.6, stub_y + 5.0, 1.5, s.accent[2])


def ghost_body(cv, b, s, pose, hip, shoulder, f):
    """Orbiting data shards that keep the wraith readable while translucent."""
    for i in range(3):
        a = pose.extra.get("orbit", 0.0) + i * 2.1
        x = b.cx + math.cos(a) * (b.shoulder_r + 3.4)
        y = b.hip_y + b.torso * 0.35 + math.sin(a * 1.4) * 5.5
        cv.poly([(x - 1.4, y), (x, y - 1.9), (x + 1.4, y), (x, y + 1.9)], s.trim[1], None)


def hunter_body(cv, b, s, pose, hip, shoulder, f):
    """Twin shoulder cannons and a billboard slab on the lead arm."""
    base_x, base_y = shoulder
    for sx in (1, -1):
        px, py = (base_x + sx * (b.shoulder_r - 1.6), base_y + 2.0)
        cv.poly([(px - 3.0, py - 1.6), (px + 3.0, py - 1.6),
                 (px + 3.6, py - 5.6), (px - 3.6, py - 5.6)], METAL[1])
        cv.poly([(px - 1.2, py - 5.8), (px + 1.2, py - 5.8),
                 (px + 1.2, py - 7.8), (px - 1.2, py - 7.8)], s.trim[1], None)
        cv.dot(px, py - 7.0, 0.9, s.accent[1])


def boss_body(cv, b, s, pose, hip, shoulder, f):
    """Exposed reactor core with cooling rings, the boss's weak point."""
    core = pose.extra.get("core", 0.0)
    px, py = f.pt(b.torso * 0.52, 0.0)
    cv.ellipse(px, py, 6.0 + core * 1.4, 6.0 + core * 1.4, s.accent[0])
    cv.ellipse(px, py, 4.2 + core, 4.2 + core, s.accent[1])
    cv.ellipse(px - 1.0, py - 1.0, 1.8, 1.8, s.accent[2], None)
    for i in range(2):
        cv.ellipse(px, py, 8.8 + i * 2.6 + core, 8.8 + i * 2.6 + core, None, s.trim[1], 0.6)


def strip(frames, path) -> None:
    """Pack frames left-to-right into one sheet."""
    w, h = frames[0].size
    sheet = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i * w, 0))
    sheet.save(path)


# --- front-facing Q body ----------------------------------------------------
#
# A front view is what the concept sheet actually shows, and it lets the whole
# character design read at once: both lenses, the jacket front, the belt, two
# shoes. Limbs still articulate; the front projection simply turns fore/aft
# swing into "hand rises to chest height" and "leg shortens as it lifts".


def front_hip(b: Build, pose: Pose):
    return (b.cx + pose.hip_dx, b.hip_y + pose.hip_dy)


def front_leg_points(b: Build, pose: Pose, leg: Leg, side: float):
    """Knee lifts, shin folds: the front-view way of showing a leg leaving the floor."""
    lift = max(0.0, min(100.0, leg.knee)) / 100.0
    hip = (b.cx + pose.hip_dx + side * b.hip_r * 0.52, b.hip_y + pose.hip_dy)
    knee = (hip[0] + side * (0.6 + leg.thigh * 0.28 + lift * 2.8),
            hip[1] + b.thigh * (1.0 - lift * 0.62))
    ankle = (knee[0] + side * lift * 1.2,
             knee[1] + b.shin * (1.0 - lift * 0.30))
    return hip, knee, ankle, lift


def draw_front_leg(cv: Canvas, b: Build, s: Style, pose: Pose, leg: Leg, side: float, far=False):
    if b.thigh + b.shin < 1.0:
        return
    k = 0.66 if far else 1.0
    hip, knee, ankle, lift = front_leg_points(b, pose, leg, side)
    pants = dim(s.pants, k)
    boots = dim(s.boots, k)

    cv.capsule(hip, knee, b.leg_r, pants)
    cv.capsule(knee, ankle, b.leg_r * 0.88, pants)

    if not far:
        a = math.radians(side * leg.thigh)
        n = (math.cos(a), -math.sin(a))
        mid = down(hip, side * leg.thigh, b.thigh * 0.58)
        cv.line((mid[0] - n[0] * b.leg_r * 0.95, mid[1] - n[1] * b.leg_r * 0.95),
                (mid[0] + n[0] * b.leg_r * 0.95, mid[1] + n[1] * b.leg_r * 0.95),
                1.3, dim(s.pants, 0.5)[0])

    cv.ellipse(knee[0], knee[1] + 0.4, b.leg_r * 0.80, b.leg_r * 0.66, dim(METAL, k)[1])
    cv.ellipse(knee[0] - 0.6, knee[1] - 0.4, b.leg_r * 0.36, b.leg_r * 0.28, dim(METAL, k)[2], None)
    draw_front_boot(cv, b, s, ankle, boots, lift)


def draw_front_boot(cv: Canvas, b: Build, s: Style, ankle, tones, lift):
    """Sneaker seen from the front: wide sole, toe box, neon air window."""
    w = b.leg_r * 1.16
    h = b.leg_r * 1.42
    # Sole
    cv.poly([(ankle[0] - w, ankle[1] + h * 0.32), (ankle[0] + w, ankle[1] + h * 0.32),
             (ankle[0] + w * 0.92, ankle[1] + h * 0.86), (ankle[0] - w * 0.92, ankle[1] + h * 0.86)], tones[0], None)
    # Air window
    cv.poly([(ankle[0] - w * 0.72, ankle[1] + h * 0.34), (ankle[0] + w * 0.72, ankle[1] + h * 0.34),
             (ankle[0] + w * 0.66, ankle[1] + h * 0.60), (ankle[0] - w * 0.66, ankle[1] + h * 0.60)], fade(s.rim, 225), None)
    # Upper
    cv.poly([(ankle[0] - w, ankle[1] - h * 0.34), (ankle[0] + w, ankle[1] - h * 0.34),
             (ankle[0] + w, ankle[1] + h * 0.36), (ankle[0] - w, ankle[1] + h * 0.36)], tones[1])
    # Tongue and laces
    cv.poly([(ankle[0] - w * 0.52, ankle[1] - h * 0.30), (ankle[0] + w * 0.52, ankle[1] - h * 0.30),
             (ankle[0] + w * 0.44, ankle[1] + h * 0.18), (ankle[0] - w * 0.44, ankle[1] + h * 0.18)], tones[2], None)
    for i in range(2):
        yy = ankle[1] - h * 0.18 + i * h * 0.22
        cv.line((ankle[0] - w * 0.46, yy), (ankle[0] + w * 0.46, yy), 0.8, tones[0], round_caps=False)
    # Collar tab and toe highlight
    cv.poly([(ankle[0] - w * 0.30, ankle[1] - h * 0.62), (ankle[0] + w * 0.30, ankle[1] - h * 0.62),
             (ankle[0] + w * 0.26, ankle[1] - h * 0.34), (ankle[0] - w * 0.26, ankle[1] - h * 0.34)], s.trim[1], None)
    cv.dot(ankle[0] + side_dot(w), ankle[1] + h * 0.12, 1.0, s.trim[2])


def side_dot(w):
    return w * 0.66


def front_arm_points(b: Build, pose: Pose, arm: Arm, side: float):
    """0 hangs at the hip, 100 swings the fist up to chest height."""
    sh = (b.cx + pose.hip_dx + side * b.shoulder_r * 0.74,
          b.hip_y + pose.hip_dy - b.torso + 2.0)
    lift = max(0.0, min(100.0, arm.shoulder)) / 100.0
    elbow = (sh[0] + side * (1.6 + lift * 3.2), sh[1] + b.arm_upper * (1.0 - lift * 0.60))
    wrist = (elbow[0] + side * (1.2 + lift * 1.4),
             elbow[1] + b.arm_lower * (1.0 - lift * 0.86))
    return sh, elbow, wrist, lift


def draw_front_arm(cv: Canvas, b: Build, s: Style, pose: Pose, arm: Arm, side: float, far=False):
    k = 0.68 if far else 1.0
    coat = dim(s.coat, k)
    glove = dim(s.gloves, k)
    sh, elbow, wrist, lift = front_arm_points(b, pose, arm, side)

    cv.capsule(sh, elbow, b.arm_r, coat)
    cv.capsule(elbow, wrist, b.arm_r * 0.80, coat)
    # Cuff
    cv.line((wrist[0] - b.arm_r * 0.7, wrist[1] - 1.2),
            (wrist[0] + b.arm_r * 0.7, wrist[1] - 1.2), 1.5, dim(s.shirt, k)[0])
    # Fist
    cv.dot(wrist[0], wrist[1], b.arm_r * 0.95, glove[1])
    cv.dot(wrist[0] - side * 0.6, wrist[1] - 0.9, b.arm_r * 0.55, glove[2])
    cv.line((wrist[0] - b.arm_r * 0.45, wrist[1] + 1.2),
            (wrist[0] + b.arm_r * 0.45, wrist[1] + 1.2), 0.6, dim(s.gloves, 0.5)[0], round_caps=False)
    if not far:
        cv.dot(wrist[0] - side * 1.4, wrist[1] - 0.4, 1.0, s.accent[1])
    return wrist


def draw_front_torso(cv: Canvas, b: Build, s: Style, pose: Pose):
    """Symmetric jacket front: zip, collar, two pockets, belt and hip pouches."""
    hip = front_hip(b, pose)
    cx = hip[0]
    lean = pose.torso * 0.34
    top = hip[1] - b.torso

    def pt(u, v):
        # u: 0 at the hem, 1 at the shoulders; v is horizontal pixels
        x = cx + v + lean * u * 3.0
        y = hip[1] - u * b.torso
        return (x, y)

    shoulder_w = b.shoulder_r
    hip_w = b.hip_r

    body = [pt(0.0, -hip_w), pt(0.55, -shoulder_w + 0.8), pt(1.0, -shoulder_w),
            pt(1.0, shoulder_w), pt(0.55, shoulder_w - 0.8), pt(0.0, hip_w)]
    cv.poly(body, s.coat[1])
    # Shoulder highlight and side shading
    cv.poly([pt(0.62, -shoulder_w + 1.6), pt(1.0, -shoulder_w + 1.4),
             pt(1.0, -shoulder_w + 4.0), pt(0.62, -shoulder_w + 4.4)], s.coat[2], None)
    cv.poly([pt(0.55, shoulder_w - 1.2), pt(1.0, shoulder_w - 0.4),
             pt(1.0, shoulder_w - 3.0), pt(0.55, shoulder_w - 3.6)], s.coat[0], None)

    # Shirt panel and zip
    cv.poly([pt(0.98, -3.4), pt(0.98, 3.4), pt(0.02, 3.0), pt(0.02, -3.0)], s.shirt[1], None)
    cv.poly([pt(0.86, -3.0), pt(0.86, 3.0), pt(0.5, 3.0), pt(0.5, -3.0)], s.shirt[0], None)
    cv.line(pt(0.5, 0.0), pt(0.02, 0.0), 0.7, s.coat[2], round_caps=False)
    cv.poly([pt(0.78, -1.2), pt(0.78, 0.6), pt(0.62, 0.6), pt(0.62, -1.2)], s.trim[1], None)

    # Collar wings
    cv.poly([pt(1.0, -3.0), pt(0.84, -6.0), pt(0.80, -2.2)], s.coat[2])
    cv.poly([pt(1.0, 3.0), pt(0.84, 6.0), pt(0.80, 2.2)], s.coat[0])

    # Chest pockets with flaps
    for side in (-1, 1):
        cv.poly([pt(0.72, side * (shoulder_w - 6.4)), pt(0.72, side * (shoulder_w - 2.6)),
                 pt(0.58, side * (shoulder_w - 2.4)), pt(0.58, side * (shoulder_w - 6.6))], s.coat[0])
        cv.poly([pt(0.70, side * (shoulder_w - 3.4)), pt(0.70, side * (shoulder_w - 2.6)),
                 pt(0.60, side * (shoulder_w - 2.4)), pt(0.60, side * (shoulder_w - 3.2))], s.accent[1], None)

    # Hem ribbing
    cv.poly([pt(0.06, -hip_w), pt(0.06, hip_w), pt(0.0, hip_w), pt(0.0, -hip_w)], s.coat[0], None)

    # Belt, buckle, pouches
    cv.poly([pt(0.02, -hip_w + 0.4), pt(0.18, -hip_w + 0.8),
             pt(0.18, hip_w - 0.8), pt(0.02, hip_w - 0.4)], s.shirt[1])
    cv.poly([pt(0.04, -2.8), pt(0.04, 2.8), pt(0.16, 2.8), pt(0.16, -2.8)], METAL[1])
    cv.poly([pt(0.06, 1.4), pt(0.06, 2.4), pt(0.15, 2.4), pt(0.15, 1.4)], s.accent[1], None)
    for side in (-1, 1):
        cv.poly([pt(-0.02, side * (hip_w - 1.0)), pt(0.14, side * (hip_w - 1.2)),
                 pt(0.12, side * (hip_w - 5.2)), pt(-0.02, side * (hip_w - 5.0))], s.shirt[0])

    if s.body_extra:
        s.body_extra(cv, b, s, pose, hip, (cx, top), Frame((cx, top), 0.0))
    return hip, (cx + lean * 3.0, top)


def draw_front_head(cv: Canvas, b: Build, s: Style, pose: Pose, shoulder):
    """Front-facing chibi head: symmetric visor, big hair, readable face."""
    cx = shoulder[0] + pose.head_dx * 0.5
    cy = shoulder[1] - b.neck - b.head_lift + pose.head_dy
    k = b.head_w / 13.0
    tilt = pose.head

    # Neck
    cv.capsule((shoulder[0], shoulder[1] + 1.0), (cx, cy + b.head_h * 0.5 * k),
               b.head_w * 0.38, s.skin)

    # Hair back mass, then helmet/hood shells so the face is never buried
    cv.ellipse(cx, cy - 3.2 * k, 15.4 * k, 17.4 * k, s.hair[1])
    draw_front_hair(cv, b, s, cx, cy, k, tilt, layer="back")
    # Ears
    for side in (-1, 1):
        cv.ellipse(cx + side * 12.4 * k, cy + 3.4 * k, 2.6 * k, 3.6 * k, s.skin[1])
    # Face
    cv.ellipse(cx, cy + 2.6 * k, 12.0 * k, 13.8 * k, s.skin[1])
    # Forehead and cheek light
    cv.ellipse(cx - 2.6 * k, cy + 3.0 * k, 5.6 * k, 7.0 * k, s.skin[2], None)
    # Chin shadow
    cv.ellipse(cx, cy + 13.4 * k, 5.6 * k, 2.2 * k, s.skin[0], None)

    if s.visor:
        draw_front_visor(cv, b, s, cx, cy, k)
    elif s.eyes:
        draw_front_eyes(cv, b, s, cx, cy, k)
    draw_front_hair(cv, b, s, cx, cy, k, tilt, layer="front")

    # Nose and mouth, dead centre
    cv.dot(cx, cy + 6.6 * k, 0.9 * k, s.skin[0])
    cv.poly([(cx - 2.6 * k, cy + 9.8 * k), (cx + 2.6 * k, cy + 9.8 * k),
             (cx + 2.0 * k, cy + 10.8 * k), (cx - 2.0 * k, cy + 10.8 * k)], ROSE, None)
    for side in (-1, 1):
        cv.dot(cx + side * 7.6 * k, cy + 8.2 * k, 1.5 * k, (232, 152, 146, 255))

    if s.head_extra:
        s.head_extra(cv, b, s, (cx, cy), Frame((cx, cy), tilt), k)


def draw_front_visor(cv: Canvas, b: Build, s: Style, cx, cy, k):
    lens = s.visor
    # Strap
    cv.capsule((cx - 13.0 * k, cy - 1.0 * k), (cx + 13.0 * k, cy - 1.0 * k), 1.7 * k, METAL)
    # Shell
    cv.poly([(cx - 12.8 * k, cy - 6.6 * k), (cx + 12.8 * k, cy - 6.6 * k),
             (cx + 12.4 * k, cy + 4.4 * k), (cx - 12.4 * k, cy + 4.4 * k)], OUTLINE, None)
    cv.poly([(cx - 11.8 * k, cy - 5.8 * k), (cx + 11.8 * k, cy - 5.8 * k),
             (cx + 11.4 * k, cy + 3.6 * k), (cx - 11.4 * k, cy + 3.6 * k)], METAL[0], None)
    # Two symmetric lenses
    for side in (-1, 1):
        lx = cx + side * 6.2 * k
        ly = cy - 1.0 * k
        cv.ellipse(lx, ly, 5.4 * k, 4.3 * k, lens[1])
        cv.ellipse(lx + side * 0.4 * k, ly + 1.4 * k, 2.9 * k, 1.7 * k, lens[0], None)
        cv.dot(lx - side * 2.0 * k, ly - 1.5 * k, 1.7 * k, lens[2])
        cv.dot(lx + side * 2.4 * k, ly - 0.4 * k, 0.8 * k, lens[2])
        # Temple clamp
        cv.poly([(cx + side * 12.2 * k, cy - 5.4 * k), (cx + side * 12.6 * k, cy - 5.4 * k),
                 (cx + side * 12.6 * k, cy + 2.6 * k), (cx + side * 12.2 * k, cy + 2.6 * k)], s.accent[0], None)
    # Bridge
    cv.poly([(cx - 1.4 * k, cy - 3.6 * k), (cx + 1.4 * k, cy - 3.6 * k),
             (cx + 1.4 * k, cy + 2.2 * k), (cx - 1.4 * k, cy + 2.2 * k)], METAL[2], None)


def draw_front_eyes(cv: Canvas, b: Build, s: Style, cx, cy, k):
    for side in (-1, 1):
        ex = cx + side * 6.6 * k
        ey = cy + 0.6 * k
        cv.ellipse(ex, ey, 4.2 * k, 4.6 * k, (240, 246, 255, 255))
        cv.ellipse(ex, ey, 3.0 * k, 3.4 * k, s.accent[0], None)
        cv.ellipse(ex, ey, 2.0 * k, 2.2 * k, s.accent[1], None)
        cv.dot(ex - side * 0.8 * k, ey - 1.4 * k, 1.0 * k, (252, 252, 255, 255))
        cv.line((ex - 3.4 * k, ey - 4.4 * k), (ex + 3.4 * k, ey - 4.2 * k), 1.0, OUTLINE, round_caps=False)


def draw_front_hair(cv: Canvas, b: Build, s: Style, cx, cy, k, tilt, layer="front"):
    style = s.hair_style
    if layer == "back":
        if style == "hood":
            cv.poly([(cx - 14.4 * k, cy + 12.0 * k), (cx - 15.4 * k, cy - 8.0 * k),
                     (cx, cy - 17.4 * k), (cx + 15.4 * k, cy - 8.0 * k),
                     (cx + 14.4 * k, cy + 12.0 * k), (cx + 8.0 * k, cy + 14.0 * k),
                     (cx, cy + 7.0 * k), (cx - 8.0 * k, cy + 14.0 * k)], s.coat[1])
        elif style == "helmet":
            cv.ellipse(cx, cy - 2.4 * k, b.head_w * k + 1.6, b.head_h * 0.96 * k, s.coat[1])
            cv.ellipse(cx - b.head_w * 0.28 * k, cy - b.head_h * 0.52 * k,
                       b.head_w * 0.46 * k, b.head_h * 0.20 * k, s.coat[2], None)
        return
    if style == "bob":
        # Fringe: a wide bang with a centre parting and two long locks
        cv.poly([(cx - 13.0 * k, cy - 6.0 * k), (cx - 11.0 * k, cy - 15.0 * k),
                 (cx - 2.0 * k, cy - 16.2 * k), (cx - 1.0 * k, cy - 6.6 * k)], s.hair[1])
        cv.poly([(cx + 1.0 * k, cy - 6.6 * k), (cx + 3.0 * k, cy - 16.2 * k),
                 (cx + 11.4 * k, cy - 14.6 * k), (cx + 13.0 * k, cy - 5.6 * k)], s.hair[1])
        cv.poly([(cx - 11.4 * k, cy - 12.4 * k), (cx - 4.0 * k, cy - 15.2 * k),
                 (cx - 3.0 * k, cy - 8.0 * k), (cx - 10.4 * k, cy - 7.0 * k)], s.hair[2], None)
        # Side locks past the cheeks
        for side in (-1, 1):
            cv.poly([(cx + side * 12.6 * k, cy - 8.0 * k), (cx + side * 14.0 * k, cy + 8.0 * k),
                     (cx + side * 10.6 * k, cy + 15.0 * k), (cx + side * 8.6 * k, cy + 6.0 * k)], s.hair[1])
            cv.poly([(cx + side * 8.6 * k, cy + 4.0 * k), (cx + side * 10.6 * k, cy + 14.0 * k),
                     (cx + side * 9.0 * k, cy + 14.4 * k), (cx + side * 7.4 * k, cy + 4.4 * k)], s.hair[0], None)
        # Crown shine
        cv.ellipse(cx - 2.0 * k, cy - 12.8 * k, 5.6 * k, 1.8 * k, s.hair[2], None)
    elif style == "spiky":
        for i in range(9):
            a = -2.2 + i * 0.30
            tip = (cx + math.sin(a) * (b.head_w * k + 4.4), cy - math.cos(a) * (b.head_h * k + 3.2))
            s1 = (cx + math.sin(a - 0.26) * (b.head_w * 0.92 * k), cy - math.cos(a - 0.26) * (b.head_h * 0.88 * k))
            s2 = (cx + math.sin(a + 0.26) * (b.head_w * 0.92 * k), cy - math.cos(a + 0.26) * (b.head_h * 0.88 * k))
            cv.poly([tip, s1, s2], s.hair[0] if i % 2 else s.hair[1])
    elif style == "hood":
        # Hood brim above the brows, drawn in front of the face.
        cv.poly([(cx - 13.0 * k, cy - 4.0 * k), (cx - 13.6 * k, cy - 10.0 * k),
                 (cx, cy - 16.4 * k), (cx + 13.6 * k, cy - 10.0 * k),
                 (cx + 13.0 * k, cy - 4.0 * k), (cx + 8.0 * k, cy - 6.4 * k),
                 (cx, cy - 8.4 * k), (cx - 8.0 * k, cy - 6.4 * k)], s.coat[1])
        cv.poly([(cx - 8.0 * k, cy - 6.4 * k), (cx, cy - 8.4 * k), (cx + 8.0 * k, cy - 6.4 * k),
                 (cx + 6.0 * k, cy - 9.0 * k), (cx, cy - 10.6 * k), (cx - 6.0 * k, cy - 9.0 * k)], s.coat[2], None)
    elif style == "helmet":
        # Visor slit across the helmet front.
        cv.poly([(cx - 7.4 * k, cy - 0.6 * k), (cx + 7.4 * k, cy - 0.6 * k),
                 (cx + 7.0 * k, cy + 2.6 * k), (cx - 7.0 * k, cy + 2.6 * k)], s.accent[1], None)
