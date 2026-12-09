//! Platform and floor skins, one set per painted room.
//!
//! Every room in the rift is a different place, so its platforms are built
//! from different things: the neon street is steel decking, the collapsed
//! lattice hangs on crystal, the foundry cools into slag.  A platform
//! therefore carries two independent traits:
//!
//!   * a *material*, fixed by the room, which decides the palette and the
//!     surface treatment, and
//!   * a *shape*, rolled at random while the room loads, which decides the
//!     silhouette - a slab, a grate, a crate stack, a hanging ring.
//!
//! The material keeps a platform from looking like it belongs to another
//! room; the random shape keeps two runs of the same room from looking
//! identical.  The standing surface always spans the whole collision rect
//! and always sits on its top edge, so what you can see is what you can
//! stand on.

use crate::game::{Rect, SCREEN_H, WORLD_W};
use raylib_sys::{
    Color,
    Vector2,
};
use crate::paint::{
    circle as DrawCircle,
    ellipse as DrawEllipse,
    line as DrawLine,
    rectangle as DrawRectangle,
    rectangle_gradient_v as DrawRectangleGradientV,
    rectangle_lines as DrawRectangleLines,
    triangle as DrawTriangle,
};

/// What a platform is made of.  One per painted room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    /// 霓虹街道：喷漆钢板与广告灯箱。
    NeonSteel,
    /// 崩塌晶格：碎裂的晶体结构。
    Crystal,
    /// 熔核圣坛：冷却中的熔渣岩。
    Slag,
    /// 静谧墓园：白骨石材与苔痕。
    Bone,
    /// 雷暴港区：锈蚀铁皮与货柜。
    RustedSteel,
    /// 漩涡回廊：数据板与光缆。
    Data,
    /// 废弃站台：开裂的混凝土。
    Concrete,
    /// 裂隙外围：板面本身就是一道没缝上的口子。
    Rift,
}

impl Material {
    /// The material of the n-th painted room.  The eighth theme (裂隙外围)
    /// stands on the same data slabs as the sixth — it is the core's own shore,
    /// so the floor there is already made of the stuff the rift is built from.
    pub fn of_room(room: usize) -> Self {
        match room % 8 {
            0 => Material::NeonSteel,
            1 => Material::Crystal,
            2 => Material::Slag,
            3 => Material::Bone,
            4 => Material::RustedSteel,
            5 => Material::Data,
            6 => Material::Concrete,
            _ => Material::Rift,
        }
    }

    /// The shapes this material is built in.  A room rolls one of them for
    /// every platform, so the same room never looks the same twice.
    pub fn shapes(self) -> &'static [Shape] {
        match self {
            Material::NeonSteel => &[Shape::Slab, Shape::Crate, Shape::Grate],
            Material::Crystal => &[Shape::Ring, Shape::Pillar, Shape::Slab],
            Material::Slag => &[Shape::Slab, Shape::Grate, Shape::Pillar],
            Material::Bone => &[Shape::Slab, Shape::Crate, Shape::Plank],
            Material::RustedSteel => &[Shape::Crate, Shape::Grate, Shape::Rail],
            Material::Data => &[Shape::Slab, Shape::Ring, Shape::Pillar],
            Material::Concrete => &[Shape::Slab, Shape::Pillar, Shape::Plank],
            Material::Rift => &[Shape::Slab, Shape::Ring, Shape::Pillar],
        }
    }
}

/// The silhouette of one platform.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// 整块板：最省事的一块平台。
    Slab,
    /// 格栅：横条之间留空，能看到后面的画。
    Grate,
    /// 货箱：台面下堆着带角件的箱子。
    Crate,
    /// 立柱：窄台面架在柱子上。
    Pillar,
    /// 能量环：薄台面悬在一圈光环上。
    Ring,
    /// 轨道：枕木与两条钢轨。
    Rail,
    /// 木板：几块拼起来的旧板。
    Plank,
}

/// How one platform is dressed.  The seed makes the small details - rivet
/// positions, crack angles, the number of hanging shards - differ from
/// platform to platform.
#[derive(Clone, Copy, Debug)]
pub struct PlatformSkin {
    pub material: Material,
    pub shape: Shape,
    pub seed: u32,
}

