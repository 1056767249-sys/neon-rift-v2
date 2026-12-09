//! The exit of a room, dressed in that room's own architecture.
//!
//! The gate used to be one hatch cut into the right wall for every room.
//! Now each place has its own way out: a rolling shutter under a neon sign
//! in the street, a crystal fissure in the lattice, a blast iris in the
//! foundry, a tomb arch in the graveyard, a container door in the harbour,
//! a data vortex in the corridor and a turnstile on the abandoned platform.
//!
//! The opening keeps the same place on the wall in every room, so the
//! route stays readable, but the way it looks tells you where you are.

use crate::game::{gate_rect, Rect};
use crate::platforms::Material;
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
    ring as DrawRing,
    triangle as DrawTriangle,
};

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

unsafe fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color) {
    DrawTriangle(
        Vector2 { x: a.0, y: a.1 },
        Vector2 { x: b.0, y: b.1 },
        Vector2 { x: c.0, y: c.1 },
        color,
    );
}

/// The lit opening behind the door.  Every format ends in the same glow, so
/// an open gate always reads as "go".
unsafe fn opening(x: f32, y: f32, w: f32, h: f32, accent: Color, time: f32) {
    let pulse = 0.5 + 0.5 * (time * 2.4).sin();
    DrawRectangleGradientV(
        x as i32,
        y as i32,
        w as i32,
        h as i32,
        tint(accent, (40.0 + 30.0 * pulse) as u8),
        tint(accent, 0),
    );
    // 往门里飘的光带
    let drift = ((time * 34.0) as i32 % (w.max(4.0) as i32)) as f32;
    fill(x + drift.min(w - 3.0), y, 3.0, h, tint(accent, 60));
}

/// The frame the door sits in, shared by every format.
unsafe fn jamb(x: f32, y: f32, h: f32, color: Color) {
    fill(x - 10.0, y - 16.0, 10.0, h + 16.0, tint(color, 235));
    fill(x - 10.0, y - 16.0, 10.0, 2.0, tint(color, 255));
    fill(x - 3.0, y - 16.0, 3.0, h + 16.0, tint(color, 190));
}

/// Draw the exit of a room.
pub unsafe fn draw_portal(material: Material, open: bool, time: f32, accent: Color) {
    let g: Rect = gate_rect();
    draw_portal_at(g.x, g.y, g.w, g.h, material, open, time, accent);
}

/// 同一扇门画在别处：左右两头的门都用它，只是 x 不同。
pub unsafe fn draw_portal_at(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    material: Material,
    open: bool,
    time: f32,
    accent: Color,
) {
    match material {
        Material::NeonSteel => street_shutter(x, y, w, h, open, time, accent),
        Material::Crystal => crystal_fissure(x, y, w, h, open, time, accent),
        Material::Slag => furnace_iris(x, y, w, h, open, time, accent),
        Material::Bone => tomb_arch(x, y, w, h, open, time, accent),
        Material::RustedSteel => container_door(x, y, w, h, open, time, accent),
        Material::Data => data_vortex(x, y, w, h, open, time, accent),
        Material::Concrete => platform_turnstile(x, y, w, h, open, time, accent),
        Material::Rift => rift_tear(x, y, w, h, open, time, accent),
    }
}

/// 裂隙外围：这面墙上没有门，只有一道竖着的口子。关着时几乎合拢，开着
/// 时张开一人多高，边缘的碎屑往外飘。
unsafe fn rift_tear(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let dark = Color {
        r: 0x14,
        g: 0x0e,
        b: 0x22,
        a: 255,
    };
    let cx = x + w * 0.5;
    let seam = if open {
        w * (0.46 + 0.06 * (time * 1.7).sin())
    } else {
        w * 0.10
    };
    // 口子本身
    fill(cx - seam * 0.5, y, seam, h, tint(dark, 250));
    // 两边的断边：上宽下窄，像被撕开的
    for k in 0..6 {
        let drop = y + 8.0 + k as f32 * (h - 16.0) / 5.0;
        let notch = 2.0 + ((k * 7) % 5) as f32;
        fill(cx - seam * 0.5 - notch, drop, notch, 2.0, tint(dark, 220));
        fill(cx + seam * 0.5, drop + 3.0, notch, 2.0, tint(dark, 220));
    }
    if open {
        fill(cx - seam * 0.5, y, seam, h, tint(accent, 34));
        opening(cx - seam * 0.5, y, seam, h, accent, time);
    } else {
        // 合拢时只剩一条亮线，告诉人这里能开。
        fill(cx - 1.0, y + 6.0, 2.0, h - 12.0, tint(accent, 90));
    }
}

