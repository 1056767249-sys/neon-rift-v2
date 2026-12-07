"""A tiny cel-shading pen for hand-drawn pixel sprites.

Everything is drawn at ``SS``x and resolved down once, so curve edges stay clean
at the final pixel size.  The look it targets is the reference sheet's: a dark
outer contour, two or three flat tone steps per surface, a soft top-left light
and a neon rim for the glow parts.

Primitives are mask based.  A shape becomes an alpha mask, tones are produced by
eroding that mask (blur + threshold keeps the edge smooth) and shifting it, so
shading follows the silhouette instead of being a second polygon that has to be
eyeballed into place.
"""

from __future__ import annotations

import math
from typing import Iterable, Sequence

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SS = 4

# ---------------------------------------------------------------- palette
HAIR = (110, 40, 24, 255)
HAIR_HI = (163, 74, 46, 255)
HAIR_LO = (68, 20, 15, 255)
SKIN = (247, 192, 164, 255)
SKIN_HI = (255, 220, 198, 255)
SKIN_LO = (208, 142, 122, 255)
LENS = (111, 232, 206, 255)
LENS_HI = (200, 255, 242, 255)
LENS_LO = (42, 143, 133, 255)
FRAME = (40, 50, 60, 255)
FRAME_HI = (74, 88, 100, 255)
TEAL = (46, 205, 185, 255)
TEAL_HI = (111, 230, 210, 255)
TEAL_LO = (14, 142, 134, 255)
TEAL_DK = (8, 107, 102, 255)
TEE = (20, 20, 26, 255)
TEE_HI = (44, 44, 53, 255)
PANTS = (35, 39, 46, 255)
PANTS_HI = (58, 64, 73, 255)
PANTS_LO = (21, 24, 29, 255)
GLOVE = (27, 30, 36, 255)
GLOVE_HI = (59, 64, 72, 255)
BOOT = (30, 34, 40, 255)
BOOT_HI = (54, 60, 69, 255)
NEON = (124, 255, 158, 255)
NEON_DK = (27, 102, 58, 255)
METAL = (74, 84, 96, 255)
METAL_HI = (120, 134, 148, 255)
OUTLINE = (16, 14, 22, 255)


def _catmull(p0, p1, p2, p3, t):
    t2 = t * t
    t3 = t2 * t
    return (
        0.5 * ((2 * p1[0]) + (-p0[0] + p2[0]) * t
               + (2 * p0[0] - 5 * p1[0] + 4 * p2[0] - p3[0]) * t2
               + (-p0[0] + 3 * p1[0] - 3 * p2[0] + p3[0]) * t3),
        0.5 * ((2 * p1[1]) + (-p0[1] + p2[1]) * t
               + (2 * p0[1] - 5 * p1[1] + 4 * p2[1] - p3[1]) * t2
               + (-p0[1] + 3 * p1[1] - 3 * p2[1] + p3[1]) * t3),
    )


def curve(pts: Sequence[tuple[float, float]], closed: bool = True,
          step: float = 0.12) -> list[tuple[float, float]]:
    """Catmull-Rom through the control points, resampled to a dense outline."""
    n = len(pts)
    if n < 3:
        return list(pts)
    out: list[tuple[float, float]] = []
    count = n if closed else n - 1
    for i in range(count):
        p0 = pts[(i - 1) % n] if closed else pts[max(i - 1, 0)]
        p1 = pts[i % n]
        p2 = pts[(i + 1) % n]
        p3 = pts[(i + 2) % n] if closed else pts[min(i + 2, n - 1)]
        t = 0.0
        while t < 1.0:
            out.append(_catmull(p0, p1, p2, p3, t))
            t += step
    return out


