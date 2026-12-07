"""Render animation frames from the hand-painted reference cutout.

This is the "A" half of the art plan: the painted figure supplies every pixel of
shape, colour and shading, and a bone rig deforms it.  Each body part is a bone
with a ``pivot -> tip`` pair; posing means moving the joints, and the part is
warped by the similarity transform that maps its rest bone onto the posed bone.
That keeps neighbouring parts welded at the shared joint, so the silhouette does
not tear when a limb swings.

The "C" half lives in the joint patches and the lighting clean-up: seams at the
shoulder, elbow, hip, knee and ankle are covered with a disc sampled from the
painted source, so the deformation reads as muscle rather than card overlap.
"""

from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
REF = ROOT / "assets" / "ref"
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

# ---------------------------------------------------------------- rig geometry
# Rest joints, measured off the 282x756 cutout.
REST: dict[str, tuple[float, float]] = {
    "hip": (141.0, 418.0),
    "neck": (141.0, 214.0),
    "head_top": (141.0, 24.0),
    "sh_l": (66.0, 234.0),
    "el_l": (50.0, 350.0),
    "hand_l": (47.0, 466.0),
    "sh_r": (216.0, 232.0),
    "el_r": (232.0, 350.0),
    "hand_r": (235.0, 466.0),
    "hip_l": (108.0, 420.0),
    "knee_l": (101.0, 558.0),
    "ankle_l": (95.0, 630.0),
    "toe_l": (95.0, 716.0),
    "hip_r": (174.0, 420.0),
    "knee_r": (181.0, 558.0),
    "ankle_r": (187.0, 630.0),
    "toe_r": (187.0, 716.0),
}

# name -> (crop box, pivot joint, tip joint)
PARTS: dict[str, tuple[tuple[int, int, int, int], str, str]] = {
    "uarm_l": ((28, 216, 92, 358), "sh_l", "el_l"),
    "farm_l": ((26, 336, 84, 404), "el_l", "hand_l"),
    "hand_l": ((22, 392, 86, 494), "el_l", "hand_l"),
    "uarm_r": ((190, 214, 254, 358), "sh_r", "el_r"),
    "farm_r": ((204, 336, 258, 404), "el_r", "hand_r"),
    "hand_r": ((202, 392, 262, 494), "el_r", "hand_r"),
    "thigh_l": ((58, 430, 142, 574), "hip_l", "knee_l"),
    "shin_l": ((58, 542, 142, 664), "knee_l", "ankle_l"),
    "foot_l": ((48, 616, 148, 738), "ankle_l", "toe_l"),
    "thigh_r": ((142, 430, 224, 574), "hip_r", "knee_r"),
    "shin_r": ((142, 542, 224, 664), "knee_r", "ankle_r"),
    "foot_r": ((140, 616, 242, 738), "ankle_r", "toe_r"),
    "torso": ((78, 198, 208, 442), "hip", "neck"),
    "head": ((48, 0, 236, 238), "neck", "head_top"),
}

# Back-to-front draw order.  Left side of the sheet is treated as the far side.
# Legs go behind the jacket so the hem always covers the hip seam; both arms sit
# in front of the torso, which is where they are in the painting.
ORDER = [
    "thigh_l",
    "shin_l",
    "foot_l",
    "thigh_r",
    "shin_r",
    "foot_r",
    "torso",
    "uarm_l",
    "farm_l",
    "hand_l",
    "uarm_r",
    "farm_r",
    "hand_r",
    "head",
]

# Bones that never stretch: the ribcage, skull, gloves and boots are rigid props.
RIGID = {"torso", "head", "hand_l", "hand_r", "foot_l", "foot_r"}

