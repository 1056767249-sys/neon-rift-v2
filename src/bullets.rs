//! Projectile rendering.
//!
//! Every gun in the pack owns one silhouette.  The player can hold thirty-six
//! of them, and the shape of the shot is what tells you which one is in your
//! hands - two guns that differ only in numbers would be unreadable in a
//! fight full of bullets.
//!
//! The style tag on a bullet is the weapon's index, so the table below and
//! `game::WeaponKind` have to stay in the same order.  Hostile shots use one
//! shared look so they are never mistaken for loot fire.

use crate::game::Bullet;
use crate::palette::{
    tint, BOSS, CYAN, GREEN, MAGENTA, ORANGE, RED, TEXT, YELLOW,
};
use raylib_sys::{
    Color,
    Vector2,
};
use crate::paint::{
    circle as DrawCircle,
    line_ex as DrawLineEx,
    poly as DrawPoly,
    rectangle as DrawRectangle,
    ring as DrawRing,
    triangle as DrawTriangle,
};

unsafe fn fill_rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    DrawRectangle(x as i32, y as i32, w as i32, h as i32, c);
}

unsafe fn fill_circle(x: f32, y: f32, radius: f32, c: Color) {
    DrawCircle(x as i32, y as i32, radius, c);
}

unsafe fn line(x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, c: Color) {
    DrawLineEx(
        Vector2 { x: x1, y: y1 },
        Vector2 { x: x2, y: y2 },
        thickness,
        c,
    );
}

