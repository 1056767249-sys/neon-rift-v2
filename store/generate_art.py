"""Generate the Store icon and cover from geometric primitives.

No third-party images or fonts are used. The PNGs are exported from this
script so their source stays beside them in store/.
"""

from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent

BG = (0x12, 0x0C, 0x1F)
PANEL = (0x1D, 0x15, 0x30)
GRID = (0x2C, 0x20, 0x48)
CYAN = (0x28, 0xE0, 0xD0)
MAGENTA = (0xD9, 0x3B, 0xFF)
ORANGE = (0xFF, 0x9A, 0x3C)
RED = (0xFF, 0x3B, 0x5C)
TEXT = (0xF2, 0xE9, 0xFF)
DARK = (0x08, 0x06, 0x12)


def grid(draw, width, height, step):
    for x in range(0, width, step):
        draw.line((x, 0, x, height), fill=GRID, width=1)
    for y in range(0, height, step):
        draw.line((0, y, width, y), fill=GRID, width=1)


def player(draw, x, y, scale=1):
    s = scale
    draw.rectangle((x + 3*s, y, x + 17*s, y + 8*s), fill=DARK)
    draw.rectangle((x + 4*s, y + 3*s, x + 16*s, y + 15*s), fill=CYAN)
    draw.rectangle((x + 5*s, y + 4*s, x + 15*s, y + 7*s), fill=DARK)
    draw.rectangle((x + 6*s, y + 5*s, x + 14*s, y + 6*s), fill=CYAN)
    draw.rectangle((x + 4*s, y + 15*s, x + 16*s, y + 28*s), fill=DARK)
    draw.rectangle((x + 3*s, y + 20*s, x + 9*s, y + 34*s), fill=DARK)
    draw.rectangle((x + 11*s, y + 20*s, x + 17*s, y + 34*s), fill=DARK)
    draw.rectangle((x + 4*s, y + 17*s, x + 16*s, y + 19*s), fill=ORANGE)
    draw.rectangle((x + 13*s, y + 9*s, x + 25*s, y + 13*s), fill=MAGENTA)


def elite_eye(draw, cx, cy, radius, scale=1):
    draw.ellipse((cx-radius, cy-radius, cx+radius, cy+radius), fill=DARK)
    draw.ellipse((cx-radius+5*scale, cy-radius+5*scale,
                  cx+radius-5*scale, cy+radius-5*scale), fill=PANEL)
    draw.ellipse((cx-radius+11*scale, cy-radius+11*scale,
                  cx+radius-11*scale, cy+radius-11*scale), fill=CYAN)
    draw.ellipse((cx-7*scale, cy-7*scale, cx+7*scale, cy+7*scale), fill=RED)


def make_icon():
    base = Image.new("RGB", (160, 160), BG)
    d = ImageDraw.Draw(base)
    d.rectangle((0, 0, 159, 7), fill=MAGENTA)
    grid(d, 160, 160, 16)
    elite_eye(d, 80, 78, 48, 2)
    player(d, 18, 94, 2)
    d.rectangle((0, 146, 159, 159), fill=PANEL)
    d.rectangle((0, 146, 159, 149), fill=MAGENTA)
    out = base.resize((512, 512), Image.Resampling.NEAREST)
    out.save(HERE / "icon.png")


def make_cover():
    base = Image.new("RGB", (480, 270), BG)
    d = ImageDraw.Draw(base)
    grid(d, 480, 270, 24)
    d.rectangle((0, 0, 479, 5), fill=MAGENTA)
    d.rectangle((16, 40, 88, 190), fill=PANEL)
    d.rectangle((392, 30, 470, 200), fill=PANEL)
    d.rectangle((0, 232, 479, 269), fill=PANEL)
    d.rectangle((0, 232, 479, 235), fill=MAGENTA)
    d.rectangle((120, 190, 280, 196), fill=PANEL)
    d.rectangle((120, 190, 280, 191), fill=MAGENTA)
    d.rectangle((300, 158, 420, 164), fill=PANEL)
    player(d, 136, 154, 2)
    elite_eye(d, 360, 122, 46, 2)
    for i in range(6):
        x = 182 + i * 18
        d.rectangle((x, 170, x + 8, 174), fill=ORANGE)
    out = base.resize((1920, 1080), Image.Resampling.NEAREST)
    out.save(HERE / "cover.png")


if __name__ == "__main__":
    make_icon()
    make_cover()
    print("generated store/icon.png and store/cover.png")