/// 霓虹街道：招牌下的卷帘门，开启时卷起一半。
unsafe fn street_shutter(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let steel = Color {
        r: 0x3a,
        g: 0x44,
        b: 0x58,
        a: 255,
    };
    let dark = Color {
        r: 0x16,
        g: 0x1c,
        b: 0x28,
        a: 255,
    };
    jamb(x, y, h, steel);
    // 招牌灯箱
    fill(x - 10.0, y - 30.0, w + 10.0, 14.0, tint(dark, 245));
    outline(x - 10.0, y - 30.0, w + 10.0, 14.0, tint(accent, 190));
    fill(x - 7.0, y - 27.0, 6.0, 8.0, tint(accent, 220));
    fill(x + 3.0, y - 27.0, 6.0, 8.0, tint(accent, 220));
    // 招牌的闪烁
    if (time * 3.0).sin() > 0.55 {
        fill(x - 7.0, y - 27.0, w + 4.0, 8.0, tint(accent, 40));
    }

    if open {
        opening(x, y, w, h, accent, time);
    } else {
        fill(x, y, w, h, tint(dark, 250));
    }
    // 卷帘：关闭时落满，开启时卷到顶上半截
    let drop = if open { h * 0.28 } else { h };
    let mut sy = y;
    while sy < y + drop {
        fill(x, sy, w, 4.0, tint(steel, 235));
        fill(x, sy + 4.0, w, 1.0, tint(dark, 220));
        sy += 5.0;
    }
    // 卷筒
    fill(x, y - 6.0, w, 6.0, tint(steel, 245));
    fill(x, y - 6.0, w, 1.0, tint(accent, 150));
}

/// 崩塌晶格：一道竖直的晶缝，开启时裂缝张开。
unsafe fn crystal_fissure(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let crystal = Color {
        r: 0x2f,
        g: 0x5a,
        b: 0x50,
        a: 255,
    };
    let pale = Color {
        r: 0xc8,
        g: 0xf4,
        b: 0xdc,
        a: 255,
    };
    jamb(x, y, h, crystal);
    // 裂缝后面的深色腔体，让晶柱站在"墙里"而不是浮在黑底上
    fill(x, y, w, h, tint(Color { r: 0x07, g: 0x14, b: 0x12, a: 255 }, 245));
    if open {
        opening(x, y, w, h, accent, time);
    }
    // 裂缝两侧的晶柱，张开的幅度取决于开关状态
    let spread = if open { 5.0 } else { 0.0 };
    let mut k = 0;
    while k < 6 {
        let t = k as f32 / 5.0;
        let cy = y + t * (h - 8.0);
        let len = 9.0 + ((k * 37) % 11) as f32;
        let wobble = ((time * 0.9 + k as f32).sin() * 1.5) as f32;
        // 左半边
        tri(
            (x + spread + wobble, cy),
            (x + spread + wobble + len, cy + 3.0),
            (x + spread + wobble + 3.0, cy + len),
            tint(crystal, 250),
        );
        tri(
            (x + spread + wobble, cy),
            (x + spread + wobble + 3.0, cy + len),
            (x + spread + wobble + len * 0.5, cy + 5.0),
            tint(pale, 170),
        );
        // 右半边
        let rx = x + w - spread - wobble;
        tri(
            (rx, cy + 4.0),
            (rx - len, cy + 7.0),
            (rx - 3.0, cy + len + 4.0),
            tint(crystal, 250),
        );
        tri(
            (rx, cy + 4.0),
            (rx - 3.0, cy + len + 4.0),
            (rx - len * 0.5, cy + 9.0),
            tint(pale, 130),
        );
        k += 1;
    }
    // 缝里的光
    fill(x + w * 0.5 - 1.0, y, 2.0, h, tint(pale, if open { 200 } else { 60 }));
}