struct Palette {
    /// Main body colour.
    body: Color,
    /// Recessed and shadowed parts.
    shade: Color,
    /// The lit top surface.
    top: Color,
    /// The room's signature light.
    glow: Color,
    /// A second, contrasting detail colour.
    detail: Color,
}

fn palette(material: Material) -> Palette {
    match material {
        Material::NeonSteel => Palette {
            body: Color {
                r: 0x3c,
                g: 0x47,
                b: 0x5e,
                a: 255,
            },
            shade: Color {
                r: 0x1c,
                g: 0x23,
                b: 0x33,
                a: 255,
            },
            top: Color {
                r: 0x76,
                g: 0x8b,
                b: 0xb4,
                a: 255,
            },
            glow: Color {
                r: 0x36,
                g: 0xd8,
                b: 0xff,
                a: 255,
            },
            detail: Color {
                r: 0xd9,
                g: 0x3b,
                b: 0xff,
                a: 255,
            },
        },
        Material::Crystal => Palette {
            body: Color {
                r: 0x2b,
                g: 0x55,
                b: 0x4c,
                a: 255,
            },
            shade: Color {
                r: 0x12,
                g: 0x29,
                b: 0x26,
                a: 255,
            },
            top: Color {
                r: 0x8c,
                g: 0xea,
                b: 0xc4,
                a: 255,
            },
            glow: Color {
                r: 0x5c,
                g: 0xff,
                b: 0x9c,
                a: 255,
            },
            detail: Color {
                r: 0xd8,
                g: 0xff,
                b: 0xe4,
                a: 255,
            },
        },
        Material::Slag => Palette {
            body: Color {
                r: 0x3e,
                g: 0x24,
                b: 0x1e,
                a: 255,
            },
            shade: Color {
                r: 0x1e,
                g: 0x11,
                b: 0x0e,
                a: 255,
            },
            top: Color {
                r: 0x8e,
                g: 0x4d,
                b: 0x31,
                a: 255,
            },
            glow: Color {
                r: 0xff,
                g: 0x8a,
                b: 0x3c,
                a: 255,
            },
            detail: Color {
                r: 0xff,
                g: 0xd9,
                b: 0x8a,
                a: 255,
            },
        },
        Material::Bone => Palette {
            body: Color {
                r: 0x3d,
                g: 0x3a,
                b: 0x4c,
                a: 255,
            },
            shade: Color {
                r: 0x1e,
                g: 0x1d,
                b: 0x2b,
                a: 255,
            },
            top: Color {
                r: 0xa8,
                g: 0xad,
                b: 0xc8,
                a: 255,
            },
            glow: Color {
                r: 0xa8,
                g: 0x9c,
                b: 0xff,
                a: 255,
            },
            detail: Color {
                r: 0x6a,
                g: 0x8c,
                b: 0x60,
                a: 255,
            },
        },
        Material::RustedSteel => Palette {
            body: Color {
                r: 0x3c,
                g: 0x43,
                b: 0x51,
                a: 255,
            },
            shade: Color {
                r: 0x1d,
                g: 0x22,
                b: 0x2c,
                a: 255,
            },
            top: Color {
                r: 0x86,
                g: 0x91,
                b: 0xa4,
                a: 255,
            },
            glow: Color {
                r: 0x7c,
                g: 0xb4,
                b: 0xff,
                a: 255,
            },
            detail: Color {
                r: 0xb0,
                g: 0x6a,
                b: 0x38,
                a: 255,
            },
        },
        Material::Data => Palette {
            body: Color {
                r: 0x36,
                g: 0x27,
                b: 0x4c,
                a: 255,
            },
            shade: Color {
                r: 0x1a,
                g: 0x12,
                b: 0x28,
                a: 255,
            },
            top: Color {
                r: 0x86,
                g: 0x60,
                b: 0xac,
                a: 255,
            },
            glow: Color {
                r: 0xd8,
                g: 0x74,
                b: 0xff,
                a: 255,
            },
            detail: Color {
                r: 0x8c,
                g: 0xe6,
                b: 0xff,
                a: 255,
            },
        },
        Material::Rift => Palette {
            body: Color {
                r: 0x24,
                g: 0x1a,
                b: 0x38,
                a: 255,
            },
            shade: Color {
                r: 0x12,
                g: 0x0c,
                b: 0x20,
                a: 255,
            },
            top: Color {
                r: 0x6a,
                g: 0x58,
                b: 0xa0,
                a: 255,
            },
            glow: Color {
                r: 0xe8,
                g: 0xdc,
                b: 0xff,
                a: 255,
            },
            detail: Color {
                r: 0xa8,
                g: 0x92,
                b: 0xff,
                a: 255,
            },
        },
        Material::Concrete => Palette {
            body: Color {
                r: 0x48,
                g: 0x46,
                b: 0x42,
                a: 255,
            },
            shade: Color {
                r: 0x26,
                g: 0x25,
                b: 0x22,
                a: 255,
            },
            top: Color {
                r: 0xa4,
                g: 0x9f,
                b: 0x8e,
                a: 255,
            },
            glow: Color {
                r: 0xff,
                g: 0xc4,
                b: 0x5c,
                a: 255,
            },
            detail: Color {
                r: 0xd8,
                g: 0x3b,
                b: 0xff,
                a: 255,
            },
        },
    }
}