/// Draw one projectile.
pub unsafe fn draw_bullet(b: &Bullet, time: f32) {
    if !b.active {
        return;
    }
    let speed = (b.vx * b.vx + b.vy * b.vy).sqrt().max(1.0);
    let ux = b.vx / speed;
    let uy = b.vy / speed;
    let ang = uy.atan2(ux).to_degrees();
    let c = Vector2 { x: b.x, y: b.y };
    // The normal of the flight direction, used to fan shapes sideways.
    let nx = -uy;
    let ny = ux;

    // Shared tail: a short gradient streak behind the head.
    let tail = |reach: f32, col: Color, alpha: u8| {
        line(
            b.x - ux * reach,
            b.y - uy * reach,
            b.x,
            b.y,
            2.0,
            tint(col, alpha),
        );
    };

    match b.style {
        // 0 · 脉冲手枪: a four-sided energy cap.
        0 => {
            tail(13.0, CYAN, 80);
            DrawPoly(c, 4, 4.6, ang, tint(CYAN, 225));
            DrawPoly(c, 4, 2.1, ang, TEXT);
        }
        // 1 · 霓虹霰弹: a coarse pellet with a dotted trail.
        1 => {
            for i in 1..=3 {
                let t = i as f32 * 0.020;
                fill_rect(
                    b.x - b.vx * t - 1.5,
                    b.y - b.vy * t - 1.5,
                    3.0,
                    3.0,
                    tint(GREEN, 120_u8.saturating_sub(i as u8 * 28)),
                );
            }
            fill_rect(b.x - 3.0, b.y - 3.0, 6.0, 6.0, tint(GREEN, 225));
            fill_rect(b.x - 1.5, b.y - 1.5, 3.0, 3.0, TEXT);
        }
        // 2 · 穿甲长枪: a needle of light.
        2 => {
            tail(26.0, YELLOW, 60);
            line(
                b.x - ux * 14.0,
                b.y - uy * 14.0,
                b.x + ux * 4.0,
                b.y + uy * 4.0,
                2.0,
                tint(YELLOW, 210),
            );
            fill_circle(b.x, b.y, 1.9, TEXT);
        }
        // 3 · 三联重炮: a heavy shell inside a shock ring.
        3 => {
            tail(14.0, ORANGE, 70);
            fill_circle(b.x, b.y, 6.8, tint(ORANGE, 62));
            fill_circle(b.x, b.y, 4.4, tint(ORANGE, 215));
            fill_circle(b.x, b.y, 2.0, TEXT);
        }
        // 4 · 紫电风暴: a spark with a forked trail.
        4 => {
            let mut px = b.x - ux * 20.0;
            let mut py = b.y - uy * 20.0;
            for i in 0..3 {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 } * 3.6;
                let t = (i as f32 + 1.0) / 3.0;
                let qx = b.x - ux * 20.0 * (1.0 - t) + nx * side;
                let qy = b.y - uy * 20.0 * (1.0 - t) + ny * side;
                line(px, py, qx, qy, 1.0, tint(MAGENTA, 150 - i as u8 * 34));
                px = qx;
                py = qy;
            }
            fill_circle(b.x, b.y, 2.8, tint(MAGENTA, 235));
            fill_circle(b.x, b.y, 1.2, TEXT);
        }
        // 5 · 裂地重炮: a molten core with a cross flare.
        5 => {
            for i in 0..2 {
                let (ax, ay) = if i == 0 { (nx, ny) } else { (ux, uy) };
                line(
                    b.x - ax * 8.5,
                    b.y - ay * 8.5,
                    b.x + ax * 8.5,
                    b.y + ay * 8.5,
                    1.0,
                    tint(RED, 150),
                );
            }
            fill_circle(b.x, b.y, 7.6, tint(RED, 52));
            fill_circle(b.x, b.y, 4.8, tint(RED, 210));
            fill_circle(b.x, b.y, 2.4, TEXT);
        }
        // 6 · 幻光刃: a flying blade, tip forward.
        6 => {
            let tip = Vector2 {
                x: b.x + ux * 13.0,
                y: b.y + uy * 13.0,
            };
            let l = Vector2 {
                x: b.x - ux * 9.0 + nx * 4.4,
                y: b.y - uy * 9.0 + ny * 4.4,
            };
            let r = Vector2 {
                x: b.x - ux * 9.0 - nx * 4.4,
                y: b.y - uy * 9.0 - ny * 4.4,
            };
            DrawTriangle(tip, r, l, tint(MAGENTA, 205));
            DrawTriangle(
                Vector2 {
                    x: b.x + ux * 8.0,
                    y: b.y + uy * 8.0,
                },
                Vector2 {
                    x: b.x - ux * 4.0 + nx * 1.9,
                    y: b.y - uy * 4.0 + ny * 1.9,
                },
                Vector2 {
                    x: b.x - ux * 4.0 - nx * 1.9,
                    y: b.y - uy * 4.0 - ny * 1.9,
                },
                TEXT,
            );
        }
        // 7 · 回旋环刃: a spinning open ring.
        7 => {
            let spin = time * 620.0;
            DrawRing(c, 5.0, 8.4, spin, spin + 360.0, 22, tint(CYAN, 205));
            DrawRing(c, 3.6, 4.6, spin, spin + 360.0, 18, tint(MAGENTA, 190));
            fill_circle(b.x, b.y, 1.8, tint(TEXT, 225));
        }
        // 8 · 磁轨球: an orb with two orbiting satellite points.
        8 => {
            fill_circle(b.x, b.y, 7.0, tint(MAGENTA, 80));
            fill_circle(b.x, b.y, 4.2, tint(MAGENTA, 225));
            fill_circle(b.x, b.y, 1.8, TEXT);
            for k in 0..3 {
                let a = time * 7.0 + k as f32 * std::f32::consts::TAU / 3.0;
                fill_circle(
                    b.x + a.cos() * 9.0,
                    b.y + a.sin() * 9.0,
                    1.8,
                    tint(CYAN, 210),
                );
            }
        }
        // 9 · 相位光塔: a thin continuous beam.
        9 => {
            line(
                b.x - ux * 30.0,
                b.y - uy * 30.0,
                b.x + ux * 6.0,
                b.y + uy * 6.0,
                3.0,
                tint(GREEN, 70),
            );
            line(
                b.x - ux * 30.0,
                b.y - uy * 30.0,
                b.x + ux * 6.0,
                b.y + uy * 6.0,
                1.0,
                tint(GREEN, 225),
            );
            fill_rect(b.x - 1.0, b.y - 1.0, 2.0, 2.0, TEXT);
        }

        // 10 · 铆钉连射: a string of rivets chasing the head.
        10 => {
            for i in 0..5 {
                let d = 4.0 + i as f32 * 5.0;
                fill_circle(
                    b.x - ux * d,
                    b.y - uy * d,
                    3.2 - i as f32 * 0.45,
                    tint(YELLOW, 235 - i as u8 * 26),
                );
            }
            fill_circle(b.x, b.y, 3.0, tint(TEXT, 240));
        }
        // 11 · 双持脉冲: two caps side by side, bridged by a bar.
        11 => {
            tail(11.0, CYAN, 70);
            let half = 4.6;
            line(
                b.x + nx * half,
                b.y + ny * half,
                b.x - nx * half,
                b.y - ny * half,
                2.0,
                tint(CYAN, 170),
            );
            for s in [-1.0f32, 1.0f32] {
                let p = Vector2 {
                    x: b.x + nx * half * s,
                    y: b.y + ny * half * s,
                };
                DrawPoly(p, 4, 3.8, ang + 45.0, tint(CYAN, 235));
                DrawPoly(p, 4, 1.6, ang + 45.0, TEXT);
            }
        }
        // 12 · 钉刺弹: a spike with a shaft behind it.
        12 => {
            line(
                b.x - ux * 13.0,
                b.y - uy * 13.0,
                b.x,
                b.y,
                2.0,
                tint(ORANGE, 170),
            );
            DrawTriangle(
                Vector2 {
                    x: b.x + ux * 15.0,
                    y: b.y + uy * 15.0,
                },
                Vector2 {
                    x: b.x - ux * 6.0 + nx * 5.4,
                    y: b.y - uy * 6.0 + ny * 5.4,
                },
                Vector2 {
                    x: b.x - ux * 6.0 - nx * 5.4,
                    y: b.y - uy * 6.0 - ny * 5.4,
                },
                tint(ORANGE, 240),
            );
        }
        // 13 · 蜂鸣飞弹: a small delta with two side fins.
        13 => {
            tail(16.0, GREEN, 60);
            for s in [-1.0f32, 1.0f32] {
                DrawTriangle(
                    Vector2 {
                        x: b.x + ux * 2.0,
                        y: b.y + uy * 2.0,
                    },
                    Vector2 {
                        x: b.x - ux * 9.0 + nx * 6.0 * s,
                        y: b.y - uy * 9.0 + ny * 6.0 * s,
                    },
                    Vector2 {
                        x: b.x - ux * 7.0,
                        y: b.y - uy * 7.0,
                    },
                    tint(GREEN, 200),
                );
            }
            DrawPoly(c, 3, 3.4, ang, tint(TEXT, 235));
        }
        // 14 · 铁砂倾泻: a dense cone of iron grit.
        14 => {
            for i in 0..10 {
                let d = 3.0 + i as f32 * 4.0;
                let wob = ((i as f32 * 2.3).sin()) * 3.2;
                fill_rect(
                    b.x - ux * d + nx * wob - 1.8,
                    b.y - uy * d + ny * wob - 1.8,
                    3.6,
                    3.6,
                    tint(RED, 235 - i as u8 * 16),
                );
            }
            fill_circle(b.x, b.y, 3.4, tint(RED, 240));
            fill_circle(b.x, b.y, 1.4, tint(TEXT, 235));
        }
        // 15 · 破片霰铳: three heavy hex pellets in a shallow fan.
        15 => {
            for k in 0..3 {
                let side = (k as f32 - 1.0) * 4.4;
                let back = (1.0 - (k as f32 - 1.0).abs()) * 5.0;
                let p = Vector2 {
                    x: b.x + nx * side - ux * back,
                    y: b.y + ny * side - uy * back,
                };
                DrawPoly(p, 6, 3.4, ang + 30.0 * k as f32, tint(GREEN, 235));
                DrawPoly(p, 6, 1.4, ang + 30.0 * k as f32, TEXT);
            }
        }
        // 16 · 光矛透甲: a long spear with a wide arrowhead.
        16 => {
            line(
                b.x - ux * 30.0,
                b.y - uy * 30.0,
                b.x - ux * 2.0,
                b.y - uy * 2.0,
                2.0,
                tint(YELLOW, 90),
            );
            DrawTriangle(
                Vector2 {
                    x: b.x + ux * 17.0,
                    y: b.y + uy * 17.0,
                },
                Vector2 {
                    x: b.x - ux * 4.0 + nx * 7.0,
                    y: b.y - uy * 4.0 + ny * 7.0,
                },
                Vector2 {
                    x: b.x - ux * 4.0 - nx * 7.0,
                    y: b.y - uy * 4.0 - ny * 7.0,
                },
                tint(YELLOW, 235),
            );
            fill_circle(b.x, b.y, 2.2, tint(TEXT, 240));
        }
        // 17 · 铬合金弹头: a chunky slug with a driving band.
        17 => {
            tail(9.0, CYAN, 70);
            DrawPoly(c, 5, 6.0, ang, tint(CYAN, 235));
            DrawPoly(c, 5, 4.0, ang, tint(CYAN, 130));
            line(
                b.x - ux * 4.0,
                b.y - uy * 4.0,
                b.x + ux * 1.0,
                b.y + uy * 1.0,
                2.0,
                tint(TEXT, 210),
            );
            fill_circle(b.x + ux * 3.0, b.y + uy * 3.0, 1.6, tint(TEXT, 235));
        }
        // 18 · 曲速飞镖: a long dart with swept tail fins.
        18 => {
            for s in [-1.0f32, 1.0f32] {
                DrawTriangle(
                    Vector2 {
                        x: b.x - ux * 3.0,
                        y: b.y - uy * 3.0,
                    },
                    Vector2 {
                        x: b.x - ux * 17.0 + nx * 6.0 * s,
                        y: b.y - uy * 17.0 + ny * 6.0 * s,
                    },
                    Vector2 {
                        x: b.x - ux * 15.0,
                        y: b.y - uy * 15.0,
                    },
                    tint(MAGENTA, 225),
                );
            }
            DrawTriangle(
                Vector2 {
                    x: b.x + ux * 18.0,
                    y: b.y + uy * 18.0,
                },
                Vector2 {
                    x: b.x - ux * 5.0 + nx * 3.0,
                    y: b.y - uy * 5.0 + ny * 3.0,
                },
                Vector2 {
                    x: b.x - ux * 5.0 - nx * 3.0,
                    y: b.y - uy * 5.0 - ny * 3.0,
                },
                tint(MAGENTA, 240),
            );
        }
        // 19 · 陨石核: a tumbling rock with debris.
        19 => {
            tail(12.0, ORANGE, 60);
            DrawPoly(c, 7, 6.0, ang + time * 50.0, tint(ORANGE, 235));
            DrawPoly(c, 7, 3.4, ang + time * 50.0, tint(RED, 200));
            for k in 0..3 {
                let a = time * 2.0 + k as f32 * 2.1;
                fill_circle(
                    b.x - ux * 12.0 + a.cos() * 5.0,
                    b.y - uy * 12.0 + a.sin() * 5.0,
                    1.4,
                    tint(ORANGE, 190),
                );
            }
        }
        // 20 · 裂地榴炮: a finned shell with a burning fuse.
        20 => {
            for s in [-1.0f32, 1.0f32] {
                DrawTriangle(
                    Vector2 {
                        x: b.x - ux * 5.0,
                        y: b.y - uy * 5.0,
                    },
                    Vector2 {
                        x: b.x - ux * 13.0 + nx * 5.0 * s,
                        y: b.y - uy * 13.0 + ny * 5.0 * s,
                    },
                    Vector2 {
                        x: b.x - ux * 11.0,
                        y: b.y - uy * 11.0,
                    },
                    tint(ORANGE, 235),
                );
            }
            fill_circle(b.x, b.y, 4.4, tint(RED, 235));
            fill_circle(b.x, b.y, 2.0, tint(YELLOW, 235));
            let spark = 0.5 + 0.5 * (time * 12.0).sin();
            fill_circle(
                b.x - ux * 7.0,
                b.y - uy * 7.0,
                1.6 + spark * 1.4,
                tint(YELLOW, 240),
            );
        }
        // 21 · 液氮弹丸: a pale orb inside a frost ring.
        21 => {
            fill_circle(b.x, b.y, 7.0, tint(CYAN, 55));
            fill_circle(b.x, b.y, 4.4, tint(TEXT, 225));
            for k in 0..6 {
                let a = ang + 60.0 * k as f32 + time * 40.0;
                let r = a.to_radians();
                fill_circle(
                    b.x + r.cos() * 7.6,
                    b.y + r.sin() * 7.6,
                    1.4,
                    tint(CYAN, 220),
                );
            }
        }
        // 22 · 电弧穿刺: a jagged arc along the flight path.
        22 => {
            let mut px = b.x - ux * 22.0;
            let mut py = b.y - uy * 22.0;
            for i in 0..5 {
                let t = (i + 1) as f32 / 5.0;
                let zig = if i % 2 == 0 { 4.0 } else { -4.0 };
                let qx = b.x - ux * 22.0 * (1.0 - t) + nx * zig;
                let qy = b.y - uy * 22.0 * (1.0 - t) + ny * zig;
                line(px, py, qx, qy, 1.0, tint(CYAN, 220 - i as u8 * 24));
                px = qx;
                py = qy;
            }
            fill_circle(b.x, b.y, 2.4, tint(TEXT, 235));
        }
        // 23 · 离子串珠: a chain of shrinking beads.
        23 => {
            for i in 0..5 {
                let d = i as f32 * 6.0;
                fill_circle(
                    b.x - ux * d,
                    b.y - uy * d,
                    3.8 - i as f32 * 0.55,
                    tint(MAGENTA, 240 - i as u8 * 30),
                );
            }
            fill_circle(b.x, b.y, 2.0, tint(TEXT, 240));
        }
        // 24 · 磁暴线圈: three rings stacked along the path.
        24 => {
            for k in 0..3 {
                let d = k as f32 * 6.0;
                let p = Vector2 {
                    x: b.x - ux * d,
                    y: b.y - uy * d,
                };
                DrawRing(p, 1.6, 3.0, ang - 60.0, ang + 60.0, 10, tint(CYAN, 225));
                DrawRing(p, 1.6, 3.0, ang + 120.0, ang + 240.0, 10, tint(CYAN, 225));
            }
            fill_circle(b.x, b.y, 1.6, tint(TEXT, 235));
        }
        // 25 · 闪耀棱镜: three nested diamonds.
        25 => {
            let spin = time * 90.0;
            DrawPoly(c, 4, 7.0, spin, tint(MAGENTA, 90));
            DrawPoly(c, 4, 4.6, spin + 45.0, tint(MAGENTA, 200));
            DrawPoly(c, 4, 2.2, spin, tint(TEXT, 235));
        }
        // 26 · 虚空触须: a wavering tendril.
        26 => {
            let mut px = b.x - ux * 26.0;
            let mut py = b.y - uy * 26.0;
            for i in 0..6 {
                let t = (i + 1) as f32 / 6.0;
                let wave = ((time * 6.0 + i as f32 * 1.1).sin()) * 4.0;
                let qx = b.x - ux * 26.0 * (1.0 - t) + nx * wave;
                let qy = b.y - uy * 26.0 * (1.0 - t) + ny * wave;
                line(px, py, qx, qy, 1.0, tint(BOSS, 215 - i as u8 * 22));
                px = qx;
                py = qy;
            }
            fill_circle(b.x, b.y, 2.2, tint(BOSS, 235));
        }
        // 27 · 双生刃: two mirrored short blades.
        27 => {
            for s in [-1.0f32, 1.0f32] {
                DrawTriangle(
                    Vector2 {
                        x: b.x + ux * 10.0 + nx * 2.4 * s,
                        y: b.y + uy * 10.0 + ny * 2.4 * s,
                    },
                    Vector2 {
                        x: b.x - ux * 7.0 + nx * 5.4 * s,
                        y: b.y - uy * 7.0 + ny * 5.4 * s,
                    },
                    Vector2 {
                        x: b.x - ux * 7.0,
                        y: b.y - uy * 7.0,
                    },
                    tint(CYAN, 225),
                );
            }
        }
        // 28 · 电浆球: a ball with two crawling arcs.
        28 => {
            fill_circle(b.x, b.y, 6.6, tint(CYAN, 70));
            fill_circle(b.x, b.y, 4.0, tint(CYAN, 225));
            for k in 0..2 {
                let a = time * 9.0 + k as f32 * std::f32::consts::PI;
                let mut px = b.x + a.cos() * 7.0;
                let mut py = b.y + a.sin() * 7.0;
                for i in 0..3 {
                    let t = (i + 1) as f32 / 3.0;
                    let qx = b.x + a.cos() * (7.0 - t * 5.0);
                    let qy = b.y + a.sin() * (7.0 - t * 5.0) + (i as f32 * 1.4).sin() * 2.0;
                    line(px, py, qx, qy, 1.0, tint(TEXT, 200));
                    px = qx;
                    py = qy;
                }
            }
        }
        // 29 · 黑洞核: a dark core inside a bright accretion ring.
        29 => {
            DrawRing(c, 8.0, 10.0, time * 120.0, time * 120.0 + 300.0, 26, tint(BOSS, 225));
            fill_circle(b.x, b.y, 6.4, tint(Color { r: 0x08, g: 0x02, b: 0x12, a: 255 }, 250));
            DrawRing(c, 4.4, 5.4, 0.0, 360.0, 20, tint(MAGENTA, 235));
        }
        // 30 · 太阳耀斑: a star with eight spokes.
        30 => {
            for k in 0..8 {
                let a = (ang + k as f32 * 45.0 + time * 40.0).to_radians();
                let inner = 4.0 + ((time * 6.0 + k as f32).sin() * 0.5 + 0.5) * 2.0;
                line(
                    b.x + a.cos() * inner,
                    b.y + a.sin() * inner,
                    b.x + a.cos() * 10.0,
                    b.y + a.sin() * 10.0,
                    1.0,
                    tint(YELLOW, 205),
                );
            }
            fill_circle(b.x, b.y, 4.2, tint(ORANGE, 235));
            fill_circle(b.x, b.y, 2.0, tint(TEXT, 240));
        }
        // 31 · 中子脉冲: two concentric rings around a hot point.
        31 => {
            let pulse = 0.5 + 0.5 * (time * 7.0).sin();
            DrawRing(c, 5.0, 6.4, 0.0, 360.0, 22, tint(GREEN, 200));
            DrawRing(
                c,
                8.0,
                8.0 + pulse * 2.4,
                0.0,
                360.0,
                24,
                tint(GREEN, 140),
            );
            fill_circle(b.x, b.y, 3.0, tint(GREEN, 235));
            fill_circle(b.x, b.y, 1.3, tint(TEXT, 240));
        }
        // 32 · 虚空裂片: a jagged shard with three spurs.
        32 => {
            let spin = ang + time * 60.0;
            DrawPoly(c, 5, 6.2, spin, tint(MAGENTA, 215));
            for k in 0..3 {
                let a = (spin + 72.0 * k as f32 + 24.0).to_radians();
                line(
                    b.x + a.cos() * 4.0,
                    b.y + a.sin() * 4.0,
                    b.x + a.cos() * 9.0,
                    b.y + a.sin() * 9.0,
                    1.0,
                    tint(BOSS, 225),
                );
            }
            fill_circle(b.x, b.y, 1.8, tint(TEXT, 225));
        }
        // 33 · 光棱透镜: a lens with a pinched waist.
        33 => {
            DrawTriangle(
                Vector2 {
                    x: b.x + ux * 14.0,
                    y: b.y + uy * 14.0,
                },
                Vector2 {
                    x: b.x + nx * 4.6,
                    y: b.y + ny * 4.6,
                },
                Vector2 {
                    x: b.x - nx * 4.6,
                    y: b.y - ny * 4.6,
                },
                tint(CYAN, 225),
            );
            DrawTriangle(
                Vector2 {
                    x: b.x - ux * 14.0,
                    y: b.y - uy * 14.0,
                },
                Vector2 {
                    x: b.x + nx * 4.6,
                    y: b.y + ny * 4.6,
                },
                Vector2 {
                    x: b.x - nx * 4.6,
                    y: b.y - ny * 4.6,
                },
                tint(CYAN, 175),
            );
            fill_circle(b.x, b.y, 1.6, tint(TEXT, 235));
        }
        // 34 · 持续射线: a bright core with two filaments.
        34 => {
            line(
                b.x - ux * 28.0,
                b.y - uy * 28.0,
                b.x + ux * 10.0,
                b.y + uy * 10.0,
                3.0,
                tint(GREEN, 80),
            );
            line(
                b.x - ux * 28.0,
                b.y - uy * 28.0,
                b.x + ux * 10.0,
                b.y + uy * 10.0,
                1.0,
                tint(GREEN, 235),
            );
            for s in [-1.0f32, 1.0f32] {
                line(
                    b.x - ux * 22.0 + nx * 4.0 * s,
                    b.y - uy * 22.0 + ny * 4.0 * s,
                    b.x + ux * 6.0 + nx * 4.0 * s,
                    b.y + uy * 6.0 + ny * 4.0 * s,
                    1.0,
                    tint(GREEN, 210),
                );
            }
            fill_circle(b.x, b.y, 3.0, tint(TEXT, 235));
        }
        // 35 · 棱晶穿透: a long crystal needle.
        35 => {
            let tip = Vector2 {
                x: b.x + ux * 19.0,
                y: b.y + uy * 19.0,
            };
            let heel = Vector2 {
                x: b.x - ux * 11.0,
                y: b.y - uy * 11.0,
            };
            let w = 4.2;
            DrawTriangle(
                tip,
                Vector2 {
                    x: heel.x + nx * w,
                    y: heel.y + ny * w,
                },
                Vector2 {
                    x: heel.x - nx * w,
                    y: heel.y - ny * w,
                },
                tint(BOSS, 235),
            );
            DrawTriangle(
                Vector2 {
                    x: b.x + ux * 6.0,
                    y: b.y + uy * 6.0,
                },
                Vector2 {
                    x: b.x - ux * 2.0 + nx * 1.8,
                    y: b.y - uy * 2.0 + ny * 1.8,
                },
                Vector2 {
                    x: b.x - ux * 2.0 - nx * 1.8,
                    y: b.y - uy * 2.0 - ny * 1.8,
                },
                tint(TEXT, 225),
            );
        }
        // Hostile shots keep one look so they are never mistaken for loot fire.
        _ => {
            tail(10.0, MAGENTA, 110);
            DrawPoly(c, 4, 4.2, ang + 45.0, tint(MAGENTA, 230));
            DrawPoly(c, 4, 1.9, ang + 45.0, TEXT);
        }
    }

    // 元素装药: a coloured halo around the head, drawn after the silhouette so
    // one model reads differently once it carries 灼热 / 弧光 / 冰结.  The halo
    // sits outside the shape instead of tinting it, so the gun's own colour
    // survives and the layer reads as "loaded", not "different gun".
    if !b.element.is_none() {
        let (er, eg, eb) = b.element.color();
        let color = Color {
            r: er,
            g: eg,
            b: eb,
            a: 255,
        };
        DrawRing(c, 4.8, 6.8, 0.0, 360.0, 16, tint(color, 110));
        fill_circle(b.x, b.y, 1.4, tint(color, 235));
    }
}
