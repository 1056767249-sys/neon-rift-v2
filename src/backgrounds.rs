//! Painted room backdrops plus the motion that keeps them alive.
//!
//! Every room is one hand-painted sheet, pixelised onto the same 3x3 grid as
//! the actors (see `scripts/build_backgrounds.py`).  A still sheet would read
//! as a photo pasted behind the fight, so each room also owns a weather
//! layer: rain over the neon street, embers over the foundry, dust over the
//! graveyard.  Those layers are procedural and cheap - a handful of
//! rectangles and lines per frame - so the room still breathes at 60 fps.
//!
//! The sheets are drawn as a single textured quad per frame, so the whole
//! backdrop costs one draw call plus the weather overlay.

use crate::game::{SCREEN_H, SCREEN_W};
use crate::paint;
use raylib_sys::{
    Color,
    Rectangle,
    Texture2D,
    Vector2,
};
use crate::paint::{
    rectangle as DrawRectangle,
    rectangle_gradient_v as DrawRectangleGradientV,
    texture_pro as DrawTexturePro,
};

/// Number of painted rooms: one per theme.
pub const BG_COUNT: usize = 8;

static BG_PNGS: [&[u8]; BG_COUNT] = [
    include_bytes!("../assets/backgrounds/bg_01.png"),
    include_bytes!("../assets/backgrounds/bg_02.png"),
    include_bytes!("../assets/backgrounds/bg_03.png"),
    include_bytes!("../assets/backgrounds/bg_04.png"),
    include_bytes!("../assets/backgrounds/bg_05.png"),
    include_bytes!("../assets/backgrounds/bg_06.png"),
    include_bytes!("../assets/backgrounds/bg_07.png"),
    include_bytes!("../assets/backgrounds/bg_08.png"),
];

/// What the weather layer of a room does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    /// Diagonal rain and drifting haze.
    Rain,
    /// Falling rubble chunks with a dust trail.
    Rubble,
    /// Embers rising out of the floor.
    Embers,
    /// Low fog banks crawling sideways.
    Fog,
    /// Wind-driven rain plus a periodic lightning flash.
    Storm,
    /// Rising data motes and a scanning pulse.
    Data,
    /// Dust motes and a slow flicker of the failing tubes.
    Dust,
    /// Torn light: motes pulled upward into a vertical seam that keeps opening
    /// and closing where the rift shows through.
    Rift,
}

impl Weather {
    pub fn of(room: usize) -> Self {
        match room % BG_COUNT {
            0 => Weather::Rain,
            1 => Weather::Rubble,
            2 => Weather::Embers,
            3 => Weather::Fog,
            4 => Weather::Storm,
            5 => Weather::Data,
            6 => Weather::Dust,
            _ => Weather::Rift,
        }
    }
}

/// The accent light a room throws onto the floor and the HUD.
pub fn room_accent(room: usize) -> Color {
    match room % BG_COUNT {
        0 => Color {
            r: 0x36,
            g: 0xd8,
            b: 0xff,
            a: 255,
        },
        1 => Color {
            r: 0x5c,
            g: 0xff,
            b: 0x9c,
            a: 255,
        },
        2 => Color {
            r: 0xff,
            g: 0x8a,
            b: 0x3c,
            a: 255,
        },
        3 => Color {
            r: 0xa8,
            g: 0x9c,
            b: 0xff,
            a: 255,
        },
        4 => Color {
            r: 0x7c,
            g: 0xb4,
            b: 0xff,
            a: 255,
        },
        5 => Color {
            r: 0xd8,
            g: 0x74,
            b: 0xff,
            a: 255,
        },
        6 => Color {
            r: 0xff,
            g: 0xc4,
            b: 0x5c,
            a: 255,
        },
        _ => Color {
            r: 0xd6,
            g: 0xc8,
            b: 0xff,
            a: 255,
        },
    }
}

/// Textures for every painted room.
pub struct BackgroundBank {
    sheets: [Texture2D; BG_COUNT],
    /// Horizontally flipped copies.  A negative destination width does not
    /// mirror reliably in raylib 6, so the flip is baked into a second texture.
    mirrors: [Texture2D; BG_COUNT],
}

impl BackgroundBank {
    pub unsafe fn load() -> Self {
        let blank = Texture2D {
            id: 0,
            width: 0,
            height: 0,
            mipmaps: 0,
            format: 0,
        };
        let mut sheets = [blank; BG_COUNT];
        let mut mirrors = [blank; BG_COUNT];
        for index in 0..BG_COUNT {
            sheets[index] = load_png(BG_PNGS[index]);
            mirrors[index] = load_flipped_png(BG_PNGS[index]);
        }
        Self { sheets, mirrors }
    }