fn tint(c: Color, a: u8) -> Color {
    Color { a, ..c }
}

unsafe fn fill(x: f32, y: f32, w: f32, h: f32, c: Color) {
    DrawRectangle(x as i32, y as i32, w as i32, h as i32, c);
}

unsafe fn outline(x: f32, y: f32, w: f32, h: f32, c: Color) {
    DrawRectangleLines(x as i32, y as i32, w as i32, h as i32, c);
}

unsafe fn line(x1: f32, y1: f32, x2: f32, y2: f32, c: Color) {
    DrawLine(x1 as i32, y1 as i32, x2 as i32, y2 as i32, c);
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// One platform, drawn in the room's material and in its own shape.
pub unsafe fn draw_platform(skin: &PlatformSkin, rect: Rect, time: f32) {
    let p = palette(skin.material);
    match skin.shape {
        Shape::Slab => draw_slab(skin, rect, &p),
        Shape::Grate => draw_grate(skin, rect, &p),
        Shape::Crate => draw_crate(skin, rect, &p),
        Shape::Pillar => draw_pillar(skin, rect, &p),
        Shape::Ring => draw_ring(skin, rect, &p, time),
        Shape::Rail => draw_rail(skin, rect, &p),
        Shape::Plank => draw_plank(skin, rect, &p),
    }
    detail(skin, rect, &p, time);
}

/// 整块板：厚实的台面，下面一条暗边。
unsafe fn draw_slab(skin: &PlatformSkin, rect: Rect, p: &Palette) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    fill(x, y, w, h, p.body);
    fill(x, y, w, 2.0, p.top);
    fill(x, y + 2.0, w, 1.0, tint(p.shade, 170));
    fill(x, y + h - 2.0, w, 2.0, p.shade);
    fill(x, y, 1.0, h, p.shade);
    fill(x + w - 1.0, y, 1.0, h, p.shade);
    let _ = skin;
}

/// 格栅：横条之间留空，身后的画能透过来。
unsafe fn draw_grate(skin: &PlatformSkin, rect: Rect, p: &Palette) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    fill(x, y, w, 3.0, p.top);
    let mut sy = y + 4.0;
    while sy < y + h - 1.0 {
        fill(x + 2.0, sy, w - 4.0, 3.0, p.body);
        sy += 6.0;
    }
    fill(x, y, 2.0, h, p.shade);
    fill(x + w - 2.0, y, 2.0, h, p.shade);
    let _ = skin;
}

