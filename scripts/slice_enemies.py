"""Slice the six supplied enemy sheets into registered, game-sized frames.

Each sheet is a 640x480 render holding 7-8 poses in two bands (idle row on top,
attack row below).  Bands and cells come from the alpha profile, never from a
fixed grid: EN-001 even carries a 2 px noise sliver between two drones.

Two things make the result usable in-game:

* **Size** - every creature is scaled so its on-screen height matches the
  60%-scaled hero (~105 px inside a 224x128 frame, i.e. ~63 px in game),
  then nudged back up 25% so a wave reads at a glance rather than as confetti.
  Without this a balloon-mouthed orb would be three times the player.
* **Registration** - ground creatures are aligned on their feet, flyers on
  their top edge.  Aligning flyers by the bounding box bottom would make the
  drone hop upward whenever its laser tail grew downward.

Output: assets/sprites/enemy_<name>.png, one horizontal sheet per creature,
8 cells wide, same 224x128 / anchor 120 geometry as the hero sheets.
"""

from __future__ import annotations

import glob
from pathlib import Path

from PIL import Image

SRC_DIR = Path(
    r"C:\Users\Administrator\Doubao\chats\2026-12-07\new-chat"
    r"\霓虹裂隙V2素材集\精灵图\敌人EN"
)
ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"

FRAME_W = 224
FRAME_H = 128
ANCHOR = 120.0
CENTER = 112.0
SLOTS = 8
# Flyers hang this far above the shared floor line, so they read as airborne
# instead of standing on an invisible pedestal.
FLOAT_LIFT = 20.0

# name, file, target pixel height inside the frame, alignment
# +25% over the sizes that matched the hero: the last pass left the swarm
# looking like background clutter at 640x480.
SPECS = [
    ("drone", "EN-001.png", 55, "top"),     # hovering gun platform
    ("cleaner", "EN-002.png", 68, "feet"),   # grey humanoid brawler
    ("orb", "EN-003.png", 60, "feet"),       # big-mouthed sphere
    ("mage", "EN-004.png", 69, "top"),       # floating caster
    ("cloud", "EN-005.png", 58, "top"),      # storm cloud
    ("maw", "EN-006.png", 60, "feet"),       # crawling eye horror
]


def spans(values: list[int], gap: int = 2, floor: int = 8) -> list[tuple[int, int]]:
    out, start, last = [], None, None
    for i, n in enumerate(values):
        if n > floor:
            if start is None:
                start = i
            last = i
        elif start is not None and i - last > gap:
            out.append((start, last))
            start = None
    if start is not None:
        out.append((start, last))
    return out


def bands(alpha: Image.Image) -> list[tuple[int, int]]:
    w, h = alpha.size
    px = alpha.load()
    rows = [sum(1 for x in range(w) if px[x, y] > 8) for y in range(h)]
    return spans(rows, gap=4)


def cells(alpha: Image.Image, y0: int, y1: int) -> list[tuple[int, int]]:
    w, _ = alpha.size
    px = alpha.load()
    cols = [sum(1 for y in range(y0, y1 + 1) if px[x, y] > 8) for x in range(w)]
    return [c for c in spans(cols, gap=4) if c[1] - c[0] >= 24]


def lift_levels(img: Image.Image, gamma: float = 0.80) -> Image.Image:
    """Raise mid-tones so grey/charcoal art survives the dark purple rooms."""
    lut = [min(255, int(round(255.0 * ((i / 255.0) ** gamma)))) for i in range(256)]
    rgb = img.convert("RGB").point(lut * 3)
    out = rgb.convert("RGBA")
    out.putalpha(img.getchannel("A"))
    return out


def normalize(crop: Image.Image, target_h: int) -> Image.Image:
    """Scale to `target_h`, harden the alpha, and lift the shadows."""
    box = crop.getchannel("A").getbbox()
    if box is None:
        return crop
    crop = crop.crop(box)
    w, h = crop.size
    scale = target_h / h
    size = (max(1, round(w * scale)), target_h)
    small = crop.resize(size, Image.LANCZOS)
    alpha = small.getchannel("A").point(lambda a: 255 if a > 110 else 0)
    small.putalpha(alpha)
    return lift_levels(small)


def register(sprite: Image.Image, align: str) -> Image.Image:
    w, h = sprite.size
    out = Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
    dx = int(round(CENTER - w / 2.0))
    if align == "feet":
        dy = int(round(ANCHOR - h))
    else:
        # Flyers hang from a fixed lift above the floor, so a downward effect
        # (laser tail, cloak edge) cannot push the body itself up and down.
        # The lift shrinks for tall creatures so nothing leaves the frame.
        lift = min(FLOAT_LIFT, max(0.0, ANCHOR - h))
        dy = int(round(ANCHOR - lift - h))
    out.alpha_composite(sprite, (dx, dy))
    return out


def load_frames(path: Path, target_h: int, align: str) -> list[Image.Image]:
    img = Image.open(path).convert("RGBA")
    a = img.getchannel("A")
    frames: list[Image.Image] = []
    for y0, y1 in bands(a):
        for x0, x1 in cells(a, y0, y1):
            crop = img.crop((x0, y0, x1 + 1, y1 + 1))
            frames.append(register(normalize(crop, target_h), align))
    return frames


def main() -> None:
    PREVIEW.mkdir(exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    review_rows = []

    for name, filename, target_h, align in SPECS:
        path = SRC_DIR / filename
        if not path.exists():
            raise SystemExit(f"missing {path}")
        frames = load_frames(path, target_h, align)
        print(f"{name:8s} {filename} frames={len(frames)} target_h={target_h}")
        if len(frames) < SLOTS:
            blank = Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
            frames += [blank] * (SLOTS - len(frames))
        frames = frames[:SLOTS]

        sheet = Image.new("RGBA", (FRAME_W * SLOTS, FRAME_H), (0, 0, 0, 0))
        for i, frame in enumerate(frames):
            sheet.alpha_composite(frame, (i * FRAME_W, 0))
        sheet.save(OUT / f"enemy_{name}.png")
        review_rows.append((name, frames))

    # Review board: one row per creature, all eight cells, on a dark floor so
    # registration errors read as jitter.
    canvas = Image.new(
        "RGBA", (FRAME_W * SLOTS, FRAME_H * len(review_rows)), (24, 20, 34, 255)
    )
    for r, (_name, frames) in enumerate(review_rows):
        for i, frame in enumerate(frames):
            canvas.alpha_composite(frame, (i * FRAME_W, r * FRAME_H))
    canvas.save(PREVIEW / "enemies_review.png")
    print("preview", canvas.size)


if __name__ == "__main__":
    main()
