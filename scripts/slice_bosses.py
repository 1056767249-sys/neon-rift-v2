"""Slice the five supplied boss sheets into registered frames plus a Rust table.

The monster pass (`slice_enemies.py`) shrinks art down to swarm size; bosses go
the other way.  Each boss is drawn at roughly twice the hero's height, so the
frames keep their native detail and are only gently resampled to a shared
130 px reference height: five bosses of wildly different source resolution
still read as one power tier.

Rules that keep the result usable in-game:

* **One scale per boss, not per frame.** A death pose is smaller than an idle
  pose in the source art.  Fitting every frame to the same height would make
  the boss grow as it dies, so the idle frame sets the factor and every pose
  of that boss is scaled by it.
* **Feet on the anchor line.** Bosses stand on the same 240 px floor the
  monster and hero frames use, so the shared draw path needs no special case.
* **Tracks by row.** The sheets are ordered idle row, attack row, cast row,
  death row; the detector finds the rows and columns and the per-boss SPECS
  entry only has to say how many poses each row holds.

Output: assets/sprites/boss_<name>.png (one horizontal sheet per boss) and
src/boss_frames.rs (frame geometry, tracks and body size for the hit box).
"""

from __future__ import annotations

from pathlib import Path

from PIL import Image

SRC_DIR = Path(
    r"C:\Users\Administrator\Doubao\chats\2026-12-07\new-chat"
    r"\霓虹裂隙V2素材集\精灵图\BOSS"
)
ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"
RUST = ROOT / "src" / "boss_frames.rs"

FRAME_W = 384
FRAME_H = 256
ANCHOR = 240.0
CENTER = 192.0
# Reference height for a boss body.  The hero is 63 px tall on screen, so this
# puts a boss at just over twice the player without crowding a 640x480 room.
TARGET_H = 130.0

# name, file, ids for every row, in reading order
#   BS-004 has five idle poses and no cast row; BS-002 keeps a wide blade in
#   its attack poses.  Counts come from the alpha profile, not from guesswork.
SPECS = [
    ("bell", "BS-006.png", [("idle", 4), ("attack", 4), ("cast", 2), ("death", 3)]),
    ("monitor", "BS-001.png", [("idle", 4), ("attack", 4), ("cast", 2), ("death", 4)]),
    ("wraith", "BS-002.png", [("idle", 4), ("attack", 4), ("cast", 2), ("death", 4)]),
    ("crown", "BS-004.png", [("idle", 5), ("attack", 4), ("death", 4)]),
    ("veil", "BS-005.png", [("idle", 4), ("attack", 4), ("cast", 2), ("death", 3)]),
]

# Track playback rates.  Idle breathes, attacks snap, a cast telegraphs, and
# the death pose plays once slowly enough to read.
FPS = {"idle": 6.0, "attack": 9.0, "cast": 7.0, "death": 7.0}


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


def register(crop: Image.Image, scale: float) -> Image.Image:
    """Scale, then sit the art's feet on the shared anchor line."""
    box = crop.getchannel("A").getbbox()
    if box is not None:
        crop = crop.crop(box)
    w, h = crop.size
    size = (max(1, round(w * scale)), max(1, round(h * scale)))
    art = crop.resize(size, Image.LANCZOS)
    out = Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
    dx = int(round(CENTER - art.width / 2.0))
    dy = int(round(ANCHOR - art.height))
    out.alpha_composite(art, (max(0, dx), max(0, dy)))
    return out


def load_frames(path: Path) -> tuple[list[Image.Image], tuple[int, int]]:
    img = Image.open(path).convert("RGBA")
    a = img.getchannel("A")
    raw: list[Image.Image] = []
    body = (0, 0)
    for y0, y1 in bands(a):
        for x0, x1 in cells(a, y0, y1):
            raw.append(img.crop((x0, y0, x1 + 1, y1 + 1)))
    if not raw:
        raise SystemExit(f"no frames found in {path}")
    # The first pose is the idle silhouette; it sets both the boss scale and
    # the body box, so the hit box never follows a swung weapon.
    box = raw[0].getchannel("A").getbbox()
    if box is not None:
        body = (box[2] - box[0], box[3] - box[1])
    scale = TARGET_H / max(1, body[1] if body[1] else raw[0].height)
    return [register(crop, scale) for crop in raw], body