/// 熔核圣坛：圆形虹膜闸门，开启时收成环。
unsafe fn furnace_iris(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let iron = Color {
        r: 0x4c,
        g: 0x33,
        b: 0x2c,
        a: 255,
    };
    let rust = Color {
        r: 0xa8,
        g: 0x58,
        b: 0x30,
        a: 255,
    };
    let rust_dark = Color {
        r: 0x76,
        g: 0x3c,
        b: 0x22,
        a: 255,
    };
    let hot = Color {
        r: 0xff,
        g: 0x9a,
        b: 0x4a,
        a: 255,
    };
    jamb(x, y, h, iron);
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    // 炉膛腔体：虹膜站在暗腔里，不会和橙色的背景糊成一块
    fill(x, y, w, h, tint(Color { r: 0x14, g: 0x08, b: 0x06, a: 255 }, 245));
    if open {
        opening(x, y, w, h, accent, time);
        // 炉膛的余火
        for k in 0..5 {
            let fx = cx - 9.0 + k as f32 * 4.5;
            let fh = 8.0 + ((time * 5.0 + k as f32 * 1.7).sin() * 0.5 + 0.5) * 12.0;
            fill(fx, y + h - fh, 3.0, fh, tint(accent, 150));
        }
    }
    // 虹膜叶片：六片扇叶拼成的圆闸
    let radius = (w.min(h) * 0.5 - 3.0).max(6.0);
    let inner = if open { radius * 0.42 } else { 0.0 };
    DrawCircle(cx as i32, cy as i32, radius, tint(rust_dark, 245));
    let mut k = 0;
    while k < 6 {
        let a0 = k as f32 * 60.0 + 3.0;
        let a1 = (k + 1) as f32 * 60.0 - 3.0;
        let r0 = a0.to_radians();
        let r1 = a1.to_radians();
        let in0 = (cx + r0.cos() * inner, cy + r0.sin() * inner);
        let in1 = (cx + r1.cos() * inner, cy + r1.sin() * inner);
        let out0 = (cx + r0.cos() * radius, cy + r0.sin() * radius);
        let out1 = (cx + r1.cos() * radius, cy + r1.sin() * radius);
        let blade = if k % 2 == 0 { rust } else { rust_dark };
        tri(in0, in1, out1, tint(blade, 248));
        tri(in0, out1, out0, tint(blade, 248));
        // 叶片的灼热外沿
        line(out0.0, out0.1, out1.0, out1.1, tint(hot, 185));
        // 叶片之间的缝，让六片分得开
        line(in0.0, in0.1, out0.0, out0.1, tint(Color { r: 0x1c, g: 0x0e, b: 0x08, a: 255 }, 225));
        k += 1;
    }
    // 外圈：烧红的铁环
    DrawRing(
        Vector2 { x: cx, y: cy },
        radius,
        radius + 2.5,
        0.0,
        360.0,
        32,
        tint(hot, 205),
    );
    // 外圈铆钉
    for k in 0..8 {
        let a = k as f32 * 45.0f32.to_radians();
        let px = cx + a.cos() * (radius + 5.5);
        let py = cy + a.sin() * (radius + 5.5);
        DrawCircle(px as i32, py as i32, 1.5, tint(hot, 225));
    }
    // 中心轮毂
    DrawCircle(
        cx as i32,
        cy as i32,
        (inner * 0.85 + 3.0).max(3.0),
        tint(iron, 250),
    );
    DrawCircle(cx as i32, cy as i32, 1.5, tint(hot, 235));
}