/// 货箱：台面下堆着带角件的箱子。
unsafe fn draw_crate(skin: &PlatformSkin, rect: Rect, p: &Palette) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);    fill(x, y, w, 4.0, p.top);
    fill(x, y + 4.0, w, 1.0, tint(p.shade, 190));
    let bx = x + 4.0;
    let bw = w - 8.0;
    let by = y + 5.0;
    let bh = (h - 5.0).max(6.0);
    fill(bx, by, bw, bh, p.body);
    outline(bx, by, bw, bh, p.shade);
    // 角件
    fill(bx, by, 4.0, 4.0, tint(p.detail, 190));
    fill(bx + bw - 4.0, by, 4.0, 4.0, tint(p.detail, 190));
    fill(bx, by + bh - 4.0, 4.0, 4.0, tint(p.detail, 190));
    fill(bx + bw - 4.0, by + bh - 4.0, 4.0, 4.0, tint(p.detail, 190));
    // 斜撑
    line(
        bx + 3.0,
        by + bh - 2.0,
        bx + bw - 3.0,
        by + 2.0,
        tint(p.shade, 220),
    );
    let _ = skin;
}

/// 立柱：窄台面架在一根柱子上。
unsafe fn draw_pillar(skin: &PlatformSkin, rect: Rect, p: &Palette) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    fill(x, y, w, 5.0, p.body);
    fill(x, y, w, 2.0, p.top);
    fill(x, y + 5.0, w, 1.0, tint(p.shade, 190));
    let cw = 18.0;
    let cx = x + (w - cw) * 0.5;
    let column_h = (h + 20.0).max(26.0);
    fill(cx, y + 6.0, cw, column_h, p.body);
    fill(cx, y + 6.0, 3.0, column_h, p.top);
    fill(cx + cw - 3.0, y + 6.0, 3.0, column_h, p.shade);
    // 柱头与柱础
    fill(cx - 3.0, y + 6.0, cw + 6.0, 4.0, p.shade);
    fill(cx - 2.0, y + 4.0 + column_h, cw + 4.0, 4.0, p.shade);
    let _ = skin;
}

/// 能量环：薄台面悬在一圈光环上。
unsafe fn draw_ring(skin: &PlatformSkin, rect: Rect, p: &Palette, time: f32) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    fill(x, y, w, 4.0, p.body);
    fill(x, y, w, 1.0, p.top);
    fill(x, y + 4.0, w, 1.0, tint(p.shade, 200));
    let cx = x + w * 0.5;
    let cy = y + h - 3.0;
    let rx = (w * 0.32).max(14.0);
    let ry = 6.0;
    DrawEllipse(cx as i32, cy as i32, rx, ry, tint(p.glow, 46));
    DrawEllipse(cx as i32, cy as i32, rx * 0.72, ry * 0.66, tint(p.glow, 80));
    // 环上跑的一颗亮点
    let angle = time * 1.6 + skin.seed as f32 * 0.017;
    let px = cx + angle.cos() * rx;
    let py = cy + angle.sin() * ry;
    DrawCircle(px as i32, py as i32, 2.0, tint(p.detail, 220));
}

/// 轨道：枕木与两条钢轨。
unsafe fn draw_rail(skin: &PlatformSkin, rect: Rect, p: &Palette) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    let mut sx = x + 2.0;
    while sx < x + w - 2.0 {
        fill(sx, y + 3.0, 6.0, 4.0, p.shade);
        sx += 11.0;
    }
    fill(x, y, w, 2.0, p.top);
    fill(x, y + h - 10.0, w, 2.0, p.top);
    fill(x, y + 2.0, w, 1.0, tint(p.body, 210));
    fill(x, y + h - 8.0, w, 1.0, tint(p.body, 210));
    let _ = skin;
}

/// 木板：几块拼起来的旧板。
unsafe fn draw_plank(skin: &PlatformSkin, rect: Rect, p: &Palette) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    let gap = 1.0;
    let pw = ((w - 2.0 * gap) / 3.0).max(8.0);
    let mut k = 0;
    while k < 3 {
        let px = x + k as f32 * (pw + gap);
        if px + pw > x + w {
            break;
        }
        let tone = if k % 2 == 0 { p.body } else { tint(p.body, 218) };
        fill(px, y, pw, h - 1.0, tone);
        // 钉子
        fill(px + 3.0, y + 3.0, 2.0, 2.0, tint(p.shade, 220));
        fill(px + pw - 5.0, y + 3.0, 2.0, 2.0, tint(p.shade, 220));
        k += 1;
    }
    fill(x, y, w, 2.0, tint(p.top, 190));
    let _ = skin;
}

