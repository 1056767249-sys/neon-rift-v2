use crate::ui_atlas::{UI_ADVANCE, UI_ATLAS_COLS, UI_CELL, UI_CHARS};
use raylib_sys::{
    Color, DrawTexturePro, LoadImageFromMemory, LoadTextureFromImage, Rectangle, SetTextureFilter,
    Texture2D, TextureFilter, UnloadImage, Vector2,
};
use std::ffi::{c_int, c_uchar, CString};

// Embedded so the same binary works on desktop and inside the Gizlet package.
static ATLAS_PNG: &[u8] = include_bytes!("../assets/fonts/ui_atlas.png");

pub struct UiFont {
    texture: Texture2D,
}

impl UiFont {
    pub unsafe fn load() -> Self {
        let kind = CString::new(".png").unwrap();
        let image = LoadImageFromMemory(
            kind.as_ptr(),
            ATLAS_PNG.as_ptr() as *const c_uchar,
            ATLAS_PNG.len() as c_int,
        );
        let texture = LoadTextureFromImage(image);
        UnloadImage(image);
        SetTextureFilter(texture, TextureFilter::TEXTURE_FILTER_POINT as c_int);
        Self { texture }
    }

    pub unsafe fn unload(&self) {
        raylib_sys::UnloadTexture(self.texture);
    }

    pub unsafe fn draw(&self, text: &str, x: f32, y: f32, scale: f32, color: Color) {
        let mut cx = x;
        let mut cy = y;
        let line_h = UI_CELL as f32 * scale;
        for ch in text.chars() {
            if ch == '\n' {
                cx = x;
                cy += line_h;
                continue;
            }
            let Some(index) = UI_CHARS.chars().position(|value| value == ch) else {
                continue;
            };
            let advance = UI_ADVANCE[index] as f32;
            let source = Rectangle {
                x: (index % UI_ATLAS_COLS) as f32 * UI_CELL as f32,
                y: (index / UI_ATLAS_COLS) as f32 * UI_CELL as f32,
                width: advance,
                height: UI_CELL as f32,
            };
            let dest = Rectangle {
                x: cx,
                y: cy,
                width: advance * scale,
                height: UI_CELL as f32 * scale,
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
                UI_CHARS
                    .chars()
                    .position(|value| value == ch)
                    .map(|index| UI_ADVANCE[index] as f32 * scale)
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