# Seam covers: (joint, radius, drawn before which part).
PATCHES: list[tuple[str, float, str]] = [
    ("el_l", 13.0, "uarm_l"),
    ("el_r", 13.0, "uarm_r"),
    ("knee_l", 15.0, "shin_l"),
    ("knee_r", 15.0, "shin_r"),
    ("ankle_l", 13.0, "foot_l"),
    ("ankle_r", 13.0, "foot_r"),
    ("sh_l", 15.0, "uarm_l"),
    ("sh_r", 15.0, "uarm_r"),
    ("hip_l", 15.0, "thigh_l"),
    ("hip_r", 15.0, "thigh_r"),
]


def _sample(src: Image.Image, cx: float, cy: float, r: int = 6) -> tuple[int, int, int, int]:
    """Median-ish colour around a joint, used as the seam patch fill."""
    xs: list[int] = []
    ys: list[int] = []
    px = src.load()
    acc = [0, 0, 0]
    n = 0
    for y in range(int(cy) - r, int(cy) + r + 1):
        for x in range(int(cx) - r, int(cx) + r + 1):
            if 0 <= x < src.width and 0 <= y < src.height:
                c = px[x, y]
                if c[3] > 200:
                    acc[0] += c[0]
                    acc[1] += c[1]
                    acc[2] += c[2]
                    n += 1
    if not n:
        return (0, 0, 0, 0)
    return (acc[0] // n, acc[1] // n, acc[2] // n, 255)


class Rig:
    def __init__(self, src: Image.Image) -> None:
        self.src = src
        self.size = src.size
        self.layers: dict[str, Image.Image] = {}
        for name, (box, _p, _t) in PARTS.items():
            layer = src.copy()
            mask = Image.new("L", self.size, 0)
            ImageDraw.Draw(mask).rectangle(box, fill=255)
            layer.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
            self.layers[name] = layer

        self.patch_col: dict[str, tuple[int, int, int, int]] = {}
        self.patch_img: dict[str, Image.Image] = {}
        for joint, radius, _ in PATCHES:
            col = _sample(src, *REST[joint])
            self.patch_col[joint] = col
            d = int(radius * 2) + 1
            disc = Image.new("RGBA", (d, d), (0, 0, 0, 0))
            ImageDraw.Draw(disc).ellipse((0, 0, d - 1, d - 1), fill=col)
            disc = disc.filter(ImageFilter.GaussianBlur(1.6))
            self.patch_img[joint] = disc

    # ------------------------------------------------------------------ warping
    def _warp(self, layer: Image.Image, p1, t1, p2, t2, rigid: bool = False) -> Image.Image:
        """Similarity transform taking rest bone p1->t1 onto posed bone p2->t2."""
        vx, vy = t1[0] - p1[0], t1[1] - p1[1]
        wx, wy = t2[0] - p2[0], t2[1] - p2[1]
        lv = math.hypot(vx, vy)
        lw = math.hypot(wx, wy)
        if lv < 1e-3:
            return layer
        s = 1.0 if rigid else max(lw / lv, 1e-3)
        ang = math.atan2(wy, wx) - math.atan2(vy, vx)
        ca, sa = math.cos(ang), math.sin(ang)
        a = ca / s
        b = sa / s
        c = p1[0] - (ca * p2[0] + sa * p2[1]) / s
        d = -sa / s
        e = ca / s
        f = p1[1] + (sa * p2[0] - ca * p2[1]) / s
        return layer.transform(self.size, Image.AFFINE, (a, b, c, d, e, f), Image.BICUBIC)

    # ------------------------------------------------------------------ posing
    def pose(self, offsets: dict[str, tuple[float, float]], tilt: float = 0.0) -> Image.Image:
        j = {k: (v[0] + offsets.get(k, (0.0, 0.0))[0], v[1] + offsets.get(k, (0.0, 0.0))[1])
             for k, v in REST.items()}

        # Rigid torso tilt about the hip keeps the spine reading as one piece.
        if tilt:
            ca, sa = math.cos(tilt), math.sin(tilt)
            hx, hy = j["hip"]
            for k in ("neck", "head_top", "sh_l", "el_l", "hand_l", "sh_r", "el_r", "hand_r"):
                x, y = j[k]
                dx, dy = x - hx, y - hy
                j[k] = (hx + ca * dx - sa * dy, hy + sa * dx + ca * dy)

        canvas = Image.new("RGBA", self.size, (0, 0, 0, 0))
        for name in ORDER:
            for joint, radius, before in PATCHES:
                if before == name:
                    disc = self.patch_img[joint]
                    x, y = j[joint]
                    canvas.alpha_composite(disc, (int(x - radius), int(y - radius)))
            box, pj, tj = PARTS[name]
            p1, t1 = REST[pj], REST[tj]
            p2, t2 = j[pj], j[tj]
            canvas.alpha_composite(
                self._warp(self.layers[name], p1, t1, p2, t2, name in RIGID)
            )
        return canvas


# --------------------------------------------------------------------- motion
def _rot(p, origin, deg):
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)
    dx, dy = p[0] - origin[0], p[1] - origin[1]
    return (origin[0] + ca * dx - sa * dy, origin[1] + sa * dx + ca * dy)