/// 静谧墓园：石拱墓门，开口处浮着一点冷光。
unsafe fn tomb_arch(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let stone = Color {
        r: 0x4a,
        g: 0x48,
        b: 0x5c,
        a: 255,
    };
    let stone_lit = Color {
        r: 0x6e,
        g: 0x6c,
        b: 0x84,
        a: 255,
    };
    let moss = Color {
        r: 0x6a,
        g: 0x8c,
        b: 0x60,
        a: 255,
    };
    jamb(x, y, h, stone);
    if open {
        opening(x, y, w, h, accent, time);
    } else {
        fill(x, y, w, h, tint(Color { r: 0x10, g: 0x10, b: 0x1a, a: 255 }, 250));
        // 封口的石板：砌成一层层的石块，而不是一块灰板
        let mut row = 0;
        let mut ry = y + 4.0;
        while ry < y + h {
            let rh = 9.0f32.min(y + h - ry);
            let mut bx = x;
            let mut k = 0;
            while bx < x + w {
                let bw = 11.0f32.min(x + w - bx);
                fill(bx, ry, bw - 1.0, rh - 1.0, stone);
                fill(bx, ry, bw - 1.0, 1.0, stone_lit);
                // 错缝
                bx += if row % 2 == 0 { 12.0 } else { 22.0 };
                k += 1;
                if k > 6 {
                    break;
                }
            }
            ry += 10.0;
            row += 1;
        }
        // 封石上的苔痕
        fill(x + 2.0, y + h * 0.42, 9.0, 2.0, tint(moss, 170));
        fill(x + w - 12.0, y + h * 0.62, 8.0, 2.0, tint(moss, 140));
    }
    // 拱顶：一圈往中间收的石块，中间是拱心石
    let mut k = 0;
    while k < 5 {
        let inset = k as f32 * 3.0;
        let by = y - 10.0 + k as f32 * 3.0;
        let bw = w + 10.0 - inset * 2.0;
        fill(x - 5.0 + inset, by, bw, 3.0, stone);
        fill(x - 5.0 + inset, by, bw, 1.0, stone_lit);
        k += 1;
    }
    // 拱心石
    fill(x + w * 0.5 - 4.0, y - 13.0, 8.0, 5.0, stone_lit);
    fill(x + w * 0.5 - 4.0, y - 13.0, 8.0, 1.0, tint(moss, 120));
    // 悬着的符文
    let rune_y = y + h * 0.5 + (time * 12.0).sin() * 3.0;
    if open {
        DrawEllipse(
            (x + w * 0.5) as i32,
            rune_y as i32,
            7.0,
            9.0,
            tint(accent, 90),
        );
        DrawCircle((x + w * 0.5) as i32, rune_y as i32, 2.0, tint(accent, 220));
    } else {
        fill(x + w * 0.5 - 2.0, rune_y, 4.0, 1.0, tint(accent, 120));
    }
}

/// 雷暴港区：带波纹的集装箱闸门，开启时整扇上提。
unsafe fn container_door(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let steel = Color {
        r: 0x3d,
        g: 0x46,
        b: 0x52,
        a: 255,
    };
    let rust = Color {
        r: 0xb0,
        g: 0x6a,
        b: 0x38,
        a: 255,
    };
    jamb(x, y, h, steel);
    if open {
        opening(x, y, w, h, accent, time);
    } else {
        fill(x, y, w, h, tint(Color { r: 0x0c, g: 0x10, b: 0x16, a: 255 }, 250));
    }
    // 提上去的门板
    let lift = if open { h * 0.62 } else { 0.0 };
    let door_y = y - lift;
    fill(x, door_y, w, h, tint(steel, 245));
    // 波纹
    let mut k = 0;
    while k < 10 {
        let dx = x + 3.0 + k as f32 * 5.0;
        fill(dx, door_y + 2.0, 2.0, h - 4.0, tint(Color { r: 0x4c, g: 0x57, b: 0x66, a: 255 }, 200));
        k += 1;
    }
    // 底部的警示条
    fill(x, door_y + h - 5.0, w, 4.0, tint(rust, 220));
    // 门闩
    fill(x + 4.0, door_y + h * 0.4, w - 8.0, 3.0, tint(rust, 200));
    // 吊装门顶的轮组
    fill(x, y - 12.0, w, 6.0, tint(steel, 245));
    DrawCircle((x + 6.0) as i32, (y - 9.0) as i32, 3.0, tint(rust, 220));
    DrawCircle((x + w - 6.0) as i32, (y - 9.0) as i32, 3.0, tint(rust, 220));
    // 雨丝扫过门前的反光
    let glint = ((time * 1.3).sin() * 0.5 + 0.5) as f32;
    fill(x + w * 0.3, door_y + 4.0, 3.0, h * 0.5, tint(accent, (20.0 + 40.0 * glint) as u8));
}

