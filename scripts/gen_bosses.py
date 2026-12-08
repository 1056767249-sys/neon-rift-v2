"""Turn the boss sketches into the game's 384x256 sheets, and rewrite the table.

Each sheet holds fourteen poses in one row:

    0-3   idle     the body floats on a four-beat bob, the lens pulses
    4-7   attack   wind-up, discharge, recoil, settle
    8-9   cast     the wind-up tell: a charge ring closing on the body
    10-13 death    the body shears into bands and burns out

The art itself is drawn once at 80x80 by `sketch_bosses.py`; the poses are
cheap transforms of that one drawing (a two-pixel bob, a lunge, a shatter),
which keeps every boss on the same silhouette and the same pixel grid.  At 3x
and then the engine's 0.6 the pixels land on 1.8 screen pixels, the same block
size as the trash robots.

Run:  python scripts/gen_bosses.py
"""

from __future__ import annotations

import importlib.util
import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SPRITES = ROOT / "assets" / "sprites"
PREVIEW = ROOT / ".preview"
SHEET_W, SHEET_H = 384, 256
ART = 80
SCALE = 3
BASELINE = 78          # the art row that lands on the sheet's y=240 floor line
FLOOR_Y = 240
IDLE, ATTACK, CAST, DEATH = 4, 4, 2, 4


def load_sketches():
    spec = importlib.util.spec_from_file_location("sketch_bosses",
                                                  ROOT / "scripts" / "sketch_bosses.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def rgb(hex_colour: str, alpha: int = 255):
    h = hex_colour.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), alpha)


def screen_layer(base: Image.Image, layer: Image.Image) -> Image.Image:
    """Add a light layer over the art without touching where it is dark.

    The layer is weighted by its own alpha first: `ImageChops.screen` reads RGB
    only, so a 30-alpha white rectangle would otherwise screen as solid white
    and blow the whole boss out to a flat silhouette.
    """
    alpha = layer.split()[3]
    weighted = ImageChops.multiply(layer.convert("RGB"), Image.merge("RGB", (alpha, alpha, alpha)))
    out = ImageChops.screen(base.convert("RGB"), weighted).convert("RGBA")
    out.putalpha(ImageChops.lighter(base.split()[3], alpha))
    return out


def shifted(art: Image.Image, dx: int, dy: int) -> Image.Image:
    canvas = Image.new("RGBA", (ART, ART), (0, 0, 0, 0))
    canvas.paste(art, (dx, dy), art)
    return canvas


def draw_fx(d: ImageDraw.ImageDraw, boss, kind: str, t: float) -> None:
    """Per-boss discharge: what leaves the body on the frame it fires."""
    ax, ay = boss.muzzle
    col = boss.accent
    pale = "#FFFFFF"

    if kind == "burst":
        # spokes start outside the lens: a burst centred on a white sclera is
        # invisible, so the ring has to clear the eye and lay over the chassis
        r0 = 8.0 + t * 2.0
        r1 = 13.0 + t * 6.0
        for i in range(8):
            a = i * math.pi / 4.0 + 0.2
            d.line([(ax + math.cos(a) * r0, ay + math.sin(a) * r0),
                    (ax + math.cos(a) * r1, ay + math.sin(a) * r1)],
                   fill=rgb(col, int(215 * t)), width=2)
        d.ellipse([ax - r1, ay - r1, ax + r1, ay + r1],
                  outline=rgb(col, int(150 * t)), width=1)
        d.ellipse([ax - 2, ay - 2, ax + 2, ay + 2], fill=rgb(pale, int(235 * t)))

    elif kind == "slash":
        # a crescent sweeping down from the blade.  The bbox is pushed left of
        # the tip: centred on it, half the arc falls off the canvas.
        d.arc([ax - 40, ay - 16, ax + 4, ay + 46], 130, 300,
              fill=rgb(col, int(230 * t)), width=3)
        d.arc([ax - 40, ay - 16, ax + 4, ay + 46], 145, 285,
              fill=rgb(pale, int(110 * t)), width=1)

    elif kind == "beam":
        # the charge running down the rails: the gun is the mouth.  A white
        # core keeps it legible over the amber line already painted there.
        d.line([(ax, ay), (56, ay - 2)], fill=rgb(col, int(240 * t)), width=5)
        d.line([(ax, ay), (56, ay - 2)], fill=rgb(pale, int(210 * t)), width=2)
        for x in range(6, 54, 8):
            d.line([(x, ay - 4), (x + 3, ay + 2)], fill=rgb(pale, int(180 * t)))
        d.ellipse([ax - 4, ay - 4, ax + 4, ay + 4], fill=rgb(pale, int(240 * t)))

    elif kind == "rain":
        for i in range(7):
            x = 13 + i * 9
            y0 = -8 + (i % 3) * 9
            d.line([(x, y0), (x - 2, y0 + 16)], fill=rgb(col, int(170 * t)))

    elif kind == "swarm":
        for i in range(9):
            a = i * math.pi * 2.0 / 9.0 + 0.4
            r = 5.0 + t * 17.0
            cx, cy = ax + math.cos(a) * r, ay + math.sin(a) * r * 0.8
            d.ellipse([cx - 1, cy - 1, cx + 1, cy + 1], fill=rgb(col, int(235 * t)))