def _along(origin, target, k, deg=0.0):
    """Slide *target* toward *origin* to length factor *k*, then swing it."""
    p = (origin[0] + (target[0] - origin[0]) * k, origin[1] + (target[1] - origin[1]) * k)
    return _rot(p, origin, deg)


def _leg(pose: dict, side: str, phase: float, bend: float) -> None:
    """One leg through a front-view stride.

    ``phase`` 0 is foot-strike, 0.25 mid-stance, 0.5 toe-off, 0.75 peak swing.
    Head-on, a limb swinging along the depth axis foreshortens, so each bone is
    shortened along its own axis (never squashed across it) and swung slightly
    outward, which keeps the knee and ankle silhouette believable.
    """
    swing = max(0.0, math.sin(2 * math.pi * (phase - 0.5))) if phase > 0.5 else 0.0
    swing = swing ** 0.8
    stance = math.sin(2 * math.pi * phase) ** 2 if phase <= 0.5 else 0.0
    out = -1.0 if side == "l" else 1.0

    hip0 = REST[f"hip_{side}"]
    knee0 = REST[f"knee_{side}"]
    ankle0 = REST[f"ankle_{side}"]
    toe0 = REST[f"toe_{side}"]

    # Thigh drives toward the camera during the swing: it shortens and flares.
    knee = _along(hip0, knee0, 1.0 - 0.52 * swing, out * 12.0 * swing)
    # Shin folds under: strong foreshortening plus outward swing.
    v_shin = (ankle0[0] - knee0[0], ankle0[1] - knee0[1])
    k_shin = 1.0 - 0.50 * swing
    ankle = (knee[0] + v_shin[0] * k_shin, knee[1] + v_shin[1] * k_shin)
    ankle = _rot(ankle, knee, out * 14.0 * swing)
    # Boot trails the ankle.
    v_foot = (toe0[0] - ankle0[0], toe0[1] - ankle0[1])
    k_foot = 1.0 - 0.26 * swing
    toe = (ankle[0] + v_foot[0] * k_foot, ankle[1] + v_foot[1] * k_foot)
    toe = _rot(toe, ankle, out * 18.0 * swing)

    # Loaded support knee: the pelvis sinks, the knee stays put.
    drop = stance * bend
    pose[f"hip_{side}"] = (0.0, drop)
    pose[f"knee_{side}"] = (knee[0] - knee0[0], knee[1] - knee0[1])
    pose[f"ankle_{side}"] = (ankle[0] - ankle0[0], ankle[1] - ankle0[1])
    pose[f"toe_{side}"] = (toe[0] - toe0[0], toe[1] - toe0[1])


