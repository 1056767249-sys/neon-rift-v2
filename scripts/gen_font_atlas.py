#!/usr/bin/env python3
"""Rebuild the embedded UI glyph atlas from GNU Unifont.

The game draws its own 16x16 bitmap glyphs instead of relying on a system
font, because the Gizlet runtime has no font files installed. This script
scans the Rust sources for every character that can reach the screen, renders
those glyphs from Unifont, and writes both the PNG atlas and the generated
`src/ui_atlas.rs` table.

Usage:
    python scripts/gen_font_atlas.py [path/to/unifont.otf]
"""

from __future__ import annotations

import pathlib
import re
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
CELL = 16
COLS = 16
ASCII = [chr(code) for code in range(0x20, 0x7F)]


def atlas_characters() -> list[str]:
    """ASCII in stable order, then every non-ASCII glyph used in the sources."""
    chars: list[str] = list(ASCII)
    seen = set(chars)
    for path in sorted((ROOT / "src").glob("*.rs")):
        if path.name == "ui_atlas.rs":
            continue
        for ch in path.read_text(encoding="utf-8"):
            if ord(ch) < 0x80 or ch in seen:
                continue
            seen.add(ch)
            chars.append(ch)
    # Arrow glyphs are used by menus even if a refactor drops them from a
    # literal, and the fullwidth colon keeps Chinese punctuation tight.
    for extra in "\u2191\u2193\uff1a":
        if extra not in seen:
            seen.add(extra)
            chars.append(extra)
    return chars


def render(chars: list[str], font_path: pathlib.Path, cell_size: int) -> Image.Image:
    font = ImageFont.truetype(str(font_path), cell_size)
    rows = (len(chars) + COLS - 1) // COLS
    atlas = Image.new("RGBA", (COLS * cell_size, rows * cell_size), (0, 0, 0, 0))
    for index, ch in enumerate(chars):
        cell = Image.new("L", (cell_size, cell_size), 0)
        draw = ImageDraw.Draw(cell)
        draw.text((0, 0), ch, font=font, fill=255)
        bbox = cell.getbbox()
        if bbox is None:
            continue
        # ASCII keeps its 8px column so half-width text stays compact; the
        # glyph itself is already left-aligned inside the cell by Unifont.
        mask = cell.point(lambda value: 255 if value > 96 else 0)
        atlas.paste(
            (255, 255, 255, 255),
            ((index % COLS) * cell_size, (index // COLS) * cell_size),
            mask,
        )
    return atlas


def write_rust(chars: list[str], out: pathlib.Path, cell_size: int, prefix: str) -> None:
    advances = [cell_size // 2 if ord(ch) < 0x80 else cell_size for ch in chars]
    escaped = (
        "".join(chars)
        .replace("\\", "\\\\")
        .replace('"', '\\"')
    )
    advances_src = ",".join(str(value) for value in advances)
    out.write_text(
        "// Generated from GNU Unifont 16.0.04 (SIL OFL 1.1). Do not edit by hand.\n"
        "// Regenerate with: python scripts/gen_font_atlas.py\n"
        f"pub const {prefix}_ATLAS_COLS: usize = {COLS};\n"
        f"pub const {prefix}_CELL: usize = {cell_size};\n"
        f'pub const {prefix}_CHARS: &str = "{escaped}";\n'
        f"pub const {prefix}_ADVANCE: &[u8] = &[{advances_src}];\n",
        encoding="utf-8",
    )


def main() -> int:
    if len(sys.argv) > 1:
        font_path = pathlib.Path(sys.argv[1])
    else:
        font_path = pathlib.Path.home() / "AppData/Local/Temp/neon-font/unifont.otf"
    if not font_path.exists():
        print(f"font not found: {font_path}", file=sys.stderr)
        return 1

    chars = atlas_characters()
    # 两套：16 px 给所有菜单和卡片，14 px 给常驻 HUD。HUD 需要比菜单
    # 轻一档（两行的预算只够 14），但 12 px 的中文笔画会糊成块，所以
    # 取 14 —— 缩得动，也还认得出。
    for cell_size, png_name, rust_name, prefix in (
        (CELL, "ui_atlas", "ui_atlas.rs", "UI"),
        (14, "ui_hud", "ui_hud_atlas.rs", "HUD"),
    ):
        atlas = render(chars, font_path, cell_size)
        png = ROOT / f"assets/fonts/{png_name}.png"
        atlas.save(png)
        write_rust(chars, ROOT / f"src/{rust_name}", cell_size, prefix)
        print(f"{len(chars)} glyphs @{cell_size}px -> {png.relative_to(ROOT)} {atlas.size}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
