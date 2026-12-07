"""Turn the reference monster sheet into the game's enemy sprites.

Each entry pairs a game slot with a box on ``grid_1.png``.  The box only has to
be roughly right - ``repaint.body_mask`` keeps the largest connected blob inside
it, so the figure is lifted cleanly even when the box overshoots.

Output for every enemy is a horizontal strip of idle frames.  The creatures are
rigid machines, so the animation is the sort of thing a hard-surface prop does:
a slow hover, a breath cycle, a small settle on the beat.  Soft bodies would want
a bone rig; these do not.
"""

from __future__ import annotations

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageFilter

import repaint as R

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

# slot -> (sheet, box, target height, frame count, motion)
# motion: hover | breathe | sway | pulse
ENEMIES = {
    "drone":   ("grid_1.png", (22, 78, 305, 292), 56, 6, "hover"),
    "hunter":  ("grid_1.png", (310, 80, 545, 315), 76, 6, "settle"),
    "zombie":  ("grid_1.png", (585, 85, 775, 315), 78, 6, "sway"),
    "boss":    ("grid_1.png", (872, 50, 1350, 402), 136, 8, "pulse"),
    "shooter": ("grid_1.png", (68, 372, 312, 578), 72, 6, "settle"),
    "ghost":   ("grid_1.png", (330, 380, 520, 570), 72, 6, "hover"),
    "blade":   ("grid_1.png", (915, 532, 1200, 888), 118, 6, "breathe"),
}


# Figures standing in front of a coloured light bloom: the bloom is brighter
# than the subject, so it cannot be cut by distance - only by hue.
PURGE = {
    "blade": lambda c: c[2] > c[1] + 26 and c[0] < c[2] and c[0] + c[1] > 40,
    "zombie": lambda c: c[1] > 60 and c[2] > 60 and c[0] < 40 and c[2] > c[0] + 34,
}


def purge_hue(mask: Image.Image, crop: Image.Image, pred) -> Image.Image:
    """Drop pixels matching a background bloom hue, then re-solidify the body."""
    w, h = mask.size
    mp = mask.load()
    px = crop.load()
    for y in range(h):
        for x in range(w):
            if mp[x, y] and pred(px[x, y]):
                mp[x, y] = 0
    return R.solidify(mask)


EXTRA = {"shooter": (2, "burst"), "boss": (3, "slam")}


def frame_variants(base: Image.Image, count: int, motion: str) -> list[Image.Image]:
    w, h = base.size
    out: list[Image.Image] = []
    for i in range(count):
        t = i / count
        phase = 2 * math.pi * t
        dy = 0.0
        scale = 1.0
        alpha = 255
        if motion == "hover":
            dy = -3.0 * math.sin(phase)
        elif motion == "breathe":
            scale = 1.0 + 0.018 * math.sin(phase)
            dy = -1.2 * math.sin(phase)
        elif motion == "settle":
            dy = 1.6 * abs(math.sin(phase))
            scale = 1.0 + 0.012 * abs(math.sin(phase))
        elif motion == "sway":
            dy = -1.4 * math.sin(phase)
            scale = 1.0 + 0.02 * math.sin(phase * 2)
        elif motion == "burst":
            scale = 1.0 + 0.055 * (1 if i % 2 == 0 else 0.4)
            dy = -2.0
        elif motion == "slam":
            scale = 1.0 - 0.05 * math.sin(math.pi * t)
            dy = 5.0 * math.sin(math.pi * t)
        elif motion == "pulse":
            scale = 1.0 + 0.035 * math.sin(phase)
            dy = -2.0 * math.sin(phase * 0.5)
        sw = max(1, int(round(w * scale)))
        sh = max(1, int(round(h * scale)))
        f = base.resize((sw, sh), Image.LANCZOS)
        canvas = Image.new("RGBA", (w, h + 8), (0, 0, 0, 0))
        canvas.alpha_composite(f, ((w - sw) // 2, int(base.getbbox()[1] + 4 + dy) - base.getbbox()[1]))
        if alpha < 255:
            a = canvas.getchannel("A").point(lambda v: int(v * alpha / 255))
            canvas.putalpha(a)
        out.append(canvas.crop((0, 0, w, h + 8)))
    return out


def build(name: str, sheet: str, box, target_h: int, count: int, motion: str) -> None:
    im = Image.open(R.REFS / sheet).convert("RGB")
    bg = R.sheet_bg(im)
    # Figures with a lit backdrop need a harder threshold or the glow is
    # captured as body.
    hard = {"ghost": 96}
    mask = R.body_mask(im, box, bg, thresh=hard.get(name, 64))
    crop = R.heal_grid(im, box, bg)
    if name in PURGE:
        mask = purge_hue(mask, crop, PURGE[name])
    from PIL import ImageEnhance
    crop = ImageEnhance.Brightness(crop).enhance(1.16)
    crop = ImageEnhance.Color(crop).enhance(1.22)
    crop = ImageEnhance.Contrast(crop).enhance(1.10)
    fig = R.quantise(crop, mask, 96)
    out = R.reink(fig, mask)

    bb = out.getbbox()
    out = out.crop(bb)
    s = target_h / out.height
    out = out.resize((max(1, int(round(out.width * s))), target_h), Image.LANCZOS)

    frames = frame_variants(out, count, motion)
    if name in EXTRA:
        n_extra, mot = EXTRA[name]
        frames += frame_variants(out, n_extra, mot)
    fw, fh = frames[0].size
    strip = Image.new("RGBA", (fw * len(frames), fh), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        strip.paste(f, (i * fw, 0))
    strip.save(OUT / f"actor_{name}.png")
    print(f"{name}: frame {fw}x{fh} x{len(frames)}  (src {box})")

    prev = Image.new("RGBA", (fw * len(frames), fh), (24, 22, 36, 255))
    prev.alpha_composite(strip)
    prev.save(PREVIEW / f"chk_{name}.png")


def main() -> None:
    for name, (sheet, box, th, count, motion) in ENEMIES.items():
        build(name, sheet, box, th, count, motion)


if __name__ == "__main__":
    main()