def _arm(pose: dict, side: str, phase: float, reach: float) -> None:
    """Counter-swing arm.

    Forward swing folds the forearm up toward the chest; head-on the forearm
    all but vanishes into the depth axis, so it shortens hard while the glove
    (a rigid prop) keeps its size and lands at chest height.
    """
    s = math.sin(2 * math.pi * phase)
    up = max(0.0, s) ** 0.7
    back = max(0.0, -s) ** 0.7
    out = -1.0 if side == "l" else 1.0

    sh0 = REST[f"sh_{side}"]
    el0 = REST[f"el_{side}"]
    hand0 = REST[f"hand_{side}"]

    upper = _along(sh0, el0, 1.0 - 0.34 * up + 0.04 * back, out * 9.0 * up)
    v_fore = (hand0[0] - el0[0], hand0[1] - el0[1])
    k_fore = 1.0 - 0.80 * up + 0.05 * back
    hand = (upper[0] + v_fore[0] * k_fore, upper[1] + v_fore[1] * k_fore)
    hand = _rot(hand, upper, out * 14.0 * up)

    pose[f"sh_{side}"] = (0.0, -reach * 0.10 * up + 2.0 * back)
    pose[f"el_{side}"] = (upper[0] - el0[0], upper[1] - el0[1])
    pose[f"hand_{side}"] = (hand[0] - hand0[0], hand[1] - hand0[1])


def idle_frames(rig: Rig) -> list[Image.Image]:
    out = []
    n = 6
    for i in range(n):
        t = i / n
        breath = math.sin(2 * math.pi * t)
        o: dict[str, tuple[float, float]] = {}
        o["hip"] = (0.0, 1.8 * breath)
        o["neck"] = (0.0, -2.0 * breath)
        o["head_top"] = (0.0, -4.0 * breath)
        for side in ("l", "r"):
            o[f"sh_{side}"] = (0.0, -3.0 * breath)
            o[f"el_{side}"] = (0.0, -2.4 * breath)
            o[f"hand_{side}"] = (0.0, -1.6 * breath)
            o[f"knee_{side}"] = (0.0, -0.8 * breath)
        # A slow weight shift keeps the pose from looking frozen.
        sway = math.sin(2 * math.pi * t * 0.5) * 2.6
        o["hip"] = (o["hip"][0] + sway, o["hip"][1])
        o["neck"] = (o["neck"][0] + sway * 0.7, o["neck"][1])
        o["head_top"] = (o["head_top"][0] + sway * 0.55, o["head_top"][1])
        out.append(rig.pose(o))
    return out


def run_frames(rig: Rig) -> list[Image.Image]:
    out = []
    n = 8
    for i in range(n):
        p = i / n
        o: dict[str, tuple[float, float]] = {}
        _leg(o, "l", p, 15.0)
        _leg(o, "r", (p + 0.5) % 1.0, 15.0)
        _arm(o, "l", (p + 0.5) % 1.0, 104.0)
        _arm(o, "r", p, 104.0)

        # Two bounces per stride: lowest just after each foot strike.
        bob = -12.0 * math.cos(4 * math.pi * p)
        for k in ("hip", "neck", "head_top", "sh_l", "sh_r", "el_l", "el_r",
                  "hand_l", "hand_r", "hip_l", "hip_r"):
            dx, dy = o.get(k, (0.0, 0.0))
            o[k] = (dx, dy + bob)

        tilt = math.radians(-5.0) + math.radians(2.5) * math.sin(2 * math.pi * p)
        out.append(rig.pose(o, tilt))
    return out


def jump_frames(rig: Rig) -> list[Image.Image]:
    """Crouch, launch, apex tuck, falling reach."""
    specs = [
        # (hip_dy, knee_lift, ankle_lift, arm_up, tilt_deg)
        (10.0, 4.0, 8.0, 6.0, 2.0),
        (-4.0, 24.0, 40.0, 52.0, -5.0),
        (-10.0, 74.0, 112.0, 62.0, -2.0),
        (4.0, 16.0, 24.0, 26.0, 7.0),
    ]
    out = []
    for hip_dy, kl, al, au, tilt in specs:
        o: dict[str, tuple[float, float]] = {}
        for side in ("l", "r"):
            o[f"hip_{side}"] = (0.0, hip_dy)
            o[f"knee_{side}"] = (0.0, hip_dy - kl)
            o[f"ankle_{side}"] = (0.0, hip_dy - al * 0.72)
            o[f"toe_{side}"] = (0.0, hip_dy - al * 0.80)
            o[f"sh_{side}"] = (0.0, -au * 0.14)
            o[f"el_{side}"] = (0.0, -au * 0.52)
            o[f"hand_{side}"] = (0.0, -au)
        o["hip"] = (0.0, hip_dy)
        o["neck"] = (0.0, hip_dy * 0.8)
        o["head_top"] = (0.0, hip_dy * 0.75 - 2.0)
        out.append(rig.pose(o, math.radians(tilt)))
    return out


