#!/usr/bin/env python3
"""Draw the eight room backdrops as real pixel art.

The old sheets were AI paintings pushed through a 3x box filter, which is why
they read as photographs behind a pixel grid: thousands of smooth gradients,
no two pixels sharing a value, and a silhouette that smears at 640x480.

These are drawn the other way round.  Every backdrop is composed on a 320x240
canvas with a handful of colours per theme, then scaled 2x with nearest
neighbour.  Sky bands use a 4x4 Bayer dither so the gradient steps read as
texture instead of banding, the buildings are flat silhouettes with lit window
cells, and the neon is a hard-edged rectangle with one dim halo ring behind it
- the same grammar the character sprites already use.

Usage:
    python scripts/draw_backgrounds.py [out_dir]
"""

from __future__ import annotations

import math
import pathlib
import random
import sys

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "assets/backgrounds"

# 320x240 design grid, upscaled 2x.  Two pixels per art pixel keeps the
# backdrop finer than the 3 px actors without breaking the grid.
SCALE = 2
CW, CH = 320, 240
HORIZON = 198

BAYER = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
]


def rgb(value: str) -> tuple[int, int, int]:
    value = value.lstrip("#")
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t: float):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def shade(c, amount: float):
    """amount < 0 darkens, > 0 lightens."""
    if amount < 0:
        return mix(c, (0, 0, 0), -amount)
    return mix(c, (255, 255, 255), amount)


class Canvas:
    def __init__(self, width: int = CW, height: int = CH):
        self.w = width
        self.h = height
        self.pixels = [[(0, 0, 0)] * width for _ in range(height)]

    def put(self, x: int, y: int, c) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.pixels[y][x] = c

    def rect(self, x: int, y: int, w: int, h: int, c) -> None:
        for yy in range(y, y + h):
            if 0 <= yy < self.h:
                row = self.pixels[yy]
                for xx in range(x, x + w):
                    if 0 <= xx < self.w:
                        row[xx] = c

    def blend(self, x: int, y: int, c, alpha: float) -> None:
        if 0 <= x < self.w and 0 <= y < self.h:
            self.pixels[y][x] = mix(self.pixels[y][x], c, alpha)

    def vline(self, x: int, y: int, h: int, c) -> None:
        self.rect(x, y, 1, h, c)

    def hline(self, x: int, y: int, w: int, c) -> None:
        self.rect(x, y, w, 1, c)

    def band(self, top_color, bottom_color, y0: int = 0, y1: int = HORIZON, steps: int = 7) -> None:
        """Vertical gradient in flat steps.

        Pixel art gradients are bands, not noise: six or seven flat steps with
        a single mixed row between them read as a sky.  A Bayer dither over the
        whole span reads as dirt, which is what the first pass looked like.
        """
        span = max(1, y1 - y0)
        for step in range(steps):
            t = step / (steps - 1)
            color = mix(top_color, bottom_color, t)
            ya = y0 + round(span * step / steps)
            yb = y0 + round(span * (step + 1) / steps)
            self.rect(0, ya, self.w, yb - ya, color)
            # 段间一行混色，去掉硬接缝
            if step < steps - 1:
                edge = mix(color, mix(top_color, bottom_color, (step + 1) / (steps - 1)), 0.5)
                self.hline(0, yb, self.w, edge)

    def save(self, path: pathlib.Path) -> None:
        img = Image.new("RGB", (self.w, self.h))
        img.putdata([c for row in self.pixels for c in row])
        img = img.resize((self.w * SCALE, self.h * SCALE), Image.NEAREST)
        img.save(path)


# ---------------------------------------------------------------- components