/// The material's own marks: the part that makes a steel deck look like
/// steel and a crystal ledge look like crystal.
unsafe fn detail(skin: &PlatformSkin, rect: Rect, p: &Palette, time: f32) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    // Every platform keeps a lit rim on its top edge.  Without it a dark
    // slab disappears into a bright painting, and the player cannot tell
    // where the ground is.
    fill(x, y, w, 1.0, tint(p.glow, 150));
    match skin.material {
        Material::NeonSteel => {
            // 铆钉
            let mut rx = x + 6.0;
            while rx < x + w - 4.0 {
                fill(rx, y + 4.0, 2.0, 2.0, tint(p.top, 200));
                rx += 14.0;
            }
            // 台面下沿的霓虹灯管
            fill(x + 4.0, y + h - 1.0, w - 8.0, 1.0, tint(p.glow, 165));
        }
        Material::Crystal => {
            // 悬垂的晶簇
            let mut k = 0;
            while k < 4 {
                let cx = x + 9.0 + k as f32 * ((w - 18.0).max(6.0) / 3.0);
                let len = 4.0 + (hash(skin.seed.wrapping_add(k as u32)) % 6) as f32;
                fill(cx, y + h - 1.0, 3.0, len, tint(p.glow, 96));
                fill(cx, y + h - 1.0 + len, 2.0, 2.0, tint(p.detail, 210));
                k += 1;
            }
            // 台面上的一道折射光
            let sweep = ((time * 22.0) as i32 % (w.max(8.0) as i32)) as f32;
            fill(x + sweep.min(w - 3.0), y, 2.0, h - 2.0, tint(p.detail, 60));
        }
        Material::Slag => {
            // 裂缝里的余火
            let mut k = 0;
            while k < 3 {
                let cx = x + 10.0 + k as f32 * ((w - 20.0).max(6.0) / 2.0);
                let pulse = 0.5 + 0.5 * (time * 2.1 + k as f32).sin();
                fill(cx, y + 3.0, 3.0, h - 6.0, tint(p.glow, (110.0 + 130.0 * pulse) as u8));
                fill(cx + 1.0, y + 3.0, 1.0, h - 6.0, tint(p.detail, (140.0 + 110.0 * pulse) as u8));
                k += 1;
            }
            // 台面上一道熔渣的暖边
            fill(x + 2.0, y + 2.0, w - 4.0, 2.0, tint(p.glow, 70));
            // 滴落的熔渣
            fill(x + w * 0.5, y + h, 2.0, 3.0, tint(p.glow, 120));
        }
        Material::Bone => {
            // 苔痕
            let mut k = 0;
            while k < 5 {
                let seed = hash(skin.seed.wrapping_add(k as u32 * 17));
                let cx = x + 4.0 + (seed % 1000) as f32 / 1000.0 * (w - 8.0);
                fill(cx, y + h - 3.0, 3.0, 2.0, tint(p.detail, 150));
                k += 1;
            }
            // 一道旧刻痕
            line(
                x + w * 0.25,
                y + 2.0,
                x + w * 0.25 + 8.0,
                y + 2.0,
                tint(p.glow, 90),
            );
        }
        Material::RustedSteel => {
            // 锈迹垂流
            let mut k = 0;
            while k < 4 {
                let seed = hash(skin.seed.wrapping_add(k as u32 * 29));
                let cx = x + 4.0 + (seed % 1000) as f32 / 1000.0 * (w - 8.0);
                let len = 3.0 + ((seed >> 10) % 6) as f32;
                fill(cx, y + 2.0, 2.0, len, tint(p.detail, 130));
                k += 1;
            }
            // 右端的警示条
            fill(x + w - 10.0, y, 10.0, 3.0, tint(p.glow, 150));
        }
        Material::Data => {
            // 电路走线
            let mut k = 0;
            while k < 3 {
                let cx = x + 12.0 + k as f32 * ((w - 24.0).max(6.0) / 2.0);
                fill(cx, y + 2.0, 1.0, h - 5.0, tint(p.detail, 110));
                fill(cx - 1.0, y + 2.0, 3.0, 1.0, tint(p.detail, 110));
                k += 1;
            }
            // 跑动的数据点
            let run = ((time * 46.0) as i32 % w.max(4.0) as i32) as f32;
            fill(x + run.min(w - 2.0), y + 1.0, 2.0, 2.0, tint(p.glow, 200));
        }
        Material::Rift => {
            // 板面中间一条没缝上的口子，两端各留一撮浮空碎屑。
            let mid = x + w * 0.5;
            fill(mid - 1.0, y, 2.0, h, tint(p.glow, 190));
            let mut k = 0;
            while k < 3 {
                let seed = hash(skin.seed.wrapping_add(k as u32 * 37));
                let cx = x + 4.0 + (seed % 1000) as f32 / 1000.0 * (w - 8.0);
                fill(cx, y + 1.0, 1.0, 2.0, tint(p.detail, 160));
                k += 1;
            }
            fill(x + 2.0, y - 2.0, 1.0, 1.0, tint(p.glow, 150));
            fill(x + w - 3.0, y - 2.0, 1.0, 1.0, tint(p.glow, 150));
        }
        Material::Concrete => {
            // 骨料斑点
            let mut k = 0;
            while k < 7 {
                let seed = hash(skin.seed.wrapping_add(k as u32 * 41));
                let cx = x + 3.0 + (seed % 1000) as f32 / 1000.0 * (w - 6.0);
                let cy = y + 3.0 + ((seed >> 10) % 100) as f32 / 100.0 * (h - 6.0).max(1.0);
                fill(cx, cy, 2.0, 1.0, tint(p.top, 120));
                k += 1;
            }
            // 裂缝
            line(x + w * 0.6, y, x + w * 0.6 + 4.0, y + h, tint(p.shade, 200));
        }
    }
}

