//! The colours every part of the game draws with.
//!
//! They used to live in `main.rs`, but the bullet renderer needed the same
//! palette and it lives in its own module now.  One place keeps the neon
//! scheme consistent between the HUD, the world and the projectiles.

use raylib_sys::Color;

pub const BG: Color = Color { r: 0x12, g: 0x0c, b: 0x1f, a: 255 };
pub const PANEL: Color = Color { r: 0x1d, g: 0x15, b: 0x30, a: 255 };
pub const GRID: Color = Color { r: 0x2c, g: 0x20, b: 0x48, a: 255 };
pub const CYAN: Color = Color { r: 0x28, g: 0xe0, b: 0xd0, a: 255 };
pub const MAGENTA: Color = Color { r: 0xd9, g: 0x3b, b: 0xff, a: 255 };
pub const ORANGE: Color = Color { r: 0xff, g: 0x9a, b: 0x3c, a: 255 };
pub const GREEN: Color = Color { r: 0xa8, g: 0xff, b: 0x3e, a: 255 };
pub const RED: Color = Color { r: 0xff, g: 0x3b, b: 0x5c, a: 255 };
pub const YELLOW: Color = Color { r: 0xff, g: 0xe6, b: 0x66, a: 255 };
/// Boss pink: hot enough to differ from the elite red at a glance.
pub const BOSS: Color = Color { r: 0xff, g: 0x6a, b: 0xc8, a: 255 };
pub const TEXT: Color = Color { r: 0xf2, g: 0xe9, b: 0xff, a: 255 };
pub const MUTED: Color = Color { r: 0x9c, g: 0x92, b: 0xb8, a: 255 };
pub const DARK: Color = Color { r: 0x08, g: 0x06, b: 0x12, a: 255 };
pub const SCANLINE: Color = Color { r: 0x00, g: 0x00, b: 0x00, a: 24 };

/// The same colour at a different opacity.
pub fn tint(c: Color, a: u8) -> Color {
    Color { a, ..c }
}