def main() -> None:
    PREVIEW.mkdir(exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    rows_rust: list[str] = []
    review_rows = []

    for name, filename, track_spec in SPECS:
        path = SRC_DIR / filename
        if not path.exists():
            raise SystemExit(f"missing {path}")
        frames, body = load_frames(path)
        want = sum(count for _, count in track_spec)
        if len(frames) < want:
            raise SystemExit(f"{filename}: found {len(frames)} poses, need {want}")
        frames = frames[:want]
        print(f"{name:8s} {filename} frames={len(frames)} body={body}")

        sheet = Image.new("RGBA", (FRAME_W * len(frames), FRAME_H), (0, 0, 0, 0))
        for i, frame in enumerate(frames):
            sheet.alpha_composite(frame, (i * FRAME_W, 0))
        sheet.save(OUT / f"boss_{name}.png")
        review_rows.append((name, frames))

        tracks, start = [], 0
        for track, count in track_spec:
            tracks.append(
                f'        Track {{ name: "{track}", start: {start}, count: {count}, '
                f"fps: {FPS[track]:.1f} }},"
            )
            start += count
        const = name.upper()
        scale_w = body[0] * TARGET_H / max(1, body[1])
        rows_rust.append(
            f"/// {filename}: {len(frames)} poses, idle body {body[0]}x{body[1]} "
            f"(~{round(scale_w)}x{round(TARGET_H)} on the sheet)\n"
            f"pub static {const}: BossSheet = BossSheet {{\n"
            f"    key: \"{name}\",\n"
            f"    frames: {len(frames)},\n"
            f"    frame_w: {FRAME_W}.0,\n"
            f"    frame_h: {FRAME_H}.0,\n"
            f"    anchor_y: {ANCHOR:.1f},\n"
            f"    body_w: {round(body[0] * TARGET_H / max(1, body[1]))}.0,\n"
            f"    body_h: {TARGET_H:.0f}.0,\n"
            f"    tracks: &[\n" + "\n".join(tracks) + "\n    ],\n};\n"
        )

    # Review board: one row per boss, every pose, on the room floor colour so a
    # registration slip reads as vertical jitter.
    canvas = Image.new(
        "RGBA", (FRAME_W * 8, FRAME_H * len(review_rows)), (24, 20, 34, 255)
    )
    for r, (_name, frames) in enumerate(review_rows):
        for i, frame in enumerate(frames[:8]):
            canvas.alpha_composite(frame, (i * FRAME_W, r * FRAME_H))
    canvas.save(PREVIEW / "bosses_review.png")

    names = [name for name, _, _ in SPECS]
    consts = ", ".join(f"&{name.upper()}" for name in names)
    header = (
        "// Generated by scripts/slice_bosses.py. Do not edit by hand.\n"
        "// Five boss sheets share one 384x256 frame with the feet on y=240, so\n"
        "// the actor draw path sizes and anchors them exactly like the monsters.\n\n"
        "use crate::actor_frames::Track;\n\n"
        f"pub const BOSS_COUNT: usize = {len(names)};\n\n"
        "pub struct BossSheet {\n"
        "    #[allow(dead_code)]\n"
        "    pub key: &'static str,\n"
        "    /// Poses in the sheet; the texture is `frames * frame_w` wide.\n"
        "    pub frames: usize,\n"
        "    pub frame_w: f32,\n"
        "    pub frame_h: f32,\n"
        "    pub anchor_y: f32,\n"
        "    /// Idle body size after slicing, used for the hit box.\n"
        "    pub body_w: f32,\n"
        "    pub body_h: f32,\n"
        "    pub tracks: &'static [Track],\n"
        "}\n\n"
        "impl BossSheet {\n"
        "    pub fn track(&self, name: &str) -> Track {\n"
        "        self.tracks\n"
        "            .iter()\n"
        "            .copied()\n"
        "            .find(|t| t.name == name)\n"
        "            .unwrap_or(self.tracks[0])\n"
        "    }\n"
        "}\n\n"
        + "\n".join(rows_rust)
        + f"\npub static BOSS_SHEETS: [&BossSheet; BOSS_COUNT] = [{consts}];\n\n"
        + 'pub static BOSS_NOUNS: [&str; BOSS_COUNT] = ["钟渊", "阴极", "霜刃", "骸冠", "雨幕"];\n'
    )
    RUST.write_text(header, encoding="utf-8")
    print("wrote", RUST, "preview", canvas.size)


if __name__ == "__main__":
    main()
