"""Build the 1920x1080 Store cover from a real frame of the game.

The cover used to be drawn from rectangles, which read as a mock-up rather
than a screenshot.  It is now composed from a frame the game itself rendered
(`store/screenshots/combat.png`, captured with `--capture combat`), centred at
its native 1280x960 on a 16:9 canvas.

Why 1280x960 and not a scaled 16:9 crop: the capture is a 2x nearest-neighbour
blit of the 640x480 canvas, so 1280x960 is the only size that keeps every pixel
square.  Cropping to 16:9 would cut the HUD and the bottom bar, and 1.5x with
nearest would make half the scanlines twice as thick as the other half.

The 320 px each side is filled with the same frame, stretched to 16:9, blurred
and darkened.  Flat panels there read as letterboxing; the blurred frame reads
as a stage the screenshot is sitting on, and it is still the game's own colour.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

HERE = Path(__file__).resolve().parent

W, H = 1920, 1080
SHOT_W, SHOT_H = 1280, 960
LEFT = (W - SHOT_W) // 2
TOP = (H - SHOT_H) // 2

BG = (0x12, 0x0C, 0x1F)
CYAN = (0x28, 0xE0, 0xD0)
MAGENTA = (0xD9, 0x3B, 0xFF)
DARK = (0x08, 0x06, 0x12)


def stage(shot: Image.Image) -> Image.Image:
    """The frame itself, stretched to 16:9, blurred and pushed back."""
    wide = shot.resize((W, round(SHOT_H * W / SHOT_W)), Image.Resampling.NEAREST)
    top = (wide.height - H) // 2
    wide = wide.crop((0, top, W, top + H))
    wide = wide.filter(ImageFilter.GaussianBlur(18))
    wide = ImageEnhance.Brightness(wide).enhance(0.62)
    # Pull the far colour back toward the game's own background so the panel
    # never competes with the screenshot for attention.
    far = Image.new("RGB", (W, H), BG)
    wide = Image.blend(wide, far, 0.42)

    # Fade the top and bottom edges to the background.  Without this the HUD
    # rules of the stretched frame survive the blur as two bright lines right
    # at the canvas edge, which reads as a printing error.
    fade = 130
    mask = Image.new("L", (1, H))
    for y in range(H):
        edge = min(y, H - 1 - y)
        mask.putpixel((0, y), max(0, fade - edge) * 255 // fade)
    return Image.composite(far, wide, mask.resize((W, H)))


def compose(shot_path: Path) -> Image.Image:
    shot = Image.open(shot_path).convert("RGB")
    if shot.size != (SHOT_W, SHOT_H):
        raise SystemExit(f"{shot_path} is {shot.size}, expected {SHOT_W}x{SHOT_H}")

    base = stage(shot)
    d = ImageDraw.Draw(base)

    # Top and bottom rules echo the HUD bars the game itself draws.
    d.rectangle((0, 0, W, 5), fill=MAGENTA)
    d.rectangle((0, H - 5, W, H), fill=MAGENTA)

    # Drop shadow under the frame, so the screenshot sits on the stage.
    d.rectangle((LEFT - 8, TOP - 8, LEFT + SHOT_W + 7, TOP + SHOT_H + 7), fill=DARK)

    base.paste(shot, (LEFT, TOP))

    # One-pixel cyan rule around the frame.
    d.rectangle((LEFT - 1, TOP - 1, LEFT + SHOT_W, TOP + SHOT_H), outline=CYAN)
    return base


if __name__ == "__main__":
    import base64
    import io

    cover = compose(HERE / "screenshots" / "combat.png")
    cover.save(HERE / "cover.png", optimize=True)

    # The Store art is rebuilt from these sources by CI, so the base64 copy
    # beside it has to hold the same bytes.
    buffer = io.BytesIO()
    cover.save(buffer, format="PNG", optimize=True)
    encoded = base64.b64encode(buffer.getvalue()).decode("ascii")
    (HERE / "art-sources" / "cover.png.b64").write_text(encoded, encoding="ascii")
    print(f"wrote store/cover.png ({W}x{H}, {len(buffer.getvalue())} bytes) and art-sources/cover.png.b64")
