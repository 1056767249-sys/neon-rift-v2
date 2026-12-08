"""Robot monster sheets, one per (body, theme) pair.

Six bodies cover the six `EnemyKind` behaviour slots, and eight paints give each
painted theme its own production line.  The sheet format is fixed by the game:
224x128 per frame, feet on y=120, idle in frames 0-3 and attack in 4-6.

The art is still hand-pixeled on a 32x32 grid - nothing here is scaled down from
a reference.  It is then blown up 2x with NEAREST, which is exactly the pixel
size the rest of the cast uses at ACTOR_SCALE 0.6.

Recipe for "mean but cute", kept identical across all six:
  * big head / short stubby limbs      -> cute
  * eye takes a third of the face      -> cute
  * brows cut into the top of the eye  -> mean
  * triangular steel teeth             -> mean
  * rounded corners, rivets, antenna   -> unmistakably a machine
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "sprites"

G = 32  # authoring grid
FRAME_W, FRAME_H = 224, 128
ANCHOR_Y = 120
UPSCALE = 3
IDLE, ATTACK = 4, 3
FRAMES = IDLE + ATTACK


def c(h: str, a: int = 255):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def lift(col, delta):
    r, g, b, a = col
    return (min(255, r + delta), min(255, g + delta), min(255, b + delta), a)


class Paint:
    """One factory's paint job: five steel steps plus a single neon accent.

    Mid and light are lifted a little on the way in: the game's backdrops run
    from #12101C to about #241A34, and an unlifted mid step sinks into them.
    """

    def __init__(self, key, name, out, dark, mid, lite, high, acc):
        self.key = key
        self.name = name
        self.out = c(out)
        self.dark = c(dark)
        self.mid = lift(c(mid), 16)
        self.lite = lift(c(lite), 10)
        self.high = c(high)
        self.acc = c(acc)
        self.white = c("#EDF3FF")


PAINTS = [
    # 0 雨街 - wet galvanised steel, teal signage
    Paint(0, "雨街", "#06070D", "#1B2131", "#3F4B69", "#7788B4", "#C2CEEC", "#28e0d0"),
    # 1 塌楼 - warm concrete dust, hazard orange
    Paint(1, "塌楼", "#0D0A07", "#2B241C", "#5C5040", "#8E8271", "#D6CBBA", "#ff9a3c"),
    # 2 灰烬 - scorched casing, embers still hot
    Paint(2, "灰烬", "#100607", "#2A1216", "#5A2A2E", "#96504C", "#E6A08E", "#ff3b5c"),
    # 3 冷雾 - frozen enamel, pale cyan vapour
    Paint(3, "冷雾", "#060A0E", "#1B2733", "#3E5568", "#7E9AAF", "#D2E6F0", "#8ef0ff"),
    # 4 雷暴 - storm casing, violet arcing
    Paint(4, "雷暴", "#08060F", "#1D1533", "#3E2E6E", "#7A66B8", "#C8B8F0", "#d93bff"),
    # 5 数据区 - black server green
    Paint(5, "数据区", "#040A06", "#10261A", "#23523A", "#4E8C63", "#AEE6BC", "#a8ff3e"),
    # 6 尘室 - dust-caked ochre
    Paint(6, "尘室", "#0B0904", "#2A2416", "#5A5030", "#918360", "#DFD2A8", "#ffe666"),
    # 7 裂隙 - rift-lit violet
    Paint(7, "裂隙", "#0A0410", "#241232", "#4C2A66", "#8A5FA8", "#DDB6F0", "#ff6ac8"),
]


# --------------------------------------------------------------------------
# drawing primitives
# --------------------------------------------------------------------------
def ell(d, cx, cy, rx, ry, col):
    d.ellipse([cx - rx, cy - ry, cx + rx - 1, cy + ry - 1], fill=col)


def box(d, x0, y0, x1, y1, col):
    d.rectangle([x0, y0, x1 - 1, y1 - 1], fill=col)


def rrect(d, x0, y0, x1, y1, r, col):
    d.rounded_rectangle([x0, y0, x1 - 1, y1 - 1], radius=r, fill=col)


def poly(d, pts, col):
    d.polygon(pts, fill=col)


def line(d, pts, col, w=1):
    d.line(pts, fill=col, width=w)


def px(d, x, y, col):
    d.point([x, y], fill=col)


def outline(img, col):
    alpha = img.split()[3].point(lambda v: 255 if v else 0)
    ring = ImageChops.subtract(alpha.filter(ImageFilter.MaxFilter(3)), alpha)
    layer = Image.new("RGBA", img.size, col)
    return Image.composite(layer, img, ring)


def glow_eye(d, p, cx, cy, r, iris=None, hot=False):
    """Big round eye: dark socket, pale sclera, hot iris, one catchlight."""
    iris = p.acc if iris is None else iris
    ell(d, cx, cy, r + 1.2, r + 1.2, p.out)
    ell(d, cx, cy, r, r, p.high if not hot else p.white)
    ell(d, cx, cy, r * 0.64, r * 0.64, iris)
    ell(d, cx, cy, r * 0.3, r * 0.3, p.dark)
    px(d, cx - r * 0.4, cy - r * 0.45, p.white)


def teeth(d, p, xs, y_top, h, up=True):
    for x in xs:
        if up:
            poly(d, [(x, y_top + h), (x + 2, y_top + h), (x + 1, y_top)], p.white)
        else:
            poly(d, [(x, y_top), (x + 2, y_top), (x + 1, y_top + h)], p.white)


def rivets(d, p, pts):
    for x, y in pts:
        px(d, x, y, p.high)


def spark(d, p, x, y, big):
    """Muzzle flash for the attack frames."""
    if big:
        poly(d, [(x, y - 3), (x + 4, y), (x, y + 3)], p.acc)
        poly(d, [(x + 1, y - 1), (x + 5, y), (x + 1, y + 1)], p.white)
    else:
        poly(d, [(x, y - 1), (x + 3, y), (x, y + 1)], p.acc)


# --------------------------------------------------------------------------
# body 1: DRONE - a flying hammer bar with two slit eyes (slot: flying raider)
# --------------------------------------------------------------------------
def drone(p, phase):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    atk = phase >= IDLE

    # rotors: two blurred discs on short masts
    for cx in (9, 23):
        line(d, [(cx, 4), (cx, 8)], p.dark)
        box(d, cx - 3, 3, cx + 3, 5, p.dark)
        line(d, [(cx - 4, 4), (cx + 4, 4)], p.mid)
    if atk:
        for cx in (9, 23):
            px(d, cx - 5, 3, p.acc)
            px(d, cx + 5, 3, p.acc)

    # landing gear, tucked
    for x in (11, 21):
        line(d, [(x, 16), (x, 21)], p.dark)
        box(d, x - 2, 20, x + 2, 22, p.mid)

    # the bar
    rrect(d, 2, 8, 30, 17, 4, p.dark)
    rrect(d, 3, 9, 29, 16, 3, p.mid)
    rrect(d, 4, 9, 22, 12, 2, p.lite)
    box(d, 4, 9, 9, 10, p.high)
    # end caps
    rrect(d, 2, 7, 8, 18, 3, p.lite)
    rrect(d, 24, 7, 31, 18, 3, p.dark)
    rrect(d, 25, 8, 30, 17, 2, p.mid)

    # eyes at both ends
    for x0 in (3, 25):
        box(d, x0, 10, x0 + 4, 15, p.out)
        box(d, x0 + 1, 11, x0 + 3, 14, p.acc if not atk else p.white)
        px(d, x0 + 1, 11, p.white)

    # centre mouth
    rrect(d, 13, 10, 20, 15, 2, p.out)
    teeth(d, p, (13, 16), 10, 3, up=False)
    if atk:
        spark(d, p, 30, 12, True)
        spark(d, p, 1, 12, False)

    rivets(d, p, [(10, 15), (22, 15), (16, 15)])
    return im


# --------------------------------------------------------------------------
# body 2: CLEANER - a tall scrubber on a brush skirt (slot: ground charger)
# --------------------------------------------------------------------------
def cleaner(p, phase):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    atk = phase >= IDLE

    # brush skirt
    for x in range(9, 24, 3):
        line(d, [(x, 27), (x - 1, 31)], p.dark)
    box(d, 8, 30, 24, 31, p.dark)
    box(d, 10, 26, 22, 28, p.mid)

    # column body
    rrect(d, 9, 6, 23, 28, 5, p.dark)
    rrect(d, 10, 7, 22, 27, 4, p.mid)
    rrect(d, 11, 8, 17, 20, 3, p.lite)
    box(d, 11, 8, 14, 11, p.high)

    # dome cap + antenna
    rrect(d, 10, 3, 22, 12, 5, p.dark)
    rrect(d, 11, 4, 21, 10, 4, p.mid)
    rrect(d, 12, 4, 17, 7, 2, p.lite)
    line(d, [(16, 3), (16, 0)], p.dark)
    ell(d, 16, 0.5, 1.4, 1.4, p.acc)

    # a round eye, big enough to be the face but not the whole chassis
    ell(d, 16, 17, 5.2, 4.6, p.out)
    ell(d, 16, 17, 4.2, 3.6, p.high if atk else p.white)
    ell(d, 16, 17, 2.2, 2.2, p.acc)
    ell(d, 16, 17, 0.9, 0.9, p.dark)
    px(d, 13, 15, p.white)
    # brow ridge above the eye
    box(d, 11, 11, 21, 12, p.dark)

    # grille mouth with three teeth
    rrect(d, 11, 21, 21, 26, 2, p.out)
    for x in (11, 14, 17):
        poly(d, [(x, 21), (x + 2, 21), (x + 1, 24.4)], p.white)

    # side scoop arm
    poly(d, [(22, 14), (27, 17), (26, 20), (22, 19)], p.dark)
    poly(d, [(23, 15), (26, 17), (25, 19), (23, 18)], p.lite)
    if atk:
        spark(d, p, 26, 13, False)

    rivets(d, p, [(10, 9), (21, 9), (10, 24), (21, 24)])
    return im


# --------------------------------------------------------------------------
# body 3: ORB - a rolling ball with one huge browbeaten eye (slot: roller)
# --------------------------------------------------------------------------
def orb(p, phase):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    atk = phase >= IDLE

    box(d, 9, 26, 13, 31, p.dark)
    box(d, 19, 26, 23, 31, p.dark)
    box(d, 8, 30, 14, 31, p.mid)
    box(d, 18, 30, 24, 31, p.mid)

    ell(d, 16, 17, 12, 11.5, p.dark)
    ell(d, 16, 17, 10.5, 10, p.mid)
    ell(d, 13, 13, 7, 6, p.lite)
    ell(d, 10, 9, 2.6, 2, p.high)

    glow_eye(d, p, 16, 15, 4.5, hot=atk)

    # brows bolted over the eye
    poly(d, [(9, 8), (15, 10), (15, 13), (9, 11)], p.out)
    poly(d, [(23, 8), (17, 10), (17, 13), (23, 11)], p.out)
    px(d, 10, 8, p.high)
    px(d, 22, 8, p.high)

    rrect(d, 11, 21, 21, 26, 2, p.out)
    for x in (12, 15, 18):
        poly(d, [(x, 22), (x + 2, 22), (x + 1, 25.2)], p.white)
    px(d, 12, 25, p.acc)
    px(d, 20, 25, p.acc)

    line(d, [(21, 6), (24, 2)], p.dark)
    ell(d, 24, 1.5, 1.5, 1.5, p.acc)
    rivets(d, p, [(6, 22), (26, 22), (8, 26), (24, 26)])
    return im


# --------------------------------------------------------------------------
# body 4: MAGE - a CRT head on a thin frame, staff in hand (slot: caster)
# --------------------------------------------------------------------------
def mage(p, phase):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    atk = phase >= IDLE

    # legs
    line(d, [(13, 26), (12, 31)], p.dark, 2)
    line(d, [(19, 26), (20, 31)], p.dark, 2)
    box(d, 10, 30, 14, 31, p.mid)
    box(d, 18, 30, 22, 31, p.mid)

    # torso
    poly(d, [(11, 20), (21, 20), (22, 27), (10, 27)], p.mid)
    poly(d, [(11, 20), (16, 20), (16, 27), (10, 27)], p.lite)
    box(d, 14, 18, 18, 21, p.dark)
    line(d, [(13, 23), (19, 23)], p.dark)

    # staff arm
    line(d, [(9, 21), (6, 26)], p.dark, 2)
    line(d, [(6, 6), (6, 26)], p.dark)
    ell(d, 6, 5, 2.4, 2.4, p.acc if atk else p.dark)
    if atk:
        ell(d, 6, 5, 1.2, 1.2, p.white)

    # CRT head
    box(d, 6, 3, 26, 18, p.dark)
    box(d, 7, 3, 25, 5, p.lite)
    box(d, 6, 3, 8, 18, p.lite)
    box(d, 25, 4, 26, 18, p.out)
    box(d, 8, 15, 25, 18, p.dark)
    box(d, 7, 4, 25, 15, p.mid)
    box(d, 8, 5, 24, 15, p.out)

    # screen face: a lit tube, not a black hole.  The tube sits a step above
    # the bezel so the face survives the darkest paints (灰烬 runs near-black).
    box(d, 8, 5, 24, 15, p.mid)
    box(d, 9, 6, 23, 14, p.mid)
    box(d, 9, 6, 23, 7, p.lite)
    line(d, [(11, 10), (16, 10)], p.acc if not atk else p.white, 3)
    line(d, [(18, 10), (22, 10)], p.acc if not atk else p.white, 3)
    px(d, 11, 10, p.white)
    px(d, 22, 10, p.white)
    line(d, [(14, 13), (18, 13)], p.lite)
    line(d, [(9, 12), (23, 12)], p.out)
    line(d, [(25, 6), (25, 16)], p.acc)

    if atk:
        spark(d, p, 25, 9, False)
    return im


# --------------------------------------------------------------------------
# body 5: CLOUD - a floating speaker cabinet (slot: wide flyer)
# --------------------------------------------------------------------------
def cloud(p, phase):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    atk = phase >= IDLE

    # hover skirt
    for x in (8, 12, 16, 20, 24):
        line(d, [(x, 26), (x, 29)], p.dark)
    if atk:
        for x in (9, 13, 17, 21):
            px(d, x, 30, p.acc)

    rrect(d, 4, 6, 28, 27, 3, p.dark)
    rrect(d, 5, 7, 27, 26, 3, p.mid)
    rrect(d, 6, 8, 16, 17, 2, p.lite)
    box(d, 6, 8, 10, 11, p.high)

    # handle
    d.arc([10, 1, 22, 11], 180, 360, fill=p.dark, width=2)
    d.arc([10, 1, 22, 11], 180, 360, fill=p.lite, width=1)

    # eyes in the top corners
    for cx in (8, 24):
        box(d, cx - 2, 10, cx + 2, 14, p.out)
        box(d, cx - 1, 11, cx + 1, 13, p.acc if not atk else p.white)
        px(d, cx - 1, 11, p.white)

    # cone mouth
    for r, col in ((8, p.out), (7, p.dark), (5.5, p.mid), (4.2, p.out)):
        ell(d, 16, 20, r, r, col)
    for i in range(6):
        a = math.radians(i * 60 + 30)
        tx = 16 + math.cos(a) * 7
        ty = 20 + math.sin(a) * 7
        poly(d, [(tx - 1.6, ty - 1.6), (tx + 1.6, ty - 1.6), (tx, ty + 2.2)], p.white)
    ell(d, 16, 20, 3.2, 3.2, p.dark)
    ell(d, 16, 20, 2.2, 2.2, p.acc if not atk else p.white)
    ell(d, 15, 19, 0.9, 0.9, p.white)

    rivets(d, p, [(6, 23), (26, 23), (6, 25), (26, 25), (16, 7)])
    if atk:
        spark(d, p, 28, 20, True)
    return im


# --------------------------------------------------------------------------
# body 6: MAW - a wide chassis with an interlocking steel maw (slot: brawler)
# --------------------------------------------------------------------------
def maw(p, phase):
    im = Image.new("RGBA", (G, G), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    atk = phase >= IDLE

    ell(d, 9, 28, 3.5, 3.5, p.dark)
    ell(d, 9, 28, 1.4, 1.4, p.high)
    ell(d, 23, 28, 3.5, 3.5, p.dark)
    ell(d, 23, 28, 1.4, 1.4, p.high)

    rrect(d, 4, 7, 28, 27, 7, p.dark)
    rrect(d, 5, 8, 27, 26, 6, p.mid)
    rrect(d, 6, 9, 19, 18, 4, p.lite)
    box(d, 6, 9, 13, 12, p.high)

    for cx in (11, 19):
        box(d, cx - 2, 10, cx + 2, 14, p.out)
        box(d, cx - 1, 11, cx + 1, 13, p.acc if not atk else p.white)
        px(d, cx - 1, 11, p.white)

    line(d, [(26, 14), (29, 11), (27, 6), (22, 5)], p.dark, 2)
    line(d, [(26, 14), (29, 11), (27, 6), (22, 5)], p.mid, 1)
    ell(d, 22, 5, 1.6, 1.6, p.dark)
    px(d, 21, 4, p.acc)

    # the maw: gapes wider on the attack frames
    open_extra = 1 if atk else 0
    rrect(d, 7, 16, 25, 25 + open_extra, 3, p.out)
    rrect(d, 8, 17, 24, 24 + open_extra, 3, c("#2A0E18"))
    for x in (9, 13, 17, 21):
        poly(d, [(x, 17), (x + 2, 17), (x + 1, 21)], p.white)
    for x in (11, 15, 19):
        poly(d, [(x, 24 + open_extra), (x + 2, 24 + open_extra), (x + 1, 21)], p.lite)
    px(d, 10, 22, p.acc)
    px(d, 22, 22, p.acc)

    rivets(d, p, [(6, 12), (26, 12)])
    return im


BODIES = {
    # EnemyKind order in the game: drone, cleaner, orb, mage, cloud, maw
    "drone": drone,
    "cleaner": cleaner,
    "orb": orb,
    "mage": mage,
    "cloud": cloud,
    "maw": maw,
}

KING = ["drone", "cleaner", "orb", "mage", "cloud", "mage"]


def render(body, paint, phase):
    """One 224x128 frame: the 32px figure blown up 2x with its feet on y=120."""
    im = body(paint, phase)
    im = outline(im, paint.out)
    big = im.resize((im.width * UPSCALE, im.height * UPSCALE), Image.NEAREST)
    frame = Image.new("RGBA", (FRAME_W, FRAME_H), (0, 0, 0, 0))
    x = (FRAME_W - big.width) // 2
    y = ANCHOR_Y - big.height
    frame.alpha_composite(big, (x, y))
    return frame


def sheet(body, paint):
    strip = Image.new("RGBA", (FRAME_W * FRAMES, FRAME_H), (0, 0, 0, 0))
    bobs = (0, -1, 0, 1, 0, -1, 0)
    for phase in range(FRAMES):
        fr = render(body, paint, phase)
        # bob the whole frame, not the art: the feet line stays on the floor
        strip.alpha_composite(fr, (phase * FRAME_W, bobs[phase] * UPSCALE))
    return strip


def main() -> int:
    OUT.mkdir(exist_ok=True)
    total = 0
    for paint in PAINTS:
        for key, body in BODIES.items():
            s = sheet(body, paint)
            path = OUT / f"enemy_{key}_t{paint.key}.png"
            s.save(path, optimize=True)
            total += path.stat().st_size
        print(f"theme {paint.key} {paint.name} done")
    print(f"{len(PAINTS) * len(BODIES)} sheets, {total / 1024:.0f} KiB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
