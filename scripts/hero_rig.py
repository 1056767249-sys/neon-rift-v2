"""Animate the repainted hero cutout with a light bone rig.

The hero stands with the gun arm out, so the upper body is nearly static and all
the locomotion lives in the legs.  The cutout is sliced at the gap between the
legs, which lets each leg swing on its own hip without any visible seam; the
jacket then covers the hip joint, exactly as it does on the reference figure.

Outputs a packed strip plus a frame table matching ``src/actor_frames.rs``.
"""

from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

SRC = OUT / "ref_hero.png"

# Joints in source pixels of the 172x266 cutout.
J = {
    "hip": (86.0, 190.0),
    "neck": (86.0, 102.0),
    "head_top": (86.0, 10.0),
    "hip_l": (56.0, 186.0),
    "ankle_l": (50.0, 260.0),
    "hip_r": (116.0, 186.0),
    "ankle_r": (122.0, 260.0),
    "shoot_sh": (110.0, 104.0),
    "shoot_hd": (168.0, 118.0),
}

# name -> (box, pivot, tip)
PARTS = {
    "leg_l": ((28, 172, 87, 266), "hip_l", "ankle_l"),
    "leg_r": ((85, 172, 144, 266), "hip_r", "ankle_r"),
    "torso": ((30, 92, 150, 214), "hip", "neck"),
    "head": ((26, 0, 152, 108), "neck", "head_top"),
    "armR": ((96, 52, 172, 140), "shoot_sh", "shoot_hd"),
}

ORDER = ["leg_l", "leg_r", "torso", "head", "armR"]
RIGID = {"head", "armR"}

TARGET_H = 152


def _rot(p, o, deg):
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)
    dx, dy = p[0] - o[0], p[1] - o[1]
    return (o[0] + ca * dx - sa * dy, o[1] + sa * dx + ca * dy)


class Rig:
    def __init__(self, src: Image.Image) -> None:
        self.src = src
        self.size = src.size
        self.layers = {}
        for name, (box, _p, _t) in PARTS.items():
            layer = src.copy()
            mask = Image.new("L", self.size, 0)
            ImageDraw.Draw(mask).rectangle(box, fill=255)
            layer.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
            self.layers[name] = layer

    def warp(self, layer, p1, t1, p2, t2, rigid=False):
        vx, vy = t1[0] - p1[0], t1[1] - p1[1]
        wx, wy = t2[0] - p2[0], t2[1] - p2[1]
        lv = math.hypot(vx, vy)
        lw = math.hypot(wx, wy)
        if lv < 1e-3:
            return layer
        s = 1.0 if rigid else max(lw / lv, 1e-3)
        ang = math.atan2(wy, wx) - math.atan2(vy, vx)
        ca, sa = math.cos(ang), math.sin(ang)
        return layer.transform(
            self.size, Image.AFFINE,
            (ca / s, sa / s, p1[0] - (ca * p2[0] + sa * p2[1]) / s,
             -sa / s, ca / s, p1[1] + (sa * p2[0] - ca * p2[1]) / s),
            Image.BICUBIC)

    def pose(self, off: dict[str, tuple[float, float]], tilt: float = 0.0):
        j = {k: (v[0] + off.get(k, (0, 0))[0], v[1] + off.get(k, (0, 0))[1])
             for k, v in J.items()}
        if tilt:
            ca, sa = math.cos(tilt), math.sin(tilt)
            hx, hy = j["hip"]
            for k in ("neck", "head_top", "shoot_sh", "shoot_hd"):
                x, y = j[k]
                dx, dy = x - hx, y - hy
                j[k] = (hx + ca * dx - sa * dy, hy + sa * dx + ca * dy)
        c = Image.new("RGBA", self.size, (0, 0, 0, 0))
        for name in ORDER:
            _box, pj, tj = PARTS[name]
            c.alpha_composite(self.warp(self.layers[name], J[pj], J[tj],
                                        j[pj], j[tj], name in RIGID))
        return c