/// The floor of a room: a translucent band that lets the painted sheet read
/// through, plus the surface treatment of that room's material.
pub unsafe fn draw_floor(material: Material, y: f32, accent: Color, time: f32) {
    // 半透明暗带：让手绘背景透出，同时给角色一个立足面。
    DrawRectangleGradientV(
        0,
        y as i32,
        WORLD_W as i32,
        (SCREEN_H as f32 - y) as i32,
        Color {
            r: 0x06,
            g: 0x04,
            b: 0x0e,
            a: 88,
        },
        Color {
            r: 0x06,
            g: 0x04,
            b: 0x0e,
            a: 172,
        },
    );
    let p = palette(material);
    // 顶面霓虹边
    fill(0.0, y, WORLD_W as f32, 2.0, tint(accent, 200));
    fill(0.0, y + 2.0, WORLD_W as f32, 1.0, tint(p.detail, 110));

    match material {
        Material::NeonSteel => {
            // 稀疏的地面接缝
            let mut x = 0.0;
            while x < WORLD_W as f32 {
                fill(x, y + 4.0, 1.0, 16.0, tint(p.top, 70));
                x += 40.0;
            }
            // 湿地面的霓虹倒影
            let mut rx = 4.0;
            while rx < WORLD_W as f32 {
                fill(
                    rx,
                    y + 5.0,
                    22.0,
                    2.0,
                    tint(if (rx as i32 / 40) % 2 == 0 { p.detail } else { p.glow }, 26),
                );
                rx += 40.0;
            }
        }
        Material::Crystal => {
            // 地面裂口里透出的绿光
            let mut k = 0;
            while k < 6 {
                let seed = hash(0x51a1_u32.wrapping_add(k as u32));
                let cx = 20.0 + k as f32 * 100.0 + (seed % 24) as f32;
                let pulse = 0.5 + 0.5 * (time * 1.6 + k as f32 * 0.9).sin();
                line(cx, y + 6.0, cx + 9.0, y + 20.0, tint(p.glow, (40.0 + 70.0 * pulse) as u8));
                line(cx + 9.0, y + 20.0, cx + 15.0, y + 30.0, tint(p.glow, (30.0 + 55.0 * pulse) as u8));
                k += 1;
            }
        }
        Material::Slag => {
            // 冷却中的岩浆缝
            let mut k = 0;
            while k < 5 {
                let seed = hash(0x9e37_u32.wrapping_add(k as u32 * 7));
                let cx = 30.0 + k as f32 * 124.0 + (seed % 30) as f32;
                let pulse = 0.5 + 0.5 * (time * 1.1 + k as f32).sin();
                fill(cx, y + 5.0, 3.0, 34.0, tint(p.glow, (34.0 + 60.0 * pulse) as u8));
                k += 1;
            }
            // 冒出的热气
            fill(0.0, y - 6.0, WORLD_W as f32, 6.0, tint(p.glow, 26));
        }
        Material::Bone => {
            // 石板缝与苔痕
            let mut x = 0.0;
            while x < WORLD_W as f32 {
                fill(x, y + 4.0, 1.0, 14.0, tint(p.shade, 150));
                x += 64.0;
            }
            let mut k = 0;
            while k < 8 {
                let seed = hash(0x2f10_u32.wrapping_add(k as u32 * 13));
                let cx = (seed % 620) as f32;
                fill(cx, y + 2.0 + ((seed >> 9) % 10) as f32, 3.0, 2.0, tint(p.detail, 110));
                k += 1;
            }
        }
        Material::RustedSteel => {
            // 铁皮地板的拼接与积水
            let mut x = 0.0;
            while x < WORLD_W as f32 {
                fill(x, y + 4.0, 1.0, 22.0, tint(p.shade, 170));
                x += 48.0;
            }
            let mut k = 0;
            while k < 4 {
                let seed = hash(0x77c3_u32.wrapping_add(k as u32 * 5));
                let cx = (seed % 600) as f32;
                let pulse = 0.5 + 0.5 * (time * 1.3 + k as f32).sin();
                DrawEllipse(
                    (cx + 18.0) as i32,
                    (y + 16.0) as i32,
                    18.0,
                    4.0,
                    tint(p.glow, (18.0 + 24.0 * pulse) as u8),
                );
                k += 1;
            }
        }
        Material::Data => {
            // 地板上的光缆网格
            let mut x = 0.0;
            while x < WORLD_W as f32 {
                fill(x, y + 4.0, 1.0, 20.0, tint(p.detail, 60));
                x += 32.0;
            }
            // 一道扫过地面的光带
            let scan = y + 4.0 + ((time * 46.0) % 44.0);
            DrawRectangleGradientV(
                0,
                scan as i32,
                WORLD_W as i32,
                20,
                tint(p.glow, 34),
                tint(p.glow, 0),
            );
        }
        Material::Rift => {
            // 地板下透出来的裂隙光，几道竖脉随时间明灭。
            let mut k = 0;
            while k < 5 {
                let seed = hash(0x5e11_u32.wrapping_add(k as u32 * 61));
                let cx = (seed % 1280) as f32;
                let pulse = 0.5 + 0.5 * (time * 0.9 + k as f32 * 1.7).sin();
                fill(cx, y + 6.0, 2.0, 16.0, tint(p.glow, (24.0 + 46.0 * pulse) as u8));
                k += 1;
            }
        }
        Material::Concrete => {
            // 站台边缘的黄色警示带
            fill(0.0, y + 3.0, WORLD_W as f32, 2.0, tint(p.glow, 120));
            let mut x = 6.0;
            while x < WORLD_W as f32 {
                fill(x, y + 6.0, 6.0, 2.0, tint(p.detail, 110));
                x += 12.0;
            }
            // 混凝土的裂纹
            let mut k = 0;
            while k < 4 {
                let seed = hash(0x1d4b_u32.wrapping_add(k as u32 * 3));
                let cx = (seed % 600) as f32;
                line(cx, y + 4.0, cx + 7.0, y + 26.0, tint(p.shade, 150));
                k += 1;
            }
        }
    }
}

/// A triangle helper used by the portal shapes.
#[allow(dead_code)]
pub unsafe fn tri(
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
    color: Color,
) {
    DrawTriangle(
        Vector2 { x: a.0, y: a.1 },
        Vector2 { x: b.0, y: b.1 },
        Vector2 { x: c.0, y: c.1 },
        color,
    );
}