def far_skyline(c: Canvas, rng, base, color, lo=52, hi=132, wmin=14, wmax=40):
    """A row of flat towers: edge light on top, window cells in the body."""
    rim = shade(color, 0.30)
    window = shade(color, 0.52)
    x = -6
    while x < CW + 6:
        w = rng.randint(wmin, wmax)
        h = rng.randint(lo, hi)
        top = base - h
        c.rect(x, top, w, h, color)
        # 顶部亮边：楼与夜空的分界靠这一行亮线撑住
        c.hline(x, top, w, rim)
        c.vline(x, top, h, shade(color, 0.12))
        c.vline(x + w - 1, top, h, shade(color, 0.05))
        # 天线
        if rng.random() < 0.4:
            ax = x + w // 2
            ah = rng.randint(5, 14)
            c.vline(ax, top - ah, ah, shade(color, -0.25))
            c.put(ax, top - ah - 1, rim)
        # 楼顶退台：不是每栋都是平顶方块
        if rng.random() < 0.4 and w > 22:
            inset = rng.randint(3, 6)
            c.rect(x + inset, top - 7, w - inset * 2, 7, color)
            c.hline(x + inset, top - 7, w - inset * 2, rim)
            top -= 7
        # 窗：一盏窗一格，竖着两像素。密度低才像远处的楼，密了就成点阵墙。
        cols = max(1, (w - 4) // 6)
        rows = max(1, (base - top - 6) // 6)
        for r in range(rows):
            layer_on = rng.random() < 0.16
            for cidx in range(cols):
                if layer_on or rng.random() < 0.20:
                    wx = x + 2 + cidx * 6
                    wy = top + 4 + r * 6
                    if wy + 2 < base - 2:
                        c.put(wx, wy, window)
                        c.put(wx, wy + 1, window)
        x += w + rng.randint(1, 3)


def near_skyline(c: Canvas, rng, base, color, lo=20, hi=90, wmin=18, wmax=54):
    """A closer, darker row that overlaps the far one."""
    x = -10
    while x < CW + 10:
        w = rng.randint(wmin, wmax)
        h = rng.randint(lo, hi)
        top = base - h
        c.rect(x, top, w, h, color)
        # 女儿墙 + 顶部一条极暗的边，把近景从远景里撕开
        c.rect(x, top, w, 2, shade(color, 0.14))
        c.hline(x, top, w, shade(color, -0.35))
        # 屋顶设备
        if rng.random() < 0.5:
            bx = x + rng.randint(2, max(3, w - 10))
            bw = rng.randint(4, 8)
            c.rect(bx, top - 4, bw, 4, shade(color, 0.04))
            c.hline(bx, top - 4, bw, shade(color, 0.16))
        # 竖向排水管
        if rng.random() < 0.6:
            c.vline(x + rng.randint(1, w - 2), top + 2, h - 2, shade(color, -0.3))
        x += w + rng.randint(0, 3)


def neon_sign(c: Canvas, x: int, y: int, w: int, h: int, color, upright=False) -> None:
    """Hard rectangle plus one halo ring - the same trick the sprites use."""
    halo = shade(color, -0.55)
    c.rect(x - 2, y - 2, w + 4, h + 4, mix(c.pixels[min(y, CH - 1)][min(x, CW - 1)], halo, 0.35))
    c.rect(x, y, w, h, shade(color, -0.35))
    c.rect(x + 1, y + 1, w - 2, h - 2, color)
    # 里面的灯管
    inner = shade(color, 0.45)
    if upright:
        for yy in range(y + 2, y + h - 2, 3):
            c.hline(x + 2, yy, max(1, w - 4), inner)
    else:
        for xx in range(x + 2, x + w - 2, 3):
            c.vline(xx, y + 2, max(1, h - 4), inner)


def cables(c: Canvas, rng, color, count=6) -> None:
    """Sagging cables across the top half, two pixels thick."""
    for _ in range(count):
        x0 = rng.randint(-10, CW - 20)
        y0 = rng.randint(4, 60)
        span = rng.randint(30, 90)
        sag = rng.randint(6, 22)
        for i in range(span):
            t = i / span
            y = int(y0 + math.sin(t * math.pi) * sag)
            c.put(x0 + i, y, color)


def puddle_glow(c: Canvas, rng, color, base=HORIZON, count=26) -> None:
    """Vertical smears of light on the wet ground."""
    for _ in range(count):
        x = rng.randint(0, CW - 1)
        h = rng.randint(6, 26)
        a = rng.random() * 0.35 + 0.08
        for y in range(base, min(CH, base + h)):
            c.blend(x, y, color, a * (1.0 - (y - base) / max(1, h)))
            if rng.random() < 0.5:
                c.blend(x + 1, y, color, a * 0.6)


def fog_band(c: Canvas, rng, color, y0, y1, alpha=0.18) -> None:
    for y in range(y0, y1):
        a = alpha * (1.0 - abs((y - (y0 + y1) / 2) / max(1, (y1 - y0) / 2)))
        for x in range(CW):
            if (x + y) % 3 == 0 or rng.random() < 0.3:
                c.blend(x, y, color, max(0.0, a))


def floor_slab(c: Canvas, color, top=HORIZON) -> None:
    c.rect(0, top, CW, CH - top, color)
    c.hline(0, top, CW, shade(color, 0.18))
    c.hline(0, top + 1, CW, shade(color, 0.08))


# ------------------------------------------------------------------- themes


def theme_street(c: Canvas, rng) -> None:
    sky_top, sky_low = rgb("#0b1026"), rgb("#221a44")
    c.band(sky_top, sky_low)
    # 月亮：一个硬边圆盘
    mx, my = 246, 44
    for dy in range(-9, 10):
        for dx in range(-9, 10):
            if dx * dx + dy * dy <= 81:
                c.put(mx + dx, my + dy, rgb("#e8e0ff"))
    far_skyline(c, rng, HORIZON - 10, rgb("#1b2148"), lo=60, hi=150)
    near_skyline(c, rng, HORIZON, rgb("#080a18"), lo=30, hi=96)
    cables(c, rng, rgb("#070a16"), 7)
    cyan, magenta, amber = rgb("#2ff3ff"), rgb("#ff3fb4"), rgb("#ffd34d")
    neon_sign(c, 18, 84, 34, 12, magenta)
    neon_sign(c, 66, 118, 8, 34, cyan, upright=True)
    neon_sign(c, 196, 72, 44, 10, amber)
    neon_sign(c, 268, 132, 26, 8, cyan)
    neon_sign(c, 120, 152, 20, 6, magenta)
    # 街面：一条干净的路面，加两条路牙
    floor_slab(c, rgb("#0a0e1c"))
    c.rect(0, HORIZON + 4, CW, 2, rgb("#141b30"))
    c.hline(0, HORIZON + 4, CW, rgb("#2a3a5c"))
    # 湿沥青：横向的反光短线，比竖条像水。
    for _ in range(46):
        x = rng.randint(0, CW - 10)
        y = rng.randint(HORIZON + 8, CH - 2)
        sc = rng.choice((magenta, cyan, amber, rgb("#39d8ff")))
        c.hline(x, y, rng.randint(2, 7), mix(rgb("#0a0e1c"), sc, 0.16))
    puddle_glow(c, rng, rgb("#39d8ff"), HORIZON + 8, 10)
    fog_band(c, rng, rgb("#3a2a6a"), HORIZON - 26, HORIZON, 0.14)


def theme_crystal(c: Canvas, rng) -> None:
    sky_top, sky_low = rgb("#07120f"), rgb("#0f2b24")
    c.band(sky_top, sky_low)
    far_skyline(c, rng, HORIZON - 10, rgb("#0f2a22"), lo=40, hi=120, wmin=10, wmax=28)
    # 倒着长的楼群：从上方垂下来的晶体块
    for _ in range(22):
        x = rng.randint(0, CW - 6)
        w = rng.randint(3, 10)
        h = rng.randint(24, 110)
        c.rect(x, 0, w, h, rgb("#123a2e"))
        c.vline(x, 0, h, rgb("#1d5c46"))
    near_skyline(c, rng, HORIZON, rgb("#08150f"), lo=20, hi=60)
    # 晶簇：三角堆
    green, mint = rgb("#5cff9c"), rgb("#c8ffe0")
    for _ in range(14):
        x = rng.randint(6, CW - 12)
        y = rng.randint(HORIZON - 70, HORIZON - 6)
        size = rng.randint(4, 11)
        for row in range(size):
            span = row + 1
            c.hline(x - span // 2, y - row, span, green if row % 3 else mint)
    neon_sign(c, 40, 96, 10, 26, green, upright=True)
    neon_sign(c, 250, 118, 8, 20, mint, upright=True)
    floor_slab(c, rgb("#08160f"))
    puddle_glow(c, rng, rgb("#5cff9c"), HORIZON, 18)
    fog_band(c, rng, rgb("#2aff9c"), HORIZON - 30, HORIZON, 0.10)


def theme_furnace(c: Canvas, rng) -> None:
    # 火光把地平线烧亮，天上还是黑的：上暗下亮，才像有热源。
    c.band(rgb("#100302"), rgb("#5e1806"), steps=9)
    # 远景：厂房与烟囱，不用城市的楼群，这里没有玻璃幕墙。
    x = -8
    while x < CW + 8:
        w = rng.randint(26, 60)
        h = rng.randint(28, 62)
        c.rect(x, HORIZON - h, w, h + 8, rgb("#2a0d07"))
        c.hline(x, HORIZON - h, w, rgb("#4a1a0c"))
        # 锯齿屋顶
        for sx in range(x, x + w, 8):
            c.hline(sx, HORIZON - h - 2, 6, rgb("#2a0d07"))
        if rng.random() < 0.5:
            cx = x + rng.randint(4, w - 8)
            ch = rng.randint(26, 58)
            c.rect(cx, HORIZON - h - ch, 5, ch, rgb("#260b06"))
            c.hline(cx, HORIZON - h - ch, 5, rgb("#4a1a0c"))
        x += w + rng.randint(4, 12)
    # 三座炉体：砖砌的方塔，正面开一个大拱口
    for x, w, h in ((26, 44, 104), (132, 58, 130), (248, 38, 88)):
        top = HORIZON - h
        c.rect(x, top, w, h, rgb("#3a1409"))
        c.hline(x, top, w, rgb("#6a2410"))
        c.vline(x, top, h, rgb("#4a1c0d"))
        # 砖缝
        for by in range(top + 4, HORIZON, 6):
            c.hline(x, by, w, rgb("#2a0e07"))
        # 拱口
        ax = x + w // 2
        aw = w - 16
        # 拱口：顶窄底宽，才是个炉口而不是一个三角。
        for i in range(aw // 2):
            half = (aw // 2) - i
            c.hline(ax - half, top + 26 + i, half * 2, rgb("#150705"))
        c.rect(ax - aw // 2, top + 26 + aw // 2, aw, HORIZON - top - 26 - aw // 2, rgb("#150705"))
        c.rect(ax - aw // 2 + 2, top + 30 + aw // 2, aw - 4, 14, rgb("#8a2c0a"))
        c.rect(ax - aw // 2 + 3, top + 31 + aw // 2, aw - 6, 10, rgb("#ff7a24"))
        c.rect(ax - aw // 2 + 5, top + 33 + aw // 2, aw - 10, 5, rgb("#ffd34d"))
        # 烟囱
        c.rect(x + 6, top - 18, 6, 18, rgb("#241009"))
        c.hline(x + 6, top - 18, 6, rgb("#40180f"))
    # 横贯的输料管，带支架
    for y, thick in ((HORIZON - 96, 8), (HORIZON - 58, 5)):
        c.rect(0, y, CW, thick, rgb("#2a1109"))
        c.hline(0, y, CW, rgb("#5a2212"))
        c.hline(0, y + thick - 1, CW, rgb("#120504"))
        for x in range(14, CW, 52):
            c.rect(x, y - 6, 3, thick + 12, rgb("#1c0a06"))
    # 火星：向上的短竖线
    for _ in range(46):
        x = rng.randint(0, CW - 1)
        y = rng.randint(HORIZON - 70, HORIZON + 10)
        h = rng.randint(2, 6)
        c.rect(x, y - h, 1, h, rgb("#ff8a3c") if rng.random() < 0.6 else rgb("#ffd34d"))
    neon_sign(c, 186, 96, 14, 26, rgb("#ffb44d"), upright=True)
    floor_slab(c, rgb("#160605"))
    c.hline(0, HORIZON, CW, rgb("#7a2a0c"))
    # 熔渣裂缝：横着裂，缝里透橙光
    for _ in range(26):
        x = rng.randint(0, CW - 12)
        y = rng.randint(HORIZON + 4, CH - 2)
        w = rng.randint(3, 10)
        c.hline(x, y, w, rgb("#c8440e"))
        c.hline(x + 1, y + 1, max(1, w - 3), rgb("#5a1a06"))
    fog_band(c, rng, rgb("#ff5a1e"), HORIZON - 46, HORIZON, 0.10)


def theme_graveyard(c: Canvas, rng) -> None:
    c.band(rgb("#0a0716"), rgb("#332a58"), steps=8)
    # 残墙：只留三个大尖拱，窗少了才像墙，不像货架
    wall = rgb("#221c3c")
    c.rect(0, HORIZON - 96, CW, 96, wall)
    c.hline(0, HORIZON - 96, CW, rgb("#3c3466"))
    for x in (40, 150, 262):
        c.rect(x, HORIZON - 74, 26, 52, rgb("#0d0a1c"))
        # 尖拱：顶上一像素宽，往下慢慢张开
        for i in range(13):
            c.hline(x + 13 - i, HORIZON - 87 + i, i * 2 + 2, rgb("#0d0a1c"))
        c.hline(x, HORIZON - 74, 26, rgb("#3c3466"))
    # 地面
    floor_slab(c, rgb("#100c22"))
    c.hline(0, HORIZON + 1, CW, rgb("#2a2348"))
    # 碑林：一排主碑站得开，前后各补几个小的
    back = rgb("#3a3458")
    main = rgb("#332c50")
    front = rgb("#1b1630")
    for x in range(12, CW, 46):
        h = rng.randint(18, 26)
        c.rect(x, HORIZON - h, 9, h, back)
        c.rect(x + 1, HORIZON - h - 1, 7, 1, back)
    for x in range(-6, CW, 52):
        h = rng.randint(26, 34)
        c.rect(x, HORIZON - h + 4, 13, h, main)
        c.rect(x + 1, HORIZON - h + 3, 11, 1, main)
        c.vline(x, HORIZON - h + 4, h, shade(main, 0.22))
        # 十字
        c.rect(x + 6, HORIZON - h + 9, 1, 14, shade(main, 0.3))
        c.hline(x + 3, HORIZON - h + 14, 7, shade(main, 0.3))
    for x in range(20, CW, 74):
        h = rng.randint(16, 22)
        c.rect(x, HORIZON + 6 - h, 18, h, front)
        c.hline(x, HORIZON + 6 - h, 18, shade(front, 0.2))
    # 枯树
    tx = 280
    c.rect(tx, HORIZON - 108, 3, 108, rgb("#120e24"))
    for _ in range(9):
        bx = tx + rng.randint(-22, 18)
        by = HORIZON - rng.randint(52, 104)
        c.rect(bx, by, 1, rng.randint(8, 20), rgb("#120e24"))
    neon_sign(c, 54, 96, 8, 22, rgb("#a89cff"), upright=True)
    fog_band(c, rng, rgb("#6a58c0"), HORIZON - 30, HORIZON + 22, 0.20)


def theme_docks(c: Canvas, rng) -> None:
    sky_top, sky_low = rgb("#0b1a30"), rgb("#26557c")
    c.band(sky_top, sky_low)
    # 雨幕：斜向短线
    for _ in range(220):
        x = rng.randint(0, CW - 1)
        y = rng.randint(0, CH - 1)
        for i in range(rng.randint(2, 5)):
            c.put(x + i, y + i * 2, rgb("#4c7ea8"))
    far_skyline(c, rng, HORIZON - 8, rgb("#183a5e"), lo=30, hi=80, wmin=20, wmax=44)
    # 龙门吊
    for gx in (30, 210):
        c.rect(gx, HORIZON - 96, 4, 96, rgb("#25405e"))
        c.rect(gx + 34, HORIZON - 96, 4, 96, rgb("#25405e"))
        c.rect(gx, HORIZON - 96, 38, 4, rgb("#2e5078"))
        c.rect(gx + 12, HORIZON - 92, 2, 14, rgb("#1b3350"))
    # 集装箱堆
    box = rgb("#1d4a70")
    for x, y, w, h in ((60, HORIZON - 22, 26, 22), (88, HORIZON - 34, 26, 34),
                       (60, HORIZON - 44, 26, 22), (120, HORIZON - 20, 30, 20),
                       (256, HORIZON - 26, 28, 26)):
        c.rect(x, y, w, h, box)
        c.rect(x, y, w, 1, shade(box, 0.2))
        for ry in range(y + 3, y + h, 5):
            c.hline(x, ry, w, shade(box, -0.2))
    # 闪电
    lx, ly = 150, 20
    for i in range(26):
        c.put(lx + (i % 5) - 2, ly + i, rgb("#bfe4ff"))
    neon_sign(c, 96, 118, 20, 6, rgb("#7cb4ff"))
    neon_sign(c, 300, 96, 8, 18, rgb("#bfe4ff"), upright=True)
    floor_slab(c, rgb("#0c2440"))
    puddle_glow(c, rng, rgb("#7cb4ff"), HORIZON, 26)


def theme_tower(c: Canvas, rng) -> None:
    c.band(rgb("#08040f"), rgb("#2a1248"), steps=8)
    # 塔的内壁：竖向的承重柱，把整面墙切开
    for x in range(18, CW, 58):
        c.rect(x, 0, 7, HORIZON, rgb("#1a0c30"))
        c.vline(x, 0, HORIZON, rgb("#2e1a50"))
        c.vline(x + 6, 0, HORIZON, rgb("#0c0618"))
    # 屏幕：大小不一、有暗屏有亮屏，比整齐的格子像广告塔
    for _ in range(34):
        w = rng.randint(18, 40)
        h = rng.randint(12, 26)
        x = rng.randint(0, CW - w)
        y = rng.randint(6, HORIZON - h - 6)
        frame = rgb("#0e0718")
        c.rect(x - 1, y - 1, w + 2, h + 2, frame)
        roll = rng.random()
        if roll < 0.42:
            color = rgb("#3a1060")
        elif roll < 0.72:
            color = rgb("#b45cff") if rng.random() < 0.6 else rgb("#7c3ad8")
        else:
            color = rgb("#2fe8ff")
        c.rect(x, y, w, h, shade(color, -0.3))
        c.rect(x + 1, y + 1, w - 2, h - 2, color)
        # 画面：几条横向色带，像在播东西
        for sy in range(y + 2, y + h - 2, 3):
            if rng.random() < 0.7:
                c.hline(x + 1, sy, w - 2, shade(color, -0.22))
        if color not in (rgb("#3a1060"),) and rng.random() < 0.4:
            c.rect(x + 2, y + 2, max(2, w // 3), 3, shade(color, 0.4))
    # 光缆：从上层垂下来，绕成弧
    for _ in range(12):
        x = rng.randint(0, CW - 1)
        length = rng.randint(20, 70)
        for y in range(HORIZON - length, HORIZON):
            c.put(x + int(math.sin((y - HORIZON + length) * 0.16) * 4), y, rgb("#0a0514"))
    neon_sign(c, 146, 78, 26, 9, rgb("#e08cff"))
    floor_slab(c, rgb("#08040f"))
    # 地面：一束从屏幕上落下来的光
    for _ in range(30):
        x = rng.randint(0, CW - 8)
        y = rng.randint(HORIZON + 6, CH - 2)
        c.hline(x, y, rng.randint(2, 6), rgb("#3a1a5c"))
    puddle_glow(c, rng, rgb("#b45cff"), HORIZON + 8, 12)


def theme_drain(c: Canvas, rng) -> None:
    sky_top, sky_low = rgb("#101a20"), rgb("#2c3c44")
    c.band(sky_top, sky_low)
    # 拱顶与管道
    for i, y in enumerate(range(20, 160, 28)):
        c.rect(0, y, CW, 8, rgb("#2a3a42"))
        c.hline(0, y, CW, rgb("#42565e"))
        c.hline(0, y + 7, CW, rgb("#0e1518"))
    for x in range(10, CW, 46):
        c.rect(x, 16, 3, 150, rgb("#22303a"))
    # 排水渠：一堵有竖管的墙体
    c.rect(0, HORIZON - 40, CW, 40, rgb("#18232a"))
    for x in range(6, CW, 27):
        c.rect(x, HORIZON - 38, 4, 38, rgb("#26343c"))
        c.vline(x, HORIZON - 38, 38, rgb("#3c5058"))
        # 管箍
        for by in range(HORIZON - 34, HORIZON - 4, 9):
            c.hline(x, by, 4, rgb("#4a626c"))
    # 壁灯
    for x in range(40, CW, 96):
        c.rect(x, HORIZON - 46, 5, 4, rgb("#123038"))
        c.rect(x + 1, HORIZON - 45, 3, 2, rgb("#7cffd8"))
    # 水
    water = rgb("#1e4a56")
    c.rect(0, HORIZON + 8, CW, CH - HORIZON - 8, water)
    for _ in range(60):
        x = rng.randint(0, CW - 4)
        y = rng.randint(HORIZON + 10, CH - 2)
        c.hline(x, y, rng.randint(2, 7), rgb("#3a7c88"))
    # 反光
    neon_sign(c, 74, 74, 8, 30, rgb("#7cffd8"), upright=True)
    neon_sign(c, 240, 110, 14, 6, rgb("#7cffd8"))
    puddle_glow(c, rng, rgb("#7cffd8"), HORIZON + 8, 16)
    floor_slab(c, rgb("#141e24"), HORIZON)
    fog_band(c, rng, rgb("#2a6a70"), HORIZON - 50, HORIZON, 0.10)


def theme_rift(c: Canvas, rng) -> None:
    sky_top, sky_low = rgb("#0a0820"), rgb("#33215e")
    c.band(sky_top, sky_low)
    # 远处碎裂的浮岛
    for _ in range(12):
        x = rng.randint(0, CW - 20)
        y = rng.randint(30, 150)
        w = rng.randint(8, 30)
        h = rng.randint(3, 7)
        c.rect(x, y, w, h, rgb("#2a1e52"))
        c.hline(x, y, w, rgb("#4a3a80"))
        # 底部碎屑
        for _ in range(3):
            c.put(x + rng.randint(0, w - 1), y + h + rng.randint(1, 5), rgb("#140c28"))
    # 背景里的一道竖裂
    seam = 158
    for y in range(0, HORIZON):
        w = 2 + (y % 7 == 0)
        c.rect(seam, y, w, 1, rgb("#2a1c4a"))
    for y in range(6, HORIZON - 6, 3):
        c.put(seam + 1, y, rgb("#c9b6ff"))
    near_skyline(c, rng, HORIZON, rgb("#0a0616"), lo=14, hi=54)
    # 地面裂口
    floor_slab(c, rgb("#0a0618"))
    for x in range(0, CW, 17):
        y = HORIZON + 6 + (x % 13)
        c.rect(x, y, 9, 1, rgb("#3a2a60"))
        c.put(x + 4, y, rgb("#d6c8ff"))
    neon_sign(c, 52, 100, 10, 24, rgb("#d6c8ff"), upright=True)
    puddle_glow(c, rng, rgb("#b9a4ff"), HORIZON, 22)
    fog_band(c, rng, rgb("#6a4ad8"), HORIZON - 44, HORIZON, 0.14)


THEMES = [
    ("bg_01.png", theme_street),
    ("bg_02.png", theme_crystal),
    ("bg_03.png", theme_furnace),
    ("bg_04.png", theme_graveyard),
    ("bg_05.png", theme_docks),
    ("bg_06.png", theme_tower),
    ("bg_07.png", theme_drain),
    ("bg_08.png", theme_rift),
]


def main() -> None:
    out = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_OUT
    out.mkdir(parents=True, exist_ok=True)
    for index, (name, painter) in enumerate(THEMES):
        rng = random.Random(0x9E37 + index * 7919)
        c = Canvas()
        painter(c, rng)
        c.save(out / name)
        print(f"drew {name}")


if __name__ == "__main__":
    main()