def idle(rig):
    out = []
    for i in range(6):
        t = i / 6
        b = math.sin(2 * math.pi * t)
        out.append(rig.pose({"hip": (0, 1.6 * b), "neck": (0, -1.8 * b),
                             "head_top": (0, -2.6 * b),
                             "hip_l": (0, 1.2 * b), "hip_r": (0, 1.2 * b)},
                            math.radians(0.5 * b)))
    return out


def run(rig):
    """Alternating leg drive; the gun arm is held steady, as a shooter would."""
    out = []
    n = 8
    for i in range(n):
        p = i / n
        lift_l = max(0.0, math.sin(2 * math.pi * (p - 0.5))) ** 0.8
        lift_r = max(0.0, math.sin(2 * math.pi * p)) ** 0.8
        bob = -8.0 * math.cos(4 * math.pi * p)
        off = {
            "hip": (0, bob), "neck": (0, bob), "head_top": (0, bob),
            "shoot_sh": (0, bob * 0.5), "shoot_hd": (0, bob * 0.5),
            "hip_l": (-2.5 * lift_l, bob), "hip_r": (2.5 * lift_r, bob),
            "ankle_l": (-8 * lift_l, -26 * lift_l),
            "ankle_r": (8 * lift_r, -26 * lift_r),
        }
        out.append(rig.pose(off, math.radians(-3.0 + 1.4 * math.sin(2 * math.pi * p))))
    return out


def jump(rig):
    specs = [(6, 0, 0), (-2, 12, 10), (-4, 26, 20), (2, 9, 8)]  # hip_dy, tuck, arm
    out = []
    for hip_dy, tuck, arm in specs:
        off = {"hip": (0, hip_dy), "neck": (0, hip_dy * 0.8),
               "head_top": (0, hip_dy * 0.7),
               "hip_l": (0, hip_dy), "hip_r": (0, hip_dy),
               "ankle_l": (-6, hip_dy - tuck), "ankle_r": (6, hip_dy - tuck),
               "shoot_sh": (0, -arm * 0.3), "shoot_hd": (0, -arm)}
        out.append(rig.pose(off, math.radians(-3 + tuck * 0.4)))
    return out


def dash(rig):
    out = []
    for i in range(3):
        k = [0, -4, 4][i]
        off = {"hip": (2, 3), "neck": (3, 1), "head_top": (4, 0),
               "hip_l": (0, 5), "hip_r": (0, 5),
               "ankle_l": (-12, -10 + k), "ankle_r": (14, 8 - k),
               "shoot_sh": (-2, -2), "shoot_hd": (0, 0)}
        out.append(rig.pose(off, math.radians(-10 + i)))
    return out


def pack(frames, scale):
    w = int(round(frames[0].width * scale))
    h = int(round(frames[0].height * scale))
    sheet = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        sheet.paste(f.resize((w, h), Image.LANCZOS), (i * w, 0))
    return sheet, w, h


def main():
    src = Image.open(SRC).convert("RGBA")
    rig = Rig(src)
    scale = TARGET_H / src.height

    tracks = [("idle", idle(rig), 6, 6), ("run", run(rig), 8, 14),
              ("jump", jump(rig), 4, 10), ("dash", dash(rig), 3, 18)]
    allf, table, start = [], [], 0
    for name, frames, fps_n, fps in tracks:
        table.append((name, start, len(frames), fps))
        start += len(frames)
        allf.extend(frames)

    sheet, fw, fh = pack(allf, scale)
    sheet.save(OUT / "actor_karen.png")
    print("hero sheet", sheet.size, "frame", fw, fh)
    print("tracks", table)

    cols = 8
    rows = (len(allf) + cols - 1) // cols
    contact = Image.new("RGBA", (cols * (fw + 5), rows * (fh + 5)), (22, 20, 32, 255))
    for i in range(len(allf)):
        contact.alpha_composite(sheet.crop((i * fw, 0, (i + 1) * fw, fh)),
                                ((i % cols) * (fw + 5), (i // cols) * (fh + 5)))
    contact.save(PREVIEW / "hero_frames.png")
    print("contact", contact.size)


if __name__ == "__main__":
    main()