def dash_frames(rig: Rig) -> list[Image.Image]:
    out = []
    for i in range(3):
        o: dict[str, tuple[float, float]] = {}
        stagger = [0.0, -6.0, 6.0][i]
        # Leading leg thrust forward, trailing leg kicked back and high.
        o["hip_l"] = (0.0, 8.0)
        o["knee_l"] = (-12.0, -30.0 + stagger)
        o["ankle_l"] = (-16.0, -52.0 + stagger)
        o["toe_l"] = (-20.0, -64.0 + stagger)
        o["hip_r"] = (0.0, 8.0)
        o["knee_r"] = (16.0, 14.0 - stagger)
        o["ankle_r"] = (22.0, 30.0 - stagger)
        o["toe_r"] = (26.0, 38.0 - stagger)
        for side in ("l", "r"):
            o[f"sh_{side}"] = (0.0, -8.0)
            o[f"el_{side}"] = (0.0, -16.0)
            o[f"hand_{side}"] = (0.0, -26.0)
        o["hip"] = (0.0, 6.0)
        o["neck"] = (4.0, 2.0)
        o["head_top"] = (6.0, 0.0)
        out.append(rig.pose(o, math.radians(-11.0 + i * 1.5)))
    return out


# ---------------------------------------------------------------------- sheet
TARGET_H = 152


def build_sheet(frames: list[Image.Image], scale: float) -> tuple[Image.Image, int, int]:
    w = int(round(frames[0].width * scale))
    h = int(round(frames[0].height * scale))
    sheet = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        small = f.resize((w, h), Image.LANCZOS)
        sheet.paste(small, (i * w, 0))
    return sheet, w, h


def main() -> None:
    src = Image.open(REF / "karen_full.png").convert("RGBA")
    rig = Rig(src)

    scale = TARGET_H / src.height
    track_defs = [
        ("idle", idle_frames(rig), 6),
        ("run", run_frames(rig), 14),
        ("jump", jump_frames(rig), 10),
        ("dash", dash_frames(rig), 18),
    ]

    # One packed sheet keeps every track at the same frame size.
    allframes: list[Image.Image] = []
    tracks = []
    start = 0
    for name, frames, fps in track_defs:
        tracks.append((name, start, len(frames), fps))
        start += len(frames)
        allframes.extend(frames)

    sheet, fw, fh = build_sheet(allframes, scale)
    OUT.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT / "actor_karen.png")
    print(f"sheet {sheet.size} frame {fw}x{fh} tracks {[(t[0], t[1], t[2]) for t in tracks]}")

    # Contact sheet for eyeballing.
    cols = 8
    rows = (len(allframes) + cols - 1) // cols
    pad = 6
    contact = Image.new("RGBA", (cols * (fw + pad), rows * (fh + pad)), (22, 20, 32, 255))
    for i in range(len(allframes)):
        x = (i % cols) * (fw + pad) + pad // 2
        y = (i // cols) * (fh + pad) + pad // 2
        contact.alpha_composite(sheet.crop((i * fw, 0, (i + 1) * fw, fh)), (x, y))
    contact.save(PREVIEW / "karen_frames.png")
    print("contact", contact.size)

    # Single big idle frame for close inspection.
    idle_frames(rig)[0].resize((src.width * 2, src.height * 2), Image.LANCZOS).save(
        PREVIEW / "karen_big.png"
    )


if __name__ == "__main__":
    main()