/// 漩涡回廊：旋转的数据漩涡。
unsafe fn data_vortex(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let frame = Color {
        r: 0x3a,
        g: 0x2c,
        b: 0x52,
        a: 255,
    };
    jamb(x, y, h, frame);
    // 漩涡后面的深腔，弧线才有地方显形
    fill(x, y, w, h, tint(Color { r: 0x08, g: 0x06, b: 0x14, a: 255 }, 250));
    if open {
        opening(x, y, w, h, accent, time);
    } else {
        // 封住的数据板：深色板上一排排待机的指示灯
        let mut row = 0;
        let mut ry = y + 3.0;
        while ry < y + h - 2.0 {
            let mut bx = x + 2.0;
            while bx < x + w - 2.0 {
                let blink = ((time * 2.6 + row as f32 * 0.7 + bx * 0.31).sin() * 0.5 + 0.5) as f32;
                fill(
                    bx,
                    ry,
                    2.0,
                    1.0,
                    tint(accent, (45.0 + 70.0 * blink) as u8),
                );
                bx += 3.0;
            }
            ry += 4.0;
            row += 1;
        }
    }
    // 一圈圈往里收的旋转弧
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let mut k = 0;
    while k < 5 {
        let r = 6.0 + k as f32 * 6.0;
        let a0 = (time * 90.0 + k as f32 * 72.0) % 360.0;
        for s in 0..3 {
            let start = a0 + s as f32 * 120.0;
            let end = start + 34.0;
            let steps = 6;
            let mut i = 0;
            while i < steps {
                let t0 = start + (end - start) * i as f32 / steps as f32;
                let t1 = start + (end - start) * (i + 1) as f32 / steps as f32;
                let r0 = t0.to_radians();
                let r1 = t1.to_radians();
                line(
                    cx + r0.cos() * r,
                    cy + r0.sin() * r * 1.5,
                    cx + r1.cos() * r,
                    cy + r1.sin() * r * 1.5,
                    tint(accent, (200.0 - k as f32 * 24.0) as u8),
                );
                i += 1;
            }
        }
        k += 1;
    }
    // 同心轨道，让漩涡有层次
    let mut ring = 1;
    while ring < 5 {
        let r = 6.0 + ring as f32 * 6.0;
        DrawEllipse(
            cx as i32,
            cy as i32,
            r,
            r * 1.5,
            tint(accent, 45),
        );
        ring += 1;
    }
    // 中心核
    DrawEllipse(cx as i32, cy as i32, 4.0, 6.0, tint(accent, if open { 235 } else { 150 }));
    DrawCircle(cx as i32, cy as i32, 1.5, Color { r: 255, g: 255, b: 255, a: 230 });
}