def lerp_color(a: Sequence[int], b: Sequence[int], t: float) -> tuple[int, int, int, int]:
    return (
        int(a[0] + (b[0] - a[0]) * t),
        int(a[1] + (b[1] - a[1]) * t),
        int(a[2] + (b[2] - a[2]) * t),
        int((a[3] if len(a) > 3 else 255) * (1 - t) + (b[3] if len(b) > 3 else 255) * t),
    )


def shade(color: Sequence[int], k: float) -> tuple[int, int, int, int]:
    """Scale a colour's brightness (k < 1 darkens, k > 1 lifts toward white)."""
    if k <= 1.0:
        return (int(color[0] * k), int(color[1] * k), int(color[2] * k), 255)
    t = k - 1.0
    return (
        int(color[0] + (255 - color[0]) * t),
        int(color[1] + (255 - color[1]) * t),
        int(color[2] + (255 - color[2]) * t),
        255,
    )


class Pen:
    """A supersampled RGBA canvas with mask-based painting helpers."""

    def __init__(self, size: tuple[int, int], ss: int = SS) -> None:
        self.w, self.h = size
        self.ss = ss
        self.img = Image.new("RGBA", (self.w * ss, self.h * ss), (0, 0, 0, 0))
        self._blank = Image.new("L", self.img.size, 0)

    # ----------------------------------------------------------- mask helpers
    def _scale(self, pts: Iterable[tuple[float, float]]) -> list[tuple[float, float]]:
        s = self.ss
        return [(x * s, y * s) for x, y in pts]

    def mask(self, pts: Sequence[tuple[float, float]], smooth: bool = True) -> Image.Image:
        m = Image.new("L", self.img.size, 0)
        poly = self._scale(curve(pts) if smooth else pts)
        if len(poly) >= 3:
            ImageDraw.Draw(m).polygon(poly, fill=255)
        return m

    def mask_ellipse(self, cx: float, cy: float, rx: float, ry: float) -> Image.Image:
        s = self.ss
        m = Image.new("L", self.img.size, 0)
        ImageDraw.Draw(m).ellipse(
            ((cx - rx) * s, (cy - ry) * s, (cx + rx) * s, (cy + ry) * s), fill=255
        )
        return m

    @staticmethod
    def erode(mask: Image.Image, r: float) -> Image.Image:
        """Shrink a mask by *r* final-space pixels, keeping the edge smooth."""
        b = mask.filter(ImageFilter.GaussianBlur(r * 2.0))
        return b.point(lambda v: 255 if v > 210 else 0)

    @staticmethod
    def dilate(mask: Image.Image, r: float) -> Image.Image:
        b = mask.filter(ImageFilter.GaussianBlur(r * 2.0))
        return b.point(lambda v: 255 if v > 40 else 0)

    def shift(self, mask: Image.Image, dx: float, dy: float) -> Image.Image:
        s = self.ss
        out = Image.new("L", mask.size, 0)
        out.paste(mask, (int(dx * s), int(dy * s)))
        return out

    # -------------------------------------------------------------- painting
    def paint(self, mask: Image.Image, color: Sequence[int], alpha: int = 255) -> None:
        col = (color[0], color[1], color[2], alpha)
        solid = Image.new("RGBA", self.img.size, col)
        self.img.paste(solid, (0, 0), mask)

    def soft(self, mask: Image.Image, color: Sequence[int], radius: float,
             strength: float = 1.0) -> None:
        """Glow: a blurred copy of the mask painted underneath, multiplied."""
        if strength <= 0:
            return
        g = mask.filter(ImageFilter.GaussianBlur(radius * self.ss))
        if strength < 1.0:
            g = g.point(lambda v: int(v * strength))
        self.paint(g, color)

    def tone(self, mask: Image.Image, base: Sequence[int],
             shadow: Sequence[int] | None = None, light: Sequence[int] | None = None,
             offset: tuple[float, float] = (2.5, 3.5), inset: float = 2.0,
             light_offset: tuple[float, float] = (-2.0, -3.0)) -> None:
        """Flat base + one shadow pass + one highlight pass, cel-style."""
        self.paint(mask, base)
        if shadow:
            er = self.erode(mask, inset)
            sh = self.shift(er, offset[0], offset[1])
            self.paint(ImageChops.multiply(ImageChops.subtract(mask, sh), mask), shadow)
        if light:
            er = self.erode(mask, inset)
            sh = self.shift(er, light_offset[0], light_offset[1])
            core = ImageChops.subtract(mask, sh)
            # Keep the highlight on the lit side only.
            er2 = self.erode(mask, inset * 2.2)
            sh2 = self.shift(er2, light_offset[0] * 1.4, light_offset[1] * 1.4)
            self.paint(ImageChops.multiply(core, sh2), light)

    def outline(self, mask: Image.Image, width: float = 1.4,
                color: Sequence[int] = OUTLINE) -> Image.Image:
        """Draw a contour just outside *mask*; returns mask grown by the outline."""
        grown = self.dilate(mask, width)
        ring = ImageChops.subtract(grown, mask)
        self.paint(ring, color)
        return grown

    def stroke(self, pts: Sequence[tuple[float, float]], color: Sequence[int],
               width: float = 1.2, closed: bool = False, smooth: bool = True) -> None:
        s = self.ss
        poly = self._scale(curve(pts) if smooth else pts)
        m = Image.new("L", self.img.size, 0)
        d = ImageDraw.Draw(m)
        seq = poly + ([poly[0]] if closed and poly else [])
        d.line(seq, fill=255, width=max(1, int(width * s)), joint="curve")
        self.paint(m, color)

    def dot(self, cx: float, cy: float, r: float, color: Sequence[int],
            alpha: int = 255) -> None:
        self.paint(self.mask_ellipse(cx, cy, r, r), color, alpha)

    # ---------------------------------------------------------------- compose
    def draw(self, other: "Pen", mask: Image.Image | None = None) -> None:
        if mask is None:
            self.img.alpha_composite(other.img)
        else:
            layer = other.img.copy()
            layer.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
            self.img.alpha_composite(layer)

    def resolve(self, outline_px: float = 0.0) -> Image.Image:
        im = self.img
        if outline_px > 0:
            m = im.getchannel("A").point(lambda v: 255 if v > 40 else 0)
            ring = ImageChops.subtract(self.dilate(m, outline_px), m)
            base = Image.new("RGBA", im.size, OUTLINE)
            base.putalpha(ring)
            base.alpha_composite(im)
            im = base
        return im.resize((self.w, self.h), Image.LANCZOS)