def pose(base: Image.Image, boss, dx: int = 0, dy: int = 0, glow: float = 0.0,
         fx: str | None = None, t: float = 0.0, charge: float = 0.0,
         flash: float = 0.0) -> Image.Image:
    """One frame: the art, moved, plus whatever light it is throwing."""
    body = shifted(base, dx, dy)
    if flash > 0.0:
        # The whole body catches the light of its own shot.  This goes on its
        # own layer *before* the discharge: PIL's ImageDraw replaces pixels
        # rather than blending, so a full-canvas rectangle drawn last would
        # wipe every spark underneath it.
        wash = Image.new("RGBA", (ART, ART), (0, 0, 0, 0))
        wd = ImageDraw.Draw(wash, "RGBA")
        wd.rectangle([0, 0, ART, ART], fill=rgb("#FFFFFF", int(120 * flash)))
        wd.rectangle([0, 0, ART, ART], fill=rgb(boss.accent, int(90 * flash)))
        body = screen_layer(body, wash)
    layer = Image.new("RGBA", (ART, ART), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer, "RGBA")

    if glow > 0.0:
        ax, ay = boss.muzzle
        r = 2.0 + glow * 4.5
        d.ellipse([ax - r, ay - r, ax + r, ay + r], fill=rgb(boss.accent, int(120 * glow)))
    if charge > 0.0:
        # the tell: six sparks orbiting the body plus light gathering under it.
        # Concentric rings were the first idea, but any ring that fits inside
        # an 80px canvas cuts through the body and reads as a reticle.
        for i in range(8):
            a = i * math.pi / 4.0 + charge * 2.4
            r = 26.0 + 10.0 * charge
            sx, sy = 40 + math.cos(a) * r, 38 + math.sin(a) * r * 0.8
            rad = 1 if i % 2 else 2
            d.ellipse([sx - rad, sy - rad, sx + rad, sy + rad],
                      fill=rgb(boss.accent, int(240 * charge)))
    if fx is not None:
        draw_fx(d, boss, fx, t)
    return screen_layer(body, layer)


def shatter(base: Image.Image, boss, t: float) -> Image.Image:
    """Death: seven horizontal bands drift apart, embers rise, the body fades."""
    if t <= 0.0:
        return base
    out = Image.new("RGBA", (ART, ART), (0, 0, 0, 0))
    bands = 7
    for i in range(bands):
        y0 = i * ART // bands
        y1 = (i + 1) * ART // bands
        band = base.crop((0, y0, ART, y1))
        dx = int(round((i - 3) * t * 3.5))
        dy = int(round(((1 if i % 2 else -1) * t * 3.0)))
        out.paste(band, (dx, y0 + dy), band)

    layer = Image.new("RGBA", (ART, ART), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer, "RGBA")
    for i in range(7):
        ex = 12 + i * 9 + (i % 2) * 3
        ey = int(72 - t * (14 + i * 2))
        d.ellipse([ex - 1, ey - 1, ex + 1, ey + 1], fill=rgb(boss.accent, int(200 * t)))
    for i in range(5):
        hx = 20 + i * 10
        hy = 30 + (i % 3) * 12
        d.ellipse([hx - 1, hy - 1, hx + 1, hy + 1], fill=rgb("#FFFFFF" if i % 2 else boss.accent,
                                                            int(150 * t)))
    out = screen_layer(out, layer)
    fade = out.split()[3].point(lambda v: int(v * (1.0 - 0.42 * t)))
    out.putalpha(fade)
    return out


def frames_for(base: Image.Image, boss) -> list[Image.Image]:
    out: list[Image.Image] = []
    # idle: a four-beat bob, lens breathing with it
    for i, dy in enumerate((0, -1, -2, -1)):
        out.append(pose(base, boss, dy=dy, glow=(0.22, 0.42, 0.58, 0.40)[i]))
    # attack: wind-up, discharge, recoil, settle
    for dx, dy, glow, fx_t, flash in ((1, 1, 0.45, 0.0, 0.0), (-2, 0, 1.0, 1.0, 0.26),
                                      (1, 0, 0.70, 0.45, 0.12), (0, 0, 0.35, 0.0, 0.0)):
        out.append(pose(base, boss, dx=dx, dy=dy, glow=glow, flash=flash,
                        fx=boss.fx if fx_t > 0.0 else None, t=fx_t))
    # cast: the telegraph, two beats of the same charge
    for charge, glow in ((0.5, 0.55), (1.0, 1.0)):
        out.append(pose(base, boss, dy=-1, glow=glow, charge=charge))
    # death
    for t in (0.0, 0.35, 0.70, 1.0):
        out.append(shatter(base, boss, t))
    assert len(out) == IDLE + ATTACK + CAST + DEATH
    return out