    pub unsafe fn unload(&self) {
        for sheet in self.sheets.iter().copied() {
            raylib_sys::UnloadTexture(sheet);
        }
        for sheet in self.mirrors.iter().copied() {
            raylib_sys::UnloadTexture(sheet);
        }
    }

    fn sheet(&self, room: usize) -> Texture2D {
        let index = room % BG_COUNT;
        if room / BG_COUNT % 2 == 1 {
            self.mirrors[index]
        } else {
            self.sheets[index]
        }
    }
}

unsafe fn load_png(bytes: &[u8]) -> Texture2D {
    let kind = std::ffi::CString::new(".png").unwrap();
    let image = raylib_sys::LoadImageFromMemory(
        kind.as_ptr(),
        bytes.as_ptr(),
        bytes.len() as std::ffi::c_int,
    );
    let texture = raylib_sys::LoadTextureFromImage(image);
    raylib_sys::UnloadImage(image);
    raylib_sys::SetTextureFilter(
        texture,
        raylib_sys::TextureFilter::TEXTURE_FILTER_POINT as i32,
    );
    texture
}

unsafe fn load_flipped_png(bytes: &[u8]) -> Texture2D {
    let kind = std::ffi::CString::new(".png").unwrap();
    let mut image = raylib_sys::LoadImageFromMemory(
        kind.as_ptr(),
        bytes.as_ptr(),
        bytes.len() as std::ffi::c_int,
    );
    raylib_sys::ImageFlipHorizontal(&mut image);
    let texture = raylib_sys::LoadTextureFromImage(image);
    raylib_sys::UnloadImage(image);
    raylib_sys::SetTextureFilter(
        texture,
        raylib_sys::TextureFilter::TEXTURE_FILTER_POINT as i32,
    );
    texture
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn tint(c: Color, a: u8) -> Color {
    Color { a, ..c }
}

/// Draw the painted sheet of a room, filling the screen exactly.
///
/// The sheet is already 640x480, so this is a 1:1 blit.  A slow vertical
/// breathe keeps it from looking like a still photo.
pub unsafe fn draw_sheet(bank: &BackgroundBank, room: usize, time: f32, scroll: f32) {
    let sheet = bank.sheet(room);
    let variant = room / BG_COUNT;
    let drift = ((time * 0.9).sin() * 1.2).round() as f32;
    let breathe = 1.0 + (time * 0.35).sin() * 0.004;
    let w = SCREEN_W as f32 * breathe;
    let h = SCREEN_H as f32 * breathe;
    // Variants of one painting need to read as different rooms.  A per-variant
    // colour grade costs no extra texture, and flipping every other variant
    // moves every landmark to the other side of the screen.
    let grade = match variant % 4 {
        0 => (255, 255, 255), // the original painting
        1 => (208, 226, 255), // cold, moonlit
        2 => (255, 214, 186), // warm, sodium-lit
        _ => (186, 192, 232), // dim, late shift
    };
    let dx = (SCREEN_W as f32 - w) * 0.5;
    // The viewport only shows 640 px of a 1280 px room.  Dragging a duplicate
    // sheet by a quarter of the camera travel gives the painted city a cheap
    // parallax without a second texture or a visible seam.
    let shift = (scroll * 0.25).rem_euclid(SCREEN_W as f32);
    for x in [-shift + dx, SCREEN_W as f32 - shift + dx] {
        DrawTexturePro(
            sheet,
            Rectangle {
                x: 0.0,
                y: 0.0,
                width: SCREEN_W as f32,
                height: SCREEN_H as f32,
            },
            Rectangle {
                x,
                y: (SCREEN_H as f32 - h) * 0.5 + drift,
                width: w,
                height: h,
            },
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            Color {
                r: grade.0,
                g: grade.1,
                b: grade.2,
                a: 255,
            },
        );
    }
}

/// The weather layer of a room: everything that moves on top of the sheet.
pub unsafe fn draw_weather(room: usize, time: f32) {
    match Weather::of(room) {
        Weather::Rain => weather_rain(time, 0.20, 64, 62),
        Weather::Rubble => weather_rubble(time),
        Weather::Embers => weather_embers(time),
        Weather::Fog => weather_fog(time),
        Weather::Storm => weather_storm(time),
        Weather::Data => weather_data(time),
        Weather::Dust => weather_dust(time),
        Weather::Rift => weather_rift(time),
    }
}

/// Slanted rain.
///
/// Two passes: a wide dim one for depth and a narrow bright one in front.
/// The near streaks are pale white rather than accent-coloured, because a
/// cyan line over a cyan painting disappears - a pale one does not.
unsafe fn weather_rain(time: f32, slant: f32, count: u32, alpha: u8) {
    // Far layer: many thin pale streaks.  Pale, not accent-coloured: a cyan
    // streak over a cyan painting is invisible.
    for i in 0..count {
        let seed = hash(i.wrapping_mul(7919).wrapping_add(37));
        let x0 = (seed % 3600) as f32 / 5.0 - 40.0;
        let speed = 190.0 + ((seed >> 7) % 120) as f32;
        let phase = ((seed >> 15) % 2048) as f32;
        let y = ((time * speed + phase) % 560.0) - 60.0;
        let len = 8.0 + ((seed >> 24) % 5) as f32 * 2.0;
        let x = x0 + y * slant;
        paint::line(
            x as i32,
            y as i32,
            (x + slant * len) as i32,
            (y + len) as i32,
            tint(
                Color {
                    r: 206,
                    g: 226,
                    b: 248,
                    a: 255,
                },
                alpha,
            ),
        );
    }
    // Near layer: fewer, longer, brighter and two pixels wide.
    for i in 0..count {
        let seed = hash(i.wrapping_mul(4409).wrapping_add(1021));
        let x0 = (seed % 3600) as f32 / 5.0 - 40.0;
        let speed = 250.0 + ((seed >> 7) % 140) as f32;
        let phase = ((seed >> 15) % 2048) as f32;
        let y = ((time * speed + phase) % 560.0) - 60.0;
        let len = 16.0 + ((seed >> 24) % 7) as f32 * 3.0;
        let x = x0 + y * slant;
        let bright = ((alpha as f32) * 2.4).min(255.0) as u8;
        paint::line_ex(
            Vector2 { x, y },
            Vector2 {
                x: x + slant * len,
                y: y + len,
            },
            2.0,
            tint(
                Color {
                    r: 238,
                    g: 246,
                    b: 255,
                    a: 255,
                },
                bright,
            ),
        );
    }
}

/// Chunks of masonry falling out of the broken skyline.
unsafe fn weather_rubble(time: f32) {
    let accent = room_accent(1);
    for i in 0..9u32 {
        let seed = hash(i.wrapping_mul(5171).wrapping_add(13));
        let x = (seed % 3600) as f32 / 5.6;
        let speed = 46.0 + ((seed >> 9) % 70) as f32;
        let phase = ((seed >> 17) % 4096) as f32;
        let y = ((time * speed + phase) % 520.0) - 40.0;
        let size = 4.0 + ((seed >> 5) % 5) as f32;
        let spin = (time * 1.6 + phase * 0.02) as i32 % 4;
        let color = if spin % 2 == 0 { accent } else { Color { r: 236, g: 244, b: 250, a: 255 } };
        DrawRectangle(
            x as i32,
            y as i32,
            size as i32,
            size as i32,
            tint(color, 245),
        );
        // A lit top edge, so the chunk reads as a solid block against the
        // pale masonry behind it.
        DrawRectangle(
            x as i32,
            y as i32,
            size as i32,
            1,
            tint(Color {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }, 210),
        );
        // A short trail behind the chunk reads as motion blur.
        DrawRectangle(
            x as i32,
            (y + size + 3.0) as i32,
            (size * 0.6) as i32,
            4,
            tint(color, 90),
        );
    }
}

/// Embers climbing out of the floor, brighter the closer they get.
unsafe fn weather_embers(time: f32) {
    for i in 0..30u32 {
        let seed = hash(i.wrapping_mul(2749).wrapping_add(71));
        let x0 = (seed % 3600) as f32 / 5.0;
        let speed = 26.0 + ((seed >> 11) % 46) as f32;
        let phase = ((seed >> 19) % 4096) as f32;
        let y = 460.0 - ((time * speed + phase) % 460.0);
        let sway = ((time * 0.9 + phase * 0.01).sin() * 7.0) as f32;
        // Embers cool as they rise.
        let heat = (y / 460.0).clamp(0.0, 1.0);
        let color = Color {
            r: 255,
            g: (150.0 + 90.0 * heat) as u8,
            b: (40.0 + 70.0 * heat * heat) as u8,
            a: 255,
        };
        let size = if heat > 0.7 { 3.0 } else { 2.0 };
        DrawRectangle(
            (x0 + sway) as i32,
            y as i32,
            size as i32,
            size as i32,
            tint(color, (120.0 + 135.0 * heat) as u8),
        );
        // A white-hot core on the nearest embers.
        if heat > 0.55 {
            DrawRectangle(
                (x0 + sway) as i32,
                y as i32,
                1,
                1,
                tint(Color {
                    r: 255,
                    g: 244,
                    b: 210,
                    a: 255,
                }, (150.0 * heat) as u8),
            );
        }
    }
}

/// Fog banks sliding sideways across the floor.
unsafe fn weather_fog(time: f32) {
    let accent = room_accent(3);
    for i in 0..5u32 {
        let seed = hash(i.wrapping_mul(3301).wrapping_add(53));
        let speed = 9.0 + ((seed >> 7) % 16) as f32;
        let phase = ((seed >> 15) % 4096) as f32;
        let y = 250.0 + ((seed >> 23) % 4) as f32 * 34.0;
        let h = 34.0 + ((seed >> 3) % 3) as f32 * 16.0;
        let w = 190.0 + ((seed >> 11) % 9) as f32 * 34.0;
        let x = ((time * speed + phase) % (SCREEN_W as f32 + w)) - w;
        // A four-corner gradient: light along the top, fading out on the
        // sides and the bottom.  A flat rectangle would read as a grey band
        // pasted over the scene instead of a bank of fog.
        let lit = tint(Color {
            r: 236,
            g: 232,
            b: 255,
            a: 255,
        }, 62);
        let dim = tint(accent, 34);
        let clear = tint(accent, 0);
        paint::rectangle_gradient_ex(
            Rectangle {
                x,
                y,
                width: w,
                height: h,
            },
            lit,
            dim,
            clear,
            clear,
        );
    }
}

/// A rainstorm with periodic lightning.  The flash lights the whole sheet
/// from above and briefly silences the rain, which is what sells it.
unsafe fn weather_storm(time: f32) {
    let accent = room_accent(4);
    // Two flash cycles per storm: a double strike reads more like lightning
    // than a single blink.  The offset keeps the first frame of a room out
    // of the flash, so a freshly loaded room is never washed out.
    let period = 5.4;
    let local = (time + 1.7) % period;
    let strike = if local < 0.09 {
        1.0 - local / 0.09
    } else if local > 0.14 && local < 0.21 {
        0.7 - (local - 0.14) / 0.07
    } else {
        0.0
    };
    if strike > 0.0 {
        DrawRectangle(
            0,
            0,
            SCREEN_W as i32,
            SCREEN_H as i32,
            tint(Color {
                r: 214,
                g: 226,
                b: 255,
                a: 255,
            }, (78.0 * strike) as u8),
        );
    }
    // Rain keeps falling, but it is hard to see during a flash.
    let rain_alpha = (62.0 - 40.0 * strike) as u8;
    weather_rain(time, 0.34, 76, rain_alpha);
    // A bolt down the middle of the sheet during the strike.
    if strike > 0.55 {
        let x = 352.0;
        for k in 0..7 {
            let wobble = ((k * 37) % 11) as f32 - 5.0;
            paint::line(
                (x + wobble) as i32,
                (k as f32 * 22.0) as i32,
                (x + wobble * 1.6) as i32,
                (k as f32 * 22.0 + 12.0) as i32,
                tint(Color {
                    r: 236,
                    g: 244,
                    b: 255,
                    a: 255,
                }, (200.0 * strike) as u8),
            );
        }
    }
    // Spray kicked up where the rain lands.
    for i in 0..6u32 {
        let seed = hash(i.wrapping_mul(4231).wrapping_add(97));
        let x = (seed % 3600) as f32 / 5.6;
        let phase = ((seed >> 15) % 4096) as f32;
        let y = 470.0 - ((time * 3.0 + phase) % 60.0);
        DrawRectangle(
            x as i32,
            y as i32,
            2,
            1,
            tint(accent, 40),
        );
    }
}

/// Data motes rising toward a scanning band of light.
unsafe fn weather_data(time: f32) {
    let accent = room_accent(5);
    // A slow scan line sweeps down the corridor.
    let scan = (time * 46.0) % (SCREEN_H as f32 + 60.0) - 60.0;
    DrawRectangleGradientV(
        0,
        scan as i32,
        SCREEN_W as i32,
        26,
        tint(accent, 0),
        tint(accent, 34),
    );
    for i in 0..40u32 {
        let seed = hash(i.wrapping_mul(1879).wrapping_add(29));
        let x = (seed % 3600) as f32 / 5.0;
        let speed = 30.0 + ((seed >> 9) % 44) as f32;
        let phase = ((seed >> 17) % 4096) as f32;
        let y = 440.0 - ((time * speed + phase) % 440.0);
        // Motes near the scan line light up.
        let near = 1.0 - ((y - scan).abs() / 40.0).clamp(0.0, 1.0);
        // Pale in the body, accent-coloured where the beam catches them.
        let color = if near > 0.5 {
            Color {
                r: 244,
                g: 236,
                b: 255,
                a: 255,
            }
        } else {
            accent
        };
        DrawRectangle(
            x as i32,
            y as i32,
            2,
            5,
            tint(color, (60.0 + 195.0 * near) as u8),
        );
    }
}

/// Dust in the dead tubes, plus the flicker of a failing light.
unsafe fn weather_dust(time: f32) {
    let accent = room_accent(6);
    // The tube on the left stutters: mostly on, with a couple of dropouts.
    let local = time % 3.7;
    let on = if local < 0.05 {
        0.15
    } else if local > 0.09 && local < 0.14 {
        0.5
    } else {
        1.0
    };
    let flicker = 0.75 + 0.25 * (time * 11.0).sin();
    // A cone of light under the failing tube.
    for k in 0..7 {
        let half = 26.0 + k as f32 * 9.0;
        DrawRectangle(
            (125 - half as i32) as i32,
            (28 + k * 4) as i32,
            (half * 2.0) as i32,
            4,
            tint(accent, (16.0 * on * flicker) as u8),
        );
    }
    DrawRectangleGradientV(
        60,
        30,
        130,
        150,
        tint(accent, (52.0 * on * flicker) as u8),
        tint(accent, 0),
    );
    for i in 0..24u32 {
        let seed = hash(i.wrapping_mul(3541).wrapping_add(61));
        let x = (seed % 3600) as f32 / 5.0;
        let speed = 6.0 + ((seed >> 9) % 18) as f32;
        let phase = ((seed >> 17) % 4096) as f32;
        let y = 430.0 - ((time * speed + phase) % 430.0);
        let sway = ((time * 0.5 + phase * 0.01).sin() * 9.0) as f32;
        DrawRectangle(
            (x + sway) as i32,
            y as i32,
            2,
            2,
            tint(Color {
                r: 252,
                g: 240,
                b: 208,
                a: 255,
            }, (40.0 + 90.0 * on) as u8),
        );
    }
}

/// Torn light: motes pulled upward toward a vertical seam that keeps opening
/// and closing.  The seam is the only thing in the game that reads as a hole
/// rather than a surface, so the eighth theme gets it and nothing else does.
unsafe fn weather_rift(time: f32) {
    let accent = room_accent(7);
    let open = 0.5 + 0.5 * (time * 0.7).sin();
    let seam_x = 402.0 + (time * 9.0).sin() * 14.0;
    let seam_w = 2.0 + open * 8.0;
    let seam_h = 140.0 + open * 200.0;
    let top = 250.0 - seam_h * 0.5;
    DrawRectangleGradientV(
        seam_x as i32,
        top as i32,
        seam_w as i32,
        seam_h as i32,
        tint(accent, 0),
        tint(accent, (22.0 + 40.0 * open) as u8),
    );
    // 裂口里错位的两段横线，像被撕开又没对齐的两层。
    for k in 0..5u32 {
        let seed = hash(k.wrapping_mul(4099).wrapping_add(11));
        let y = top + 24.0 + (seed % (seam_h as u32 - 40)) as f32;
        let shift = ((seed >> 8) % 14) as f32 - 7.0;
        DrawRectangle(
            (seam_x + shift) as i32,
            y as i32,
            (seam_w * 0.7) as i32,
            1,
            tint(
                Color {
                    r: 248,
                    g: 240,
                    b: 255,
                    a: 255,
                },
                90,
            ),
        );
    }
    // 碎光向上飘，靠近裂口时变白。
    for i in 0..44u32 {
        let seed = hash(i.wrapping_mul(2311).wrapping_add(53));
        let x = (seed % 3600) as f32 / 5.0;
        let speed = 24.0 + ((seed >> 9) % 40) as f32;
        let phase = ((seed >> 17) % 4096) as f32;
        let y = 460.0 - ((time * speed + phase) % 460.0);
        let near = 1.0 - ((x - seam_x).abs() / 90.0).clamp(0.0, 1.0);
        let color = if near > 0.55 {
            Color {
                r: 246,
                g: 238,
                b: 255,
                a: 255,
            }
        } else {
            accent
        };
        DrawRectangle(
            x as i32,
            y as i32,
            1 + (near * 2.0) as i32,
            3 + (near * 3.0) as i32,
            tint(color, (40.0 + 170.0 * near) as u8),
        );
    }
}