def limb(pen: Pen, a: tuple[float, float], b: tuple[float, float],
         w_top: float, w_bot: float, base, shadow, light,
         bow: float = 0.0, cap: bool = True) -> Image.Image:
    """A tapered capsule between two joints - the workhorse for arms and legs."""
    ax, ay = a
    bx, by = b
    dx, dy = bx - ax, by - ay
    ln = math.hypot(dx, dy) or 1.0
    nx, ny = -dy / ln, dx / ln
    pts = [
        (ax + nx * w_top * 0.5, ay + ny * w_top * 0.5),
        (bx + nx * w_bot * 0.5 + nx * bow, by + ny * w_bot * 0.5),
        (bx - nx * w_bot * 0.5 + nx * bow, by - ny * w_bot * 0.5),
        (ax - nx * w_top * 0.5, ay - ny * w_top * 0.5),
    ]
    m = pen.mask(pts, smooth=False)
    if cap:
        m = ImageChops.lighter(m, pen.mask_ellipse(ax, ay, w_top * 0.5, w_top * 0.5))
        m = ImageChops.lighter(m, pen.mask_ellipse(bx, by, w_bot * 0.5, w_bot * 0.5))
    pen.tone(m, base, shadow, light, offset=(2.0, 2.5), inset=1.6,
             light_offset=(-1.6, -2.2))
    return m