def to_sheet(frames: list[Image.Image]) -> Image.Image:
    sheet = Image.new("RGBA", (SHEET_W * len(frames), SHEET_H), (0, 0, 0, 0))
    x0 = (SHEET_W - ART * SCALE) // 2
    y0 = FLOOR_Y - BASELINE * SCALE
    for i, fr in enumerate(frames):
        big = fr.resize((ART * SCALE, ART * SCALE), Image.NEAREST)
        sheet.paste(big, (i * SHEET_W + x0, y0), big)
    return sheet


def measure(base: Image.Image) -> tuple[int, int]:
    bb = base.getbbox()
    if bb is None:
        return 0, 0
    return (bb[2] - bb[0]) * SCALE, (bb[3] - bb[1]) * SCALE


RUST = """// Generated by scripts/gen_bosses.py. Do not edit by hand.
// Eight boss sheets share one 384x256 frame with the feet on y=240, so
// the actor draw path sizes and anchors them exactly like the monsters.

use crate::actor_frames::Track;

pub const BOSS_COUNT: usize = {count};

pub struct BossSheet {{
    #[allow(dead_code)]
    pub key: &'static str,
    /// Poses in the sheet; the texture is `frames * frame_w` wide.
    #[allow(dead_code)]
    pub frames: usize,
    pub frame_w: f32,
    pub frame_h: f32,
    pub anchor_y: f32,
    /// Idle body size after slicing, used for the hit box.
    pub body_w: f32,
    pub body_h: f32,
    pub tracks: &'static [Track],
}}

impl BossSheet {{
    pub fn track(&self, name: &str) -> Track {{
        self.tracks
            .iter()
            .copied()
            .find(|t| t.name == name)
            .unwrap_or(self.tracks[0])
    }}
}}
"""

SHEET = """
/// {cn}: {frames} poses, idle body {w}x{h} on the sheet
pub static {name}: BossSheet = BossSheet {{
    key: "{key}",
    frames: {frames},
    frame_w: 384.0,
    frame_h: 256.0,
    anchor_y: 240.0,
    body_w: {w}.0,
    body_h: {h}.0,
    tracks: &[
        Track {{ name: "idle", start: 0, count: {idle}, fps: 6.0 }},
        Track {{ name: "attack", start: {idle}, count: {attack}, fps: 9.0 }},
        Track {{ name: "cast", start: {attack_at}, count: {cast}, fps: 7.0 }},
        Track {{ name: "death", start: {death_at}, count: {death}, fps: 7.0 }},
    ],
}};
"""


def write_table(rows) -> None:
    count = len(rows)
    text = RUST.format(count=count)
    names = []
    for r in rows:
        name = r["key"].upper()
        names.append(name)
        text += SHEET.format(
            cn=r["cn"], name=name, key=r["key"], frames=r["frames"],
            w=r["w"], h=r["h"], idle=IDLE, attack=ATTACK, cast=CAST, death=DEATH,
            attack_at=IDLE, death_at=IDLE + ATTACK + CAST,
        )
    text += "\npub static BOSS_SHEETS: [&BossSheet; BOSS_COUNT] = [\n"
    for name in names:
        text += f"    &{name},\n"
    text += "];\n\npub static BOSS_NOUNS: [&str; BOSS_COUNT] = [\n"
    for r in rows:
        text += f'    "{r["cn"]}",\n'
    text += "];\n"
    (ROOT / "src" / "boss_frames.rs").write_text(text, encoding="utf-8")


def preview(frames_all, rows) -> None:
    cell_w, cell_h = 176, 176
    board = Image.new("RGBA", (cell_w * len(rows), cell_h * 4), (0x10, 0x0E, 0x18, 255))
    for col, (fr_list, row) in enumerate(zip(frames_all, rows)):
        picks = [fr_list[i] for i in (0, 5, 9, 13)]
        for k, fr in enumerate(picks):
            big = fr.resize((cell_w - 8, cell_w - 8), Image.NEAREST)
            board.alpha_composite(big, (col * cell_w + 4, k * cell_h + 4))
    board.resize((board.width * 2, board.height * 2), Image.NEAREST).save(
        PREVIEW / "boss_anim.png")


def main() -> None:
    sketches = load_sketches()
    SPRITES.mkdir(parents=True, exist_ok=True)
    PREVIEW.mkdir(exist_ok=True)
    rows = []
    all_frames = []
    for boss in sketches.BOSSES:
        base = sketches.render(boss.fn)
        fr = frames_for(base, boss)
        w, h = measure(base)
        row = {"key": boss.key, "cn": boss.cn, "frames": len(fr), "w": w, "h": h}
        sheet = to_sheet(fr)
        sheet.save(SPRITES / f"boss_{boss.key}.png")
        rows.append(row)
        all_frames.append(fr)
        print(f"{boss.key:8s} {boss.cn}  {sheet.width}x{sheet.height}  body {w}x{h}")
    write_table(rows)
    preview(all_frames, rows)
    print("wrote src/boss_frames.rs and .preview/boss_anim.png")


if __name__ == "__main__":
    main()
