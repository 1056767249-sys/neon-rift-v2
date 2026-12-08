use crate::ui_atlas::{UI_ADVANCE, UI_ATLAS_COLS, UI_CELL, UI_CHARS};
use crate::ui_hud_atlas::{HUD_ADVANCE, HUD_ATLAS_COLS, HUD_CELL, HUD_CHARS};
use raylib_sys::{
    Color, DrawTexturePro, LoadImageFromMemory, LoadTextureFromImage, Rectangle, SetTextureFilter,
    Texture2D, TextureFilter, UnloadImage, Vector2,
};
use std::ffi::{c_int, c_uchar, CString};

// Embedded so the same binary works on desktop and inside the Gizlet package.
static ATLAS_PNG: &[u8] = include_bytes!("../assets/fonts/ui_atlas.png");
// 14 px 的一套专门给常驻 HUD：两行的预算放不下 16 px，而 12 px 的中文
// 笔画会糊成块。14 是这两条线之间还能认字的那一档。
static HUD_PNG: &[u8] = include_bytes!("../assets/fonts/ui_hud.png");

/// 一张点阵字图集。16 px 与 14 px 两套共用这一份实现，只有格子大小、
/// 字宽表和字符表不同；绘制路径完全一致，所以两边永远同步。
pub struct UiFont {
    texture: Texture2D,
    cell: usize,
    cols: usize,
    chars: &'static str,
    advance: &'static [u8],
}

impl UiFont {
    pub unsafe fn load() -> Self {
        Self::load_atlas(ATLAS_PNG, UI_CELL, UI_ATLAS_COLS, UI_CHARS, UI_ADVANCE)
    }

    pub unsafe fn load_hud() -> Self {
        Self::load_atlas(
            HUD_PNG,
            HUD_CELL,
            HUD_ATLAS_COLS,
            HUD_CHARS,
            HUD_ADVANCE,
        )
    }

    unsafe fn load_atlas(
        png: &'static [u8],
        cell: usize,
        cols: usize,
        chars: &'static str,
        advance: &'static [u8],
    ) -> Self {
        let kind = CString::new(".png").unwrap();
        let image = LoadImageFromMemory(
            kind.as_ptr(),
            png.as_ptr() as *const c_uchar,
            png.len() as c_int,
        );
        let texture = LoadTextureFromImage(image);
        UnloadImage(image);
        SetTextureFilter(texture, TextureFilter::TEXTURE_FILTER_POINT as c_int);
        Self {
            texture,
            cell,
            cols,
            chars,
            advance,
        }
    }

    pub unsafe fn unload(&self) {
        raylib_sys::UnloadTexture(self.texture);
    }

    pub unsafe fn draw(&self, text: &str, x: f32, y: f32, scale: f32, color: Color) {
        let mut cx = x;
        let mut cy = y;
        let cell = self.cell as f32;
        let line_h = cell * scale;
        for ch in text.chars() {
            if ch == '\n' {
                cx = x;
                cy += line_h;
                continue;
            }
            let Some(index) = self.chars.chars().position(|value| value == ch) else {
                continue;
            };
            let advance = self.advance[index] as f32;
            let source = Rectangle {
                x: (index % self.cols) as f32 * cell,
                y: (index / self.cols) as f32 * cell,
                width: advance,
                height: cell,
            };
            let dest = Rectangle {
                x: cx,
                y: cy,
                width: advance * scale,
                height: cell * scale,
            };
            DrawTexturePro(
                self.texture,
                source,
                dest,
                Vector2 { x: 0.0, y: 0.0 },
                0.0,
                color,
            );
            cx += advance * scale;
        }
    }

    pub fn width(&self, text: &str, scale: f32) -> f32 {
        text.chars()
            .filter_map(|ch| {
                self.chars
                    .chars()
                    .position(|value| value == ch)
                    .map(|index| self.advance[index] as f32 * scale)
            })
            .sum()
    }

    pub unsafe fn draw_centered(
        &self,
        text: &str,
        center_x: f32,
        y: f32,
        scale: f32,
        color: Color,
    ) {
        let width = self.width(text, scale);
        self.draw(text, center_x - width / 2.0, y, scale, color);
    }
}