/// 废弃站台：老式闸机，开启动杆转开。
unsafe fn platform_turnstile(x: f32, y: f32, w: f32, h: f32, open: bool, time: f32, accent: Color) {
    let steel = Color {
        r: 0x46,
        g: 0x44,
        b: 0x40,
        a: 255,
    };
    let paint = Color {
        r: 0xff,
        g: 0xc4,
        b: 0x5c,
        a: 255,
    };
    jamb(x, y, h, steel);
    if open {
        opening(x, y, w, h, accent, time);
    } else {
        fill(x, y, w, h, tint(Color { r: 0x10, g: 0x10, b: 0x0e, a: 255 }, 250));
    }
    // 闸机柱
    fill(x + 2.0, y + 6.0, 10.0, h - 6.0, tint(steel, 245));
    fill(x + 2.0, y + 6.0, 10.0, 2.0, tint(paint, 200));
    // 三根转杆
    let swing = if open { 1.15 } else { 0.0 };
    let arm_color = Color {
        r: 0x9a,
        g: 0x97,
        b: 0x8c,
        a: 255,
    };
    let base = (x + 13.0, y + h * 0.42);
    for k in 0..3 {
        let a = swing + k as f32 * std::f32::consts::TAU / 3.0;
        let len = 15.0;
        let tip = (base.0 + a.cos() * len, base.1 + a.sin() * len * 0.6);
        line(base.0, base.1, tip.0, tip.1, tint(arm_color, 245));
        line(base.0, base.1 + 1.0, tip.0, tip.1 + 1.0, tint(steel, 245));
        // 杆头的胶套
        DrawCircle(tip.0 as i32, tip.1 as i32, 2.0, tint(paint, 220));
    }
    DrawCircle(base.0 as i32, base.1 as i32, 3.0, tint(paint, 235));
    DrawCircle(base.0 as i32, base.1 as i32, 1.2, tint(steel, 255));
    // 读卡器
    fill(x + w - 12.0, y + h - 28.0, 10.0, 14.0, tint(steel, 245));
    let blink = ((time * 2.0).sin() * 0.5 + 0.5) as f32;
    fill(
        x + w - 10.0,
        y + h - 25.0,
        6.0,
        5.0,
        tint(if open { paint } else { accent }, (120.0 + 120.0 * blink) as u8),
    );
    // 站牌
    fill(x - 10.0, y - 24.0, w + 10.0, 12.0, tint(steel, 240));
    outline(x - 10.0, y - 24.0, w + 10.0, 12.0, tint(paint, 170));
    fill(x - 4.0, y - 20.0, 12.0, 4.0, tint(paint, 200));
}

/// A short strip of wall so the door reads as part of the room and not as a
/// sticker on the edge of the screen.
pub unsafe fn draw_portal_frame(material: Material, _open: bool, _time: f32) {
    let g = gate_rect();
    draw_portal_frame_at(g.x, g.y, g.w, g.h, material);
}

/// 门框画在别处，用于左门。
pub unsafe fn draw_portal_frame_at(x: f32, y: f32, w: f32, h: f32, material: Material) {
    let g = Rect { x, y, w, h };
    let color = match material {
        Material::NeonSteel => Color {
            r: 0x2b,
            g: 0x33,
            b: 0x46,
            a: 255,
        },
        Material::Crystal => Color {
            r: 0x1f,
            g: 0x3c,
            b: 0x37,
            a: 255,
        },
        Material::Slag => Color {
            r: 0x2c,
            g: 0x1a,
            b: 0x16,
            a: 255,
        },
        Material::Bone => Color {
            r: 0x2b,
            g: 0x29,
            b: 0x36,
            a: 255,
        },
        Material::RustedSteel => Color {
            r: 0x2b,
            g: 0x30,
            b: 0x3b,
            a: 255,
        },
        Material::Data => Color {
            r: 0x26,
            g: 0x1b,
            b: 0x36,
            a: 255,
        },
        Material::Concrete => Color {
            r: 0x34,
            g: 0x33,
            b: 0x30,
            a: 255,
        },
        Material::Rift => Color {
            r: 0x22,
            g: 0x18,
            b: 0x34,
            a: 255,
        },
    };
    // 墙面暗带，把门框从背景里托出来
    let band_x = if x < 8.0 { 0.0 } else { x - 8.0 };
    fill(band_x, g.y - 34.0, w + 16.0, g.h + 34.0, tint(color, 110));
}
