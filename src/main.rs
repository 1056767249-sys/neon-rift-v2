mod actor_frames;
mod backgrounds;
mod boss_frames;
mod game;
mod platforms;
mod portals;
mod save;
mod sprites;
mod ui;
mod ui_atlas;

use game::{
    gate_rect, BoonKind, BossKind, Enemy, EnemyKind, Game, InputState, NodeKind, Particle, Scene,
    StationChoice, WeaponKind, BOSS_VARIANT_COUNT, MAX_ROOMS_PER_RUN, NODE_COUNT, ROOM_COUNT,
    SCREEN_H, SCREEN_W,
    WAVE_SIZE,
};
use gizlet_device_input::{Button, Input};
use platforms::Material;
use raylib_sys::{Color, Vector2 as Vec2};
use sprites::SpriteBank;
use std::ffi::{c_float, c_int, CString};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use ui::UiFont;

const BG: Color = Color { r: 0x12, g: 0x0c, b: 0x1f, a: 255 };
const PANEL: Color = Color { r: 0x1d, g: 0x15, b: 0x30, a: 255 };
const GRID: Color = Color { r: 0x2c, g: 0x20, b: 0x48, a: 255 };
const CYAN: Color = Color { r: 0x28, g: 0xe0, b: 0xd0, a: 255 };
const MAGENTA: Color = Color { r: 0xd9, g: 0x3b, b: 0xff, a: 255 };
const ORANGE: Color = Color { r: 0xff, g: 0x9a, b: 0x3c, a: 255 };
const GREEN: Color = Color { r: 0xa8, g: 0xff, b: 0x3e, a: 255 };
const RED: Color = Color { r: 0xff, g: 0x3b, b: 0x5c, a: 255 };
const YELLOW: Color = Color { r: 0xff, g: 0xe6, b: 0x66, a: 255 };
/// Boss pink: hot enough to differ from the elite red at a glance.
const BOSS: Color = Color { r: 0xff, g: 0x6a, b: 0xc8, a: 255 };
const TEXT: Color = Color { r: 0xf2, g: 0xe9, b: 0xff, a: 255 };
const MUTED: Color = Color { r: 0x9c, g: 0x92, b: 0xb8, a: 255 };
const DARK: Color = Color { r: 0x08, g: 0x06, b: 0x12, a: 255 };
const SCANLINE: Color = Color { r: 0x00, g: 0x00, b: 0x00, a: 24 };

struct Assets {
    ui: UiFont,
    sprites: SpriteBank,
    backgrounds: backgrounds::BackgroundBank,
}

// GPU handles are only touched from the main/raylib thread. Keeping the
// container Sync lets the asset bundle live in a OnceLock without static mut.
unsafe impl Send for Assets {}
unsafe impl Sync for Assets {}

static ASSETS: OnceLock<Assets> = OnceLock::new();

unsafe fn assets() -> &'static Assets {
    ASSETS.get().expect("assets not initialized")
}

fn tint(c: Color, a: u8) -> Color {
    Color { a, ..c }
}

fn text_scale(size: i32) -> f32 {
    if size >= 20 {
        2.0
    } else {
        1.0
    }
}

unsafe fn fill_rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    raylib_sys::DrawRectangle(x as c_int, y as c_int, w as c_int, h as c_int, c);
}

unsafe fn outline_rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    raylib_sys::DrawRectangleLines(x as c_int, y as c_int, w as c_int, h as c_int, c);
}

unsafe fn fill_circle(x: f32, y: f32, radius: f32, c: Color) {
    raylib_sys::DrawCircle(x as c_int, y as c_int, radius as c_float, c);
}

unsafe fn line(x1: f32, y1: f32, x2: f32, y2: f32, c: Color) {
    raylib_sys::DrawLine(x1 as c_int, y1 as c_int, x2 as c_int, y2 as c_int, c);
}

unsafe fn text(value: &str, x: i32, y: i32, size: i32, c: Color) {
    let scale = text_scale(size);
    assets().ui.draw(value, x as f32, y as f32, scale, c);
}

unsafe fn text_width(value: &str, size: i32) -> f32 {
    assets().ui.width(value, text_scale(size))
}

unsafe fn text_centered(value: &str, center_x: f32, y: i32, size: i32, c: Color) {
    let scale = text_scale(size);
    assets().ui.draw_centered(value, center_x, y as f32, scale, c);
}

unsafe fn draw_backdrop(game: &Game) {
    let room = game.room_index;
    backgrounds::draw_sheet(&assets().backgrounds, room, game.time);
    backgrounds::draw_weather(room, game.time);
    // 四周暗角：把注意力压回画面中心，同时让 HUD 边缘更沉
    vignette(78);
    fill_rect(0.0, 0.0, SCREEN_W as f32, 6.0, MAGENTA);
    fill_rect(0.0, 0.0, SCREEN_W as f32, 1.0, tint(CYAN, 150));
}

/// Four gradient bars, transparent at the middle and near-black at the frame.
unsafe fn vignette(strength: u8) {
    let clear = Color {
        r: 6,
        g: 4,
        b: 14,
        a: 0,
    };
    let dark = Color {
        r: 6,
        g: 4,
        b: 14,
        a: strength,
    };
    raylib_sys::DrawRectangleGradientV(0, 0, SCREEN_W as c_int, 92, dark, clear);
    raylib_sys::DrawRectangleGradientV(
        0,
        SCREEN_H as c_int - 92,
        SCREEN_W as c_int,
        92,
        clear,
        dark,
    );
    raylib_sys::DrawRectangleGradientH(0, 0, 104, SCREEN_H as c_int, dark, clear);
    raylib_sys::DrawRectangleGradientH(
        SCREEN_W as c_int - 104,
        0,
        104,
        SCREEN_H as c_int,
        clear,
        dark,
    );
}

unsafe fn draw_screen_fx() {
    for y in (0..SCREEN_H).step_by(4) {
        fill_rect(0.0, y as f32, SCREEN_W as f32, 1.0, SCANLINE);
    }
    fill_rect(0.0, 0.0, SCREEN_W as f32, 4.0, tint(DARK, 150));
    fill_rect(
        0.0,
        SCREEN_H as f32 - 4.0,
        SCREEN_W as f32,
        4.0,
        tint(DARK, 150),
    );
    fill_rect(0.0, 0.0, 4.0, SCREEN_H as f32, tint(DARK, 120));
    fill_rect(
        SCREEN_W as f32 - 4.0,
        0.0,
        4.0,
        SCREEN_H as f32,
        tint(DARK, 120),
    );
}

/// One projectile, drawn from its style tag.  Every weapon in the pack gets a
/// distinct silhouette so a shot is identifiable from the shape alone: bullet,
/// pellet, beam, orb, blade, ring.
unsafe fn draw_bullet(b: &game::Bullet, time: f32) {
    if !b.active {
        return;
    }
    let speed = (b.vx * b.vx + b.vy * b.vy).sqrt().max(1.0);
    let ux = b.vx / speed;
    let uy = b.vy / speed;
    let ang = uy.atan2(ux).to_degrees();
    let c = Vec2 { x: b.x, y: b.y };

    // Shared tail: a short gradient streak behind the head.
    let tail = |reach: f32, col: Color, alpha: u8| {
        raylib_sys::DrawLineEx(
            Vec2 {
                x: b.x - ux * reach,
                y: b.y - uy * reach,
            },
            c,
            2.0,
            tint(col, alpha),
        );
    };

    match b.style {
        // 0 · 脉冲手枪: a four-sided energy cap.
        0 => {
            tail(13.0, CYAN, 80);
            raylib_sys::DrawPoly(c, 4, 4.6, ang, tint(CYAN, 225));
            raylib_sys::DrawPoly(c, 4, 2.1, ang, TEXT);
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
            raylib_sys::DrawLineEx(
                Vec2 {
                    x: b.x - ux * 14.0,
                    y: b.y - uy * 14.0,
                },
                Vec2 {
                    x: b.x + ux * 4.0,
                    y: b.y + uy * 4.0,
                },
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
            let nx = -uy;
            let ny = ux;
            let mut px = b.x - ux * 20.0;
            let mut py = b.y - uy * 20.0;
            for i in 0..3 {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 } * 3.6;
                let t = (i as f32 + 1.0) / 3.0;
                let qx = b.x - ux * 20.0 * (1.0 - t) + nx * side;
                let qy = b.y - uy * 20.0 * (1.0 - t) + ny * side;
                line(px, py, qx, qy, tint(MAGENTA, 150 - i as u8 * 34));
                px = qx;
                py = qy;
            }
            fill_circle(b.x, b.y, 2.8, tint(MAGENTA, 235));
            fill_circle(b.x, b.y, 1.2, TEXT);
        }
        // 5 · 裂地重炮: a molten core with a cross flare.
        5 => {
            let nx = -uy;
            let ny = ux;
            for i in 0..2 {
                let (ax, ay) = if i == 0 { (nx, ny) } else { (ux, uy) };
                raylib_sys::DrawLineEx(
                    Vec2 {
                        x: b.x - ax * 8.5,
                        y: b.y - ay * 8.5,
                    },
                    Vec2 {
                        x: b.x + ax * 8.5,
                        y: b.y + ay * 8.5,
                    },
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
            let nx = -uy;
            let ny = ux;
            let tip = Vec2 {
                x: b.x + ux * 13.0,
                y: b.y + uy * 13.0,
            };
            let l = Vec2 {
                x: b.x - ux * 9.0 + nx * 4.4,
                y: b.y - uy * 9.0 + ny * 4.4,
            };
            let r = Vec2 {
                x: b.x - ux * 9.0 - nx * 4.4,
                y: b.y - uy * 9.0 - ny * 4.4,
            };
            raylib_sys::DrawTriangle(tip, r, l, tint(MAGENTA, 205));
            raylib_sys::DrawTriangle(
                Vec2 {
                    x: b.x + ux * 8.0,
                    y: b.y + uy * 8.0,
                },
                Vec2 {
                    x: b.x - ux * 4.0 + nx * 1.9,
                    y: b.y - uy * 4.0 + ny * 1.9,
                },
                Vec2 {
                    x: b.x - ux * 4.0 - nx * 1.9,
                    y: b.y - uy * 4.0 - ny * 1.9,
                },
                TEXT,
            );
        }
        // 7 · 回旋环刃: a spinning open ring.
        7 => {
            let spin = time * 620.0;
            raylib_sys::DrawRing(c, 5.0, 8.4, spin, spin + 360.0, 22, tint(CYAN, 205));
            raylib_sys::DrawRing(c, 3.6, 4.6, spin, spin + 360.0, 18, tint(MAGENTA, 190));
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
            raylib_sys::DrawLineEx(
                Vec2 {
                    x: b.x - ux * 30.0,
                    y: b.y - uy * 30.0,
                },
                Vec2 {
                    x: b.x + ux * 6.0,
                    y: b.y + uy * 6.0,
                },
                3.0,
                tint(GREEN, 70),
            );
            raylib_sys::DrawLineEx(
                Vec2 {
                    x: b.x - ux * 30.0,
                    y: b.y - uy * 30.0,
                },
                Vec2 {
                    x: b.x + ux * 6.0,
                    y: b.y + uy * 6.0,
                },
                1.0,
                tint(GREEN, 225),
            );
            fill_rect(b.x - 1.0, b.y - 1.0, 2.0, 2.0, TEXT);
        }
        // Hostile shots keep one look so they are never mistaken for loot fire.
        _ => {
            tail(10.0, MAGENTA, 110);
            raylib_sys::DrawPoly(c, 4, 4.2, ang + 45.0, tint(MAGENTA, 230));
            raylib_sys::DrawPoly(c, 4, 1.9, ang + 45.0, TEXT);
        }
    }
}

unsafe fn draw_particle(p: &Particle) {
    let c = match p.color {
        0 => CYAN,
        1 => GREEN,
        2 => CYAN,
        3 => ORANGE,
        4 => MUTED,
        _ => RED,
    };
    let size = if p.color == 4 { 1.0 } else { 2.0 };
    fill_rect(p.x, p.y, size, size, c);
}

unsafe fn draw_gate(game: &Game) {
    // The exit is a hatch cut into the right wall, so it reads as part of the
    // room instead of a box floating next to the screen edge.  Its shape
    // follows the room: the street has a rolling shutter, the harbour a
    // container door, the corridor a data vortex.
    let material = Material::of_room(game.room_index);
    let accent = room_accent(game);
    portals::draw_portal_frame(material, game.gate_open, game.time);
    portals::draw_portal(material, game.gate_open, game.time, accent);

    // 顶部指示灯与门牌
    let g = gate_rect();
    let c = if game.gate_open { CYAN } else { MAGENTA };
    fill_rect(g.x - 10.0, g.y - 36.0, g.w + 10.0, 2.0, tint(c, 200));
    text_centered(
        if game.gate_open { "出口" } else { "封锁" },
        g.x + g.w / 2.0,
        g.y as i32 - 50,
        12,
        c,
    );
}

/// The character sheet already holds the weapon pose, so nothing is attached
/// to the body: the gun only exists as a floor pickup and as projectiles.
unsafe fn draw_player(player: &game::Player, hero: usize) {
    sprites::draw_player(&assets().sprites, player, hero);
}

unsafe fn draw_enemy(enemy: &Enemy) {
    sprites::draw_enemy(&assets().sprites, enemy);
}

unsafe fn draw_pickup(pickup: &game::Pickup) {
    sprites::draw_pickup(&assets().sprites, pickup);
}

unsafe fn draw_drop(drop: &game::Drop) {
    sprites::draw_drop(&assets().sprites, drop);
}

/// One cell per point of a discrete resource, so "two hits left" is readable
/// at a glance instead of estimated from a fill ratio.
unsafe fn seg_bar(x: f32, y: f32, w: f32, h: f32, count: i32, max: i32, fill: Color, back: Color) {
    let n = max.max(1);
    let gap = if n > 6 { 1.0 } else { 2.0 };
    let cell = (w - gap * (n - 1) as f32) / n as f32;
    for i in 0..n {
        let cx = x + i as f32 * (cell + gap);
        fill_rect(cx, y, cell, h, back);
        if i < count {
            fill_rect(cx, y, cell, h, fill);
        }
    }
}

/// Frame with a lit top edge and a colour tab on the left: one shared look for
/// every HUD block, so the corners never drift apart.
unsafe fn hud_panel(x: f32, y: f32, w: f32, h: f32, accent: Color) {
    fill_rect(x, y, w, h, tint(PANEL, 240));
    outline_rect(x, y, w, h, tint(GRID, 230));
    fill_rect(x, y, w, 1.0, tint(accent, 120));
    fill_rect(x, y, 3.0, h, tint(accent, 90));
}

/// Per-room accent.  HUD blocks, floor trim and platform edges all read from
/// this, so a room change is felt before a single word is read.
fn room_accent(game: &Game) -> Color {
    backgrounds::room_accent(game.room_index)
}

/// Palette per node kind, shared by the route bar, the fork cards and the HUD.
fn node_color(kind: NodeKind) -> Color {
    match kind {
        NodeKind::Combat => CYAN,
        NodeKind::Boon => YELLOW,
        NodeKind::Shop => GREEN,
        NodeKind::Risk => ORANGE,
        NodeKind::Elite => RED,
        NodeKind::Boss => BOSS,
    }
}

/// One cell per route slot.  Cleared slots are solid, the slot the run stands
/// on fills with its own progress, and an unresolved fork is split down the
/// middle so both destinations show before the pick is made.
unsafe fn route_bar(x: f32, y: f32, w: f32, h: f32, game: &Game, progress: f32) {
    let n = NODE_COUNT as f32;
    let gap = 2.0;
    let cell = (w - gap * (n - 1.0)) / n;
    for i in 0..NODE_COUNT {
        let cx = x + i as f32 * (cell + gap);
        fill_rect(cx, y, cell, h, DARK);
        let slot = game::ROUTE_SLOTS[i];
        let color = node_color(game.route[i]);
        if i < game.node_index {
            fill_rect(cx, y, cell, h, tint(color, 205));
        } else if i == game.node_index {
            // Dim bed keeps the cell readable when the wave has barely started.
            fill_rect(cx, y, cell, h, tint(color, 85));
            fill_rect(cx, y, (cell * progress.clamp(0.0, 1.0)).max(2.0), h, tint(color, 215));
            fill_rect(cx, y + h + 1.0, cell, 1.0, tint(TEXT, 205));
        } else if slot.is_fork() && !game.route_chosen[i] {
            let half = cell / 2.0;
            fill_rect(cx, y, half, h, tint(node_color(slot.options[0]), 175));
            fill_rect(cx + half, y, half, h, tint(node_color(slot.options[1]), 175));
            fill_rect(cx + half - 1.0, y, 1.0, h, tint(DARK, 220));
        } else {
            fill_rect(cx, y, cell, h, tint(color, 170));
        }
    }
}

/// Build readout: one charge bar per owned boon, in table order so the strip
/// never reshuffles as the run grows.
unsafe fn boon_strip(game: &Game) {
    fill_rect(8.0, 70.0, 152.0, 20.0, tint(PANEL, 240));
    outline_rect(8.0, 70.0, 152.0, 20.0, tint(GRID, 210));
    fill_rect(8.0, 70.0, 3.0, 20.0, tint(MAGENTA, 90));
    text("增幅", 14, 76, 12, MUTED);
    let mut owned = false;
    let mut slot = 48.0;
    for kind in BoonKind::ALL {
        let level = game.boon(kind);
        if level == 0 {
            continue;
        }
        if !owned {
            owned = true;
        }
        let (r, g, b) = kind.color();
        let color = Color { r, g, b, a: 255 };
        let frac = level as f32 / kind.max() as f32;
        fill_rect(slot, 74.0, 11.0, 11.0, tint(DARK, 235));
        fill_rect(slot, 85.0 - 11.0 * frac, 11.0, 11.0 * frac, tint(color, 205));
        outline_rect(slot, 74.0, 11.0, 11.0, tint(color, 110));
        slot += 13.0;
    }
    if !owned {
        text("尚未装配", 48, 76, 12, tint(MUTED, 170));
    }
}

/// Boss gauge.  Sits in the strip under the three top panels, so it is read
/// like a status line and never covers the arena.  Half-health is marked
/// because that is where the boss stops waiting between patterns.
unsafe fn draw_boss_gauge(game: &Game) {
    let Some(enemy) = game.boss_enemy() else {
        return;
    };
    let Some(kind) = enemy.boss else {
        return;
    };
    // Starts to the right of the 增幅 strip, which owns x 8..160.
    let (x, y, w) = (168.0, 70.0, 380.0);
    fill_rect(x, y, w, 28.0, tint(DARK, 218));
    outline_rect(x, y, w, 28.0, tint(BOSS, 165));
    fill_rect(x, y, w, 1.0, tint(BOSS, 215));

    let name = format!("首领 · {}", kind.label());
    text(&name, x as i32 + 8, 74, 12, BOSS);
    let tag = format!("样式 {:03}/{}", enemy.boss_variant + 1, BOSS_VARIANT_COUNT);
    let tw = text_width(&tag, 12) as i32;
    text(&tag, (x + w) as i32 - tw - 8, 74, 12, tint(MUTED, 215));

    let bar_x = x + 8.0;
    let bar_y = y + 19.0;
    let bar_w = w - 16.0;
    fill_rect(bar_x, bar_y, bar_w, 7.0, tint(BG, 245));
    let frac = (enemy.hp as f32 / enemy.max_hp.max(1) as f32).clamp(0.0, 1.0);
    if frac > 0.0 {
        fill_rect(bar_x, bar_y, bar_w * frac, 7.0, BOSS);
        // 血量越低越亮，读起来像在升温
        let hot = 1.0 - frac;
        fill_rect(
            bar_x,
            bar_y,
            bar_w * frac,
            2.0,
            tint(TEXT, (60.0 + 150.0 * hot) as u8),
        );
    }
    fill_rect(bar_x + bar_w * 0.5, bar_y - 1.0, 1.0, 9.0, tint(TEXT, 110));
}

unsafe fn draw_hud(game: &Game) {
    // ---------- 左上：生命 / 护盾 ----------
    hud_panel(8.0, 8.0, 152.0, 58.0, CYAN);
    text("生命", 16, 12, 12, MUTED);
    let hp = game.player.hp.max(0);
    let max_hp = game.player.max_hp.max(1);
    let hp_color = if hp * 100 / max_hp < 35 { RED } else { GREEN };
    seg_bar(16.0, 26.0, 136.0, 9.0, hp, max_hp, hp_color, DARK);
    let hp_text = format!("{}/{}", hp, max_hp);
    let w = text_width(&hp_text, 12);
    text(&hp_text, 136 - w as i32, 12, 12, tint(hp_color, 220));

    // 护盾：按上限缩放，Aegis 会把刻度变多
    let cap = game.player.shield_cap.max(1);
    text("护盾", 16, 42, 12, MUTED);
    fill_rect(16.0, 56.0, 136.0, 5.0, DARK);
    let shield = game.player.shield.max(0);
    if shield > 0 {
        let fill_w = 136.0 * (shield.min(cap) as f32 / cap as f32);
        fill_rect(16.0, 56.0, fill_w, 5.0, CYAN);
    }
    for i in 1..cap {
        fill_rect(16.0 + 136.0 * i as f32 / cap as f32, 56.0, 1.0, 5.0, tint(DARK, 190));
    }
    let shield_text = format!("{}/{}", shield, cap);
    let sw = text_width(&shield_text, 12);
    text(&shield_text, 152 - sw as i32, 42, 12, tint(CYAN, 205));

    boon_strip(game);

    // ---------- 中上：节点 / 波次 / 进度 ----------
    let remaining = game.enemies.iter().filter(|enemy| enemy.hp > 0).count();
    let boss_alive = game.boss_enemy().is_some();
    hud_panel(232.0, 8.0, 176.0, 58.0, room_accent(game));
    let node_label = format!(
        "节点 {}/{}  {}",
        game.node_index + 1,
        NODE_COUNT,
        game.node_kind.label()
    );
    text_centered(&node_label, 320.0, 12, 12, TEXT);

    let (line, line_color) = if game.gate_open {
        ("出口已开启".to_string(), GREEN)
    } else {
        match game.node_kind {
            NodeKind::Combat | NodeKind::Risk => (
                format!("第 {}/{} 波   剩余 {}", game.wave, game.wave_total, remaining),
                if remaining == 0 { GREEN } else { MUTED },
            ),
            NodeKind::Elite => (
                format!("精英 ×{}   剩余 {}", game.enemies.iter().filter(|e| e.elite).count(), remaining),
                if remaining == 0 { GREEN } else { MUTED },
            ),
            NodeKind::Boss => (
                format!("首领 {}   剩余 {}", game.boss.label(), remaining),
                if remaining == 0 { GREEN } else { BOSS },
            ),
            _ => ("读档中".to_string(), MUTED),
        }
    };
    text_centered(&line, 320.0, 30, 12, line_color);

    // 进度：节点路线 + 当前节点内的完成度
    let progress = if game.node_kind.is_combat() {
        let per_wave = game.wave_total.max(1) as f32;
        let wave_kill = if game.wave == 0 {
            0.0
        } else {
            1.0 - (remaining as f32 / WAVE_SIZE as f32).min(1.0)
        };
        if game.room_cleared {
            1.0
        } else {
            ((game.wave.saturating_sub(1)) as f32 + wave_kill) / per_wave
        }
        .clamp(0.0, 1.0)
    } else {
        1.0
    };
    route_bar(244.0, 48.0, 152.0, 5.0, game, progress);

    // ---------- 右上：残响 / 数据币 / 击杀 ----------
    hud_panel(470.0, 8.0, 162.0, 58.0, ORANGE);
    text("残响", 478, 12, 12, MUTED);
    let total = format!("总计 {}", game.save.echoes);
    let tw = text_width(&total, 12);
    text(&total, 624 - tw as i32, 12, 12, tint(MUTED, 210));
    let run_echo = format!("+{}", game.pending_echoes());
    text(&run_echo, 478, 28, 14, GREEN);
    let purse = format!("数据币 {}", game.coins);
    let pw = text_width(&purse, 12);
    text(&purse, 624 - pw as i32, 28, 12, ORANGE);
    text("击杀", 478, 46, 12, MUTED);
    let kills = game.kills.to_string();
    text(&kills, 624 - text_width(&kills, 12) as i32, 46, 12, TEXT);

    if boss_alive {
        draw_boss_gauge(game);
    }

    // 连击：只在有链的时候出现，字号随链条变热。首领血条占了同一条带，
    // 这一行就让位，免得两串数字叠在一起。
    if game.combo >= 3 && !boss_alive {
        let heat = (game.combo as f32 / 15.0).min(1.0);
        let color = if game.combo >= 12 {
            RED
        } else if game.combo >= 6 {
            ORANGE
        } else {
            YELLOW
        };
        let size = 14 + (heat * 6.0) as i32;
        let label = format!("连击 ×{}", game.combo);
        text_centered(&label, 320.0, 74, size, tint(color, 235));
        // 连击剩余时间
        let left = game.combo_timer / 1.8;
        fill_rect(280.0, 94.0, 80.0, 2.0, tint(DARK, 160));
        fill_rect(280.0, 94.0, 80.0 * left, 2.0, tint(color, 190));
    }

    // ---------- 底部操作条 ----------
    fill_rect(8.0, 436.0, 624.0, 40.0, tint(PANEL, 242));
    outline_rect(8.0, 436.0, 624.0, 40.0, tint(GRID, 220));
    fill_rect(8.0, 436.0, 624.0, 1.0, tint(CYAN, 110));
    fill_rect(210.0, 440.0, 1.0, 32.0, tint(GRID, 210));
    fill_rect(430.0, 440.0, 1.0, 32.0, tint(GRID, 210));

    // 技能
    let emp_ready = game.player.skill_cd <= 0.0;
    let emp_name = if emp_ready {
        "电磁脉冲".to_string()
    } else {
        format!("电磁脉冲 {:.1}s", game.player.skill_cd)
    };
    text(&emp_name, 16, 440, 12, if emp_ready { CYAN } else { MUTED });
    fill_rect(16.0, 456.0, 186.0, 3.0, DARK);
    let emp_fill = 1.0 - (game.player.skill_cd / 12.0).clamp(0.0, 1.0);
    fill_rect(16.0, 456.0, 186.0 * emp_fill, 3.0, if emp_ready { CYAN } else { tint(CYAN, 90) });
    text("[X] 释放", 16, 462, 12, tint(MUTED, 210));

    // 冲刺
    let dash_ready = game.player.dash_cd <= 0.0;
    let dash_name = if dash_ready {
        "闪避".to_string()
    } else {
        format!("闪避 {:.1}s", game.player.dash_cd)
    };
    text(&dash_name, 220, 440, 12, if dash_ready { CYAN } else { MUTED });
    fill_rect(220.0, 456.0, 200.0, 3.0, DARK);
    let dash_max = game.player.dash_cd_max.max(0.001);
    let dash_fill = 1.0 - (game.player.dash_cd / dash_max).clamp(0.0, 1.0);
    fill_rect(220.0, 456.0, 200.0 * dash_fill, 3.0, if dash_ready { CYAN } else { tint(CYAN, 90) });
    text("[↓+B] 冲刺", 220, 462, 12, tint(MUTED, 210));

    // 武器：把增幅折算进显示伤害，HUD 与实际出伤一致
    sprites::draw_item_icon(&assets().sprites, game.weapon, 436.0, 439.0, 26.0);
    text(
        &format!(
            "{} · 伤害 {}",
            game.weapon.label(),
            game.player.damage + game.weapon.damage_bonus() + game.boon(BoonKind::Power) as i32
        ),
        476,
        441,
        12,
        MAGENTA,
    );
    text("[B] 射击   [A] 跳跃", 476, 461, 12, tint(MUTED, 200));

    if game.gate_open {
        let near_gate = game.player.rect.x + game.player.rect.w > gate_rect().x - 72.0;
        let label = if near_gate { "按 A 进入出口" } else { "出口已开启 >" };
        let w = text_width(label, 12) + 16.0;
        let x = 320.0 - w / 2.0;
        fill_rect(x, 400.0, w, 22.0, tint(DARK, 210));
        outline_rect(x, 400.0, w, 22.0, tint(CYAN, 120));
        text_centered(label, 320.0, 405, 12, if near_gate { YELLOW } else { CYAN });
    }
    if game.toast_timer > 0.0 {
        let w = text_width(&game.toast, 12) + 24.0;
        let x = 320.0 - w / 2.0;
        let fade = (game.toast_timer * 3.0).min(1.0);
        fill_rect(x, 104.0, w, 22.0, tint(DARK, (200.0 * fade) as u8));
        outline_rect(x, 104.0, w, 22.0, tint(YELLOW, (140.0 * fade) as u8));
        text_centered(&game.toast, 320.0, 109, 12, YELLOW);
    }
}

unsafe fn draw_station(game: &Game) {
    draw_backdrop(game);
    draw_screen_fx();

    // 左侧一块窄的"身份牌"，把主角从面板后面挪出来
    // 身份牌只占上半屏，把地面和主角完整让出来
    fill_rect(24.0, 84.0, 150.0, 232.0, tint(PANEL, 244));
    outline_rect(24.0, 84.0, 150.0, 232.0, tint(GRID, 210));
    fill_rect(24.0, 84.0, 150.0, 2.0, tint(CYAN, 150));
    text_centered(actor_frames::HERO_NAMES[game.hero], 99.0, 94, 14, CYAN);
    text_centered("当前角色", 99.0, 114, 12, tint(MUTED, 200));
    fill_rect(36.0, 130.0, 126.0, 1.0, tint(GRID, 190));
    // 属性摘要，让牌子不是一块空白
    let stats = [
        ("生命", format!("{}", game.player.max_hp)),
        ("伤害", format!("{}", game.player.damage)),
        ("护盾", format!("{}", game.player.shield)),
    ];
    for (i, (k, v)) in stats.iter().enumerate() {
        let y = 142 + i as i32 * 22;
        text(k, 40, y, 12, tint(MUTED, 200));
        let w = text_width(v, 12);
        text(v, 158 - w as i32, y, 12, TEXT);
    }
    fill_rect(36.0, 214.0, 126.0, 1.0, tint(GRID, 160));
    text_centered("←/→ 更换角色", 99.0, 226, 12, tint(MUTED, 210));

    // 主面板
    fill_rect(200.0, 64.0, 308.0, 356.0, tint(PANEL, 246));
    outline_rect(200.0, 64.0, 308.0, 356.0, CYAN);
    fill_rect(200.0, 64.0, 308.0, 2.0, tint(CYAN, 190));
    fill_rect(200.0, 64.0, 3.0, 356.0, tint(MAGENTA, 110));

    text_centered("残响站", 354.0, 74, 24, CYAN);
    text_centered("信号会在这里沉淀成力量", 354.0, 106, 12, tint(MUTED, 200));

    text(&format!("残响 {}", game.save.echoes), 216, 126, 12, GREEN);
    text(
        &format!("轮次 {}", game.save.runs),
        316,
        126,
        12,
        tint(MUTED, 230),
    );
    text(
        &format!("最佳 {}/{}", game.save.best_room, MAX_ROOMS_PER_RUN),
        412,
        126,
        12,
        tint(MUTED, 230),
    );

    fill_rect(216.0, 146.0, 276.0, 1.0, tint(GRID, 210));

    let choices = StationChoice::all();
    for (index, choice) in choices.iter().enumerate() {
        let y = 158 + index as i32 * 48;
        let selected = *choice == game.station_choice;
        // 每行一张卡片，未选中也留底，避免空荡的面板
        fill_rect(
            210.0,
            y as f32 - 6.0,
            288.0,
            42.0,
            if selected {
                tint(CYAN, 26)
            } else {
                tint(DARK, 120)
            },
        );
        if selected {
            fill_rect(210.0, y as f32 - 6.0, 3.0, 42.0, CYAN);
            fill_rect(494.0, y as f32 - 6.0, 3.0, 42.0, tint(CYAN, 120));
        }

        let cost = game.station_cost(*choice);
        let (suffix, suffix_color) = if *choice == StationChoice::EnterRift {
            (String::new(), MUTED)
        } else if cost == u32::MAX {
            ("已满".to_string(), MUTED)
        } else if game.save.echoes >= cost {
            (format!("{} 残响", cost), GREEN)
        } else {
            (format!("{} 残响", cost), tint(RED, 220))
        };
        let name_color = if selected { YELLOW } else { TEXT };
        text(choice.label(), 222, y, 12, name_color);
        if !suffix.is_empty() {
            let w = text_width(&suffix, 12);
            text(&suffix, 490 - w as i32, y, 12, suffix_color);
        }

        if *choice != StationChoice::EnterRift {
            let level = game.upgrade_level(*choice);
            let hint = if level == 0 {
                "未安装".to_string()
            } else {
                format!("已安装 {} 级", level)
            };
            text(&hint, 222, y + 17, 12, tint(MUTED, 195));
            // 等级方块：五格，装满即满级
            for k in 0..5 {
                let bx = 358.0 + k as f32 * 12.0;
                let filled = (k as u32) < level;
                fill_rect(
                    bx,
                    (y + 18) as f32,
                    9.0,
                    6.0,
                    if filled { CYAN } else { tint(GRID, 200) },
                );
                if filled {
                    fill_rect(bx, (y + 18) as f32, 9.0, 1.0, tint(TEXT, 160));
                }
            }
        } else {
            text("进入下一轮裂隙", 222, y + 17, 12, tint(MUTED, 195));
        }
    }

    fill_rect(216.0, 352.0, 276.0, 1.0, tint(GRID, 190));
    text("↑/↓ 选择    A 确认", 222, 362, 12, tint(MUTED, 215));
    if game.toast_timer > 0.0 {
        text_centered(&game.toast, 354.0, 384, 12, YELLOW);
    }
    draw_player(&game.player, game.hero);
}

/// Debug board: every sprite's frame sequence side by side, captured straight
/// through the real draw path so it cannot drift from what the game shows.
unsafe fn draw_anim_preview(offset: f32) {
    raylib_sys::ClearBackground(BG);
    for x in (0..SCREEN_W as i32).step_by(32) {
        fill_rect(x as f32, 0.0, 1.0, SCREEN_H as f32, tint(GRID, 70));
    }
    for y in (0..SCREEN_H as i32).step_by(32) {
        fill_rect(0.0, y as f32, SCREEN_W as f32, 1.0, tint(GRID, 70));
    }

    let mut karen = game::Player::default();
    karen.facing = 1.0;
    karen.on_ground = true;

    text("跑步循环", 12, 8, 12, CYAN);
    karen.vx = 170.0;
    for i in 0..4 {
        karen.anim = i as f32 + offset;
        karen.rect.x = 18.0 + i as f32 * 44.0;
        karen.rect.y = 132.0 - karen.rect.h;
        draw_player(&karen, 0);
        text(&format!("{}", i), karen.rect.x as i32 + 4, 138, 12, MUTED);
    }

    text("待机呼吸", 12, 186, 12, CYAN);
    karen.vx = 0.0;
    for i in 0..4 {
        karen.anim = i as f32 + offset;
        karen.rect.x = 18.0 + i as f32 * 44.0;
        karen.rect.y = 300.0 - karen.rect.h;
        draw_player(&karen, 0);
        text(&format!("{}", i), karen.rect.x as i32 + 4, 306, 12, MUTED);
    }

    // Six monsters in a 2x3 grid on the right half: idle pose next to its
    // attack pose, clear of the hero previews so nothing overlaps.
    let rows = [
        (game::EnemyKind::Drone, 262.0, 96.0),
        (game::EnemyKind::Cleaner, 462.0, 96.0),
        (game::EnemyKind::Orb, 262.0, 214.0),
        (game::EnemyKind::Mage, 462.0, 214.0),
        (game::EnemyKind::Cloud, 262.0, 332.0),
        (game::EnemyKind::Maw, 462.0, 332.0),
    ];
    for (kind, x, foot) in rows {
        for slot in 0..2 {
            let mut enemy = Enemy::new(kind, x + slot as f32 * 64.0, foot);
            enemy.phase = offset + slot as f32 * 0.55;
            enemy.dir = 1.0;
            enemy.hit_flash = 0.0;
            draw_enemy(&enemy);
        }
        text(kind.label(), x as i32, (foot + 6.0) as i32, 12, MAGENTA);
    }
}

unsafe fn draw_floor(y: f32, accent: Color, material: Material, time: f32) {
    // The painted sheet already carries a floor, so the game only adds a
    // translucent shadow band plus the surface treatment of that room's
    // material.  The picture reads through and the actors still have a
    // horizon to stand on.
    platforms::draw_floor(material, y, accent, time);
}

unsafe fn draw_world(game: &Game) {
    draw_backdrop(game);
    let accent = room_accent(game);
    let material = Material::of_room(game.room_index);
    for platform in &game.platforms {
        if platform.rect.w >= SCREEN_W as f32 - 1.0 {
            draw_floor(platform.rect.y, accent, material, game.time);
            continue;
        }
        platforms::draw_platform(&platform.skin, platform.rect, game.time);
    }
    draw_gate(game);
    for particle in &game.particles {
        draw_particle(particle);
    }
    for drop in game.drops.iter().filter(|d| d.active) {
        draw_drop(drop);
    }
    for pickup in &game.pickups {
        draw_pickup(pickup);
    }
    for enemy in &game.enemies {
        // A dead boss keeps its death pose on screen for a beat.
        if enemy.hp > 0 || enemy.death_t > 0.0 {
            draw_enemy(enemy);
        }
    }
    draw_player(&game.player, game.hero);
    for bullet in &game.bullets {
        draw_bullet(bullet, game.time);
    }
    draw_screen_fx();
}

unsafe fn draw_combat(game: &Game) {
    draw_world(game);
    draw_hud(game);
}

/// One glyph per build piece, so three cards never read as three blocks of
/// text.  Small on purpose: it sits in a 152 px card.
unsafe fn boon_sigil(cx: f32, cy: f32, kind: BoonKind, color: Color) {
    fill_circle(cx, cy, 24.0, tint(color, 30));
    fill_circle(cx, cy, 16.0, tint(color, 42));
    let c = Vec2 { x: cx, y: cy };
    match kind {
        // 弹芯超载: a loaded triangle.
        BoonKind::Power => {
            raylib_sys::DrawPoly(c, 3, 11.0, 90.0, color);
            raylib_sys::DrawPoly(c, 3, 5.0, 90.0, tint(DARK, 210));
        }
        // 急速线圈: a bolt.
        BoonKind::Rapid => {
            line(cx + 4.0, cy - 12.0, cx - 5.0, cy + 1.0, color);
            line(cx - 5.0, cy + 1.0, cx + 2.0, cy + 1.0, color);
            line(cx + 2.0, cy + 1.0, cx - 4.0, cy + 12.0, color);
        }
        // 分裂矩阵: one shot becoming three.
        BoonKind::Split => {
            for k in -1..=1 {
                let ax = k as f32 * 0.42;
                line(cx, cy + 10.0, cx + ax * 22.0, cy - 10.0, color);
            }
        }
        // 穿甲协议: an arrow through a plate.
        BoonKind::Pierce => {
            fill_rect(cx - 12.0, cy - 2.0, 24.0, 2.0, color);
            raylib_sys::DrawTriangle(
                Vec2 { x: cx + 15.0, y: cy - 1.0 },
                Vec2 { x: cx + 5.0, y: cy - 7.0 },
                Vec2 { x: cx + 5.0, y: cy + 7.0 },
                color,
            );
            fill_rect(cx - 2.0, cy - 10.0, 2.0, 20.0, tint(color, 120));
        }
        // 弱点解析: a crosshair.
        BoonKind::Crit => {
            raylib_sys::DrawRing(c, 8.0, 10.0, 0.0, 360.0, 20, color);
            fill_rect(cx - 1.0, cy - 14.0, 2.0, 6.0, color);
            fill_rect(cx - 1.0, cy + 8.0, 2.0, 6.0, color);
            fill_rect(cx - 14.0, cy - 1.0, 6.0, 2.0, color);
            fill_rect(cx + 8.0, cy - 1.0, 6.0, 2.0, color);
            fill_circle(cx, cy, 2.0, color);
        }
        // 汲取回路: a drop feeding back into a ring.
        BoonKind::Leech => {
            raylib_sys::DrawRing(c, 7.0, 9.5, 30.0, 330.0, 22, color);
            raylib_sys::DrawPoly(
                Vec2 { x: cx, y: cy - 12.0 },
                3,
                5.0,
                90.0,
                color,
            );
            fill_circle(cx, cy, 2.0, color);
        }
        // 护盾矩阵: a hex plate.
        BoonKind::Aegis => {
            raylib_sys::DrawPoly(c, 6, 11.0, 90.0, color);
            raylib_sys::DrawPoly(c, 6, 6.5, 90.0, tint(DARK, 210));
        }
        // 疾行骨架: two speed chevrons.
        BoonKind::Sprint => {
            for k in 0..2 {
                let off = k as f32 * 7.0;
                line(cx - 8.0 + off, cy - 8.0, cx + 2.0 + off, cy, color);
                line(cx + 2.0 + off, cy, cx - 8.0 + off, cy + 8.0, color);
            }
        }
    }
}

/// The build choice.  Cards are wide enough for one 12 px rule line plus one
/// flavour line, and the level pips show what a second copy buys.
unsafe fn draw_boon_choice(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 172));

    fill_rect(56.0, 62.0, 528.0, 356.0, tint(BG, 242));
    outline_rect(56.0, 62.0, 528.0, 356.0, CYAN);
    fill_rect(56.0, 62.0, 528.0, 2.0, tint(CYAN, 200));
    fill_rect(56.0, 62.0, 3.0, 356.0, tint(MAGENTA, 110));

    text_centered("裂隙增幅", 320.0, 74, 24, CYAN);
    text_centered("选一项装进本轮构筑，同类可叠加", 320.0, 104, 12, tint(MUTED, 210));

    let offered = game.boon_choices.len().max(1) as f32;
    let row_width = offered * 168.0 - 16.0;
    let first_x = 320.0 - row_width / 2.0;
    for (index, kind) in game.boon_choices.iter().enumerate() {
        let selected = index == game.boon_cursor;
        let x = first_x + index as f32 * 168.0;
        let y = 130.0;
        let w = 152.0;
        let h = 218.0;
        let (r, g, b) = kind.color();
        let color = Color { r, g, b, a: 255 };
        let level = game.boon(*kind);

        fill_rect(x, y, w, h, tint(PANEL, if selected { 255 } else { 228 }));
        outline_rect(x, y, w, h, if selected { color } else { tint(GRID, 220) });
        if selected {
            fill_rect(x, y, w, 2.0, tint(color, 230));
            fill_rect(x, y + h - 3.0, w, 3.0, tint(color, 130));
        }

        boon_sigil(x + w / 2.0, y + 44.0, *kind, color);
        text_centered(kind.label(), x + w / 2.0, (y + 74.0) as i32, 14, color);

        // 等级：当前 → 下一级，下面再用方块标出上限
        let next = (level + 1).min(kind.max());
        let lv_text = format!("Lv {} → {}", level, next);
        text_centered(&lv_text, x + w / 2.0, (y + 96.0) as i32, 12, tint(MUTED, 220));
        let max = kind.max();
        let pip = 7.0;
        let total = max as f32 * (pip + 2.0) - 2.0;
        for k in 0..max {
            let px = x + w / 2.0 - total / 2.0 + k as f32 * (pip + 2.0);
            let filled = k < level;
            let now = k == level;
            fill_rect(
                px,
                y + 114.0,
                pip,
                5.0,
                if filled {
                    color
                } else if now {
                    tint(color, 120)
                } else {
                    tint(MUTED, 110)
                },
            );
        }

        fill_rect(x + 18.0, y + 132.0, w - 36.0, 1.0, tint(GRID, 190));
        text_centered(kind.detail(), x + w / 2.0, (y + 146.0) as i32, 12, TEXT);
        text_centered(kind.flavour(), x + w / 2.0, (y + 166.0) as i32, 12, tint(MUTED, 185));

        if selected {
            fill_rect(x + 24.0, y + h - 32.0, w - 48.0, 1.0, tint(color, 90));
            text_centered("A 装入", x + w / 2.0, (y + h - 22.0) as i32, 12, YELLOW);
        }
    }

    text_centered("←/→ 选择    A 确认", 320.0, 386, 12, tint(MUTED, 225));
}

unsafe fn shop_icon(cx: f32, cy: f32, item: game::ShopItem, color: Color) {
    let c = Vec2 { x: cx, y: cy };
    match item {
        game::ShopItem::Heal => {
            fill_rect(cx - 2.0, cy - 9.0, 4.0, 18.0, color);
            fill_rect(cx - 9.0, cy - 2.0, 18.0, 4.0, color);
        }
        game::ShopItem::Shield => {
            raylib_sys::DrawPoly(c, 6, 9.0, 90.0, color);
            raylib_sys::DrawPoly(c, 6, 5.0, 90.0, tint(DARK, 220));
        }
        game::ShopItem::Power => {
            fill_rect(cx - 1.5, cy - 8.0, 3.0, 13.0, color);
            raylib_sys::DrawTriangle(
                Vec2 { x: cx, y: cy - 11.0 },
                Vec2 { x: cx - 6.0, y: cy - 3.0 },
                Vec2 { x: cx + 6.0, y: cy - 3.0 },
                color,
            );
            fill_rect(cx - 6.0, cy + 6.0, 12.0, 2.0, color);
        }
        game::ShopItem::Boon => {
            fill_rect(cx - 8.0, cy - 8.0, 16.0, 16.0, tint(color, 60));
            outline_rect(cx - 8.0, cy - 8.0, 16.0, 16.0, color);
            fill_rect(cx - 4.0, cy - 4.0, 8.0, 8.0, color);
        }
    }
}

unsafe fn draw_shop(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 198));

    fill_rect(52.0, 58.0, 536.0, 360.0, tint(BG, 246));
    outline_rect(52.0, 58.0, 536.0, 360.0, GREEN);
    fill_rect(52.0, 58.0, 536.0, 2.0, tint(GREEN, 200));
    fill_rect(52.0, 58.0, 3.0, 360.0, tint(MAGENTA, 110));

    text_centered("残响补给站", 320.0, 70, 24, GREEN);
    text_centered("站台的最后一台售货机还亮着", 320.0, 100, 12, tint(MUTED, 200));
    let purse = format!("数据币 {}", game.coins);
    let pw = text_width(&purse, 12);
    text(&purse, 572 - pw as i32, 74, 12, ORANGE);

    for (index, entry) in game.shop.iter().enumerate() {
        let y = 122.0 + index as f32 * 46.0;
        let selected = index == game.shop_cursor;
        fill_rect(
            68.0,
            y,
            504.0,
            40.0,
            if selected {
                tint(GREEN, 22)
            } else {
                tint(DARK, 120)
            },
        );
        if selected {
            fill_rect(68.0, y, 3.0, 40.0, GREEN);
            fill_rect(569.0, y, 3.0, 40.0, tint(GREEN, 120));
        }

        let affordable = game.coins >= entry.item.price();
        let tint_color = if entry.sold {
            tint(MUTED, 150)
        } else if affordable {
            TEXT
        } else {
            tint(RED, 210)
        };
        shop_icon(
            92.0,
            y + 20.0,
            entry.item,
            if entry.sold { tint(MUTED, 140) } else { GREEN },
        );
        text(entry.item.label(), 116, y as i32 + 8, 12, tint_color);
        text(entry.item.detail(), 116, y as i32 + 24, 12, tint(MUTED, 200));

        if entry.sold {
            text("已售出", 460, y as i32 + 8, 12, tint(MUTED, 170));
        } else {
            let price = format!("{} 币", entry.item.price());
            let w = text_width(&price, 12);
            text(
                &price,
                552 - w as i32,
                y as i32 + 12,
                12,
                if affordable { ORANGE } else { tint(RED, 200) },
            );
        }
    }

    // 离开行
    let y = 122.0 + game.shop.len() as f32 * 46.0;
    fill_rect(68.0, y - 3.0, 504.0, 1.0, tint(GRID, 170));
    let selected = game.shop_cursor >= game.shop.len();
    fill_rect(
        68.0,
        y,
        504.0,
        40.0,
        if selected { tint(CYAN, 20) } else { tint(DARK, 100) },
    );
    if selected {
        fill_rect(68.0, y, 3.0, 40.0, CYAN);
    }
    outline_rect(68.0, y, 504.0, 40.0, tint(if selected { CYAN } else { GRID }, 160));
    text("离开商店", 116, y as i32 + 8, 12, if selected { YELLOW } else { TEXT });
    text("出口已开启", 116, y as i32 + 24, 12, tint(MUTED, 195));
    text_centered("A 购买    B 离开", 320.0, 378, 12, tint(MUTED, 225));
}


/// Small sigil per node kind, drawn with the same primitives as the rest of
/// the UI so the fork cards stay pixel-clean at 640x480.
unsafe fn route_icon(cx: f32, cy: f32, kind: NodeKind, color: Color) {
    fill_circle(cx, cy, 21.0, tint(color, 24));
    let c = Vec2 { x: cx, y: cy };
    match kind {
        NodeKind::Combat => {
            raylib_sys::DrawCircleLines(cx as c_int, cy as c_int, 11.0, color);
            fill_rect(cx - 16.0, cy - 1.0, 32.0, 2.0, tint(color, 180));
            fill_rect(cx - 1.0, cy - 16.0, 2.0, 32.0, tint(color, 180));
            fill_rect(cx - 2.0, cy - 2.0, 4.0, 4.0, color);
        }
        NodeKind::Boon => {
            raylib_sys::DrawPoly(c, 4, 14.0, 45.0, color);
            raylib_sys::DrawPoly(c, 4, 8.0, 45.0, tint(DARK, 235));
            raylib_sys::DrawPoly(c, 4, 3.0, 45.0, color);
        }
        NodeKind::Shop => {
            fill_rect(cx - 13.0, cy - 12.0, 26.0, 24.0, tint(color, 55));
            outline_rect(cx - 13.0, cy - 12.0, 26.0, 24.0, color);
            fill_rect(cx - 9.0, cy - 8.0, 18.0, 3.0, color);
            fill_rect(cx - 9.0, cy - 1.0, 7.0, 9.0, tint(color, 205));
            fill_rect(cx + 2.0, cy - 1.0, 7.0, 9.0, tint(color, 120));
        }
        NodeKind::Risk => {
            raylib_sys::DrawTriangle(
                Vec2 { x: cx, y: cy - 14.0 },
                Vec2 { x: cx - 14.0, y: cy + 11.0 },
                Vec2 { x: cx + 14.0, y: cy + 11.0 },
                tint(color, 70),
            );
            fill_rect(cx - 2.0, cy - 6.0, 4.0, 10.0, color);
            fill_rect(cx - 2.0, cy + 6.0, 4.0, 4.0, color);
        }
        NodeKind::Elite => {
            raylib_sys::DrawCircleLines(cx as c_int, cy as c_int, 13.0, color);
            raylib_sys::DrawCircleLines(cx as c_int, cy as c_int, 6.0, tint(color, 150));
            for i in 0..4 {
                let angle = i as f32 * 1.5708 + 0.785;
                let dx = angle.cos() * 16.0;
                let dy = angle.sin() * 16.0;
                fill_rect(cx + dx - 1.5, cy + dy - 1.5, 3.0, 3.0, color);
            }
        }
        NodeKind::Boss => {
            // 首领：带角的三瓣冠，中间一只眼。
            for k in -1..=1 {
                let ox = k as f32 * 9.0;
                let h = if k == 0 { 18.0 } else { 13.0 };
                raylib_sys::DrawTriangle(
                    Vec2 { x: cx + ox, y: cy - h },
                    Vec2 { x: cx + ox - 5.0, y: cy + 2.0 },
                    Vec2 { x: cx + ox + 5.0, y: cy + 2.0 },
                    tint(color, if k == 0 { 235 } else { 150 }),
                );
            }
            fill_rect(cx - 14.0, cy + 2.0, 28.0, 3.0, color);
            fill_circle(cx, cy + 9.0, 3.0, color);
        }
    }
}

/// The pitch on each fork card: one line of what it is, two lines of why.
fn route_copy(kind: NodeKind) -> (&'static str, [&'static str; 2], &'static str) {
    match kind {
        NodeKind::Combat => (
            "两到八波，末波双精英",
            ["稳定的数据币掉落", "不冒险，也不打折"],
            "稳妥",
        ),
        NodeKind::Boon => (
            "三选一，装进构筑",
            ["同类可以叠加", "改的是手感"],
            "成长",
        ),
        NodeKind::Shop => (
            "换血、护盾、伤害",
            ["有余币才值得停", "也可空手离开"],
            "补给",
        ),
        NodeKind::Risk => (
            "护盾剥离，每波带精英",
            ["数据币双倍结算", "白送一层增幅"],
            "风险",
        ),
        NodeKind::Elite => (
            "三个精英收尾",
            ["决定评级与残响", "没有第二次机会"],
            "决战",
        ),
        NodeKind::Boss => (
            "一位首领，一条血槽",
            ["有招式，也有破绽", "打完就是结算"],
            "首领",
        ),
    }
}

unsafe fn draw_route(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 196));

    fill_rect(56.0, 50.0, 528.0, 346.0, tint(BG, 246));
    outline_rect(56.0, 50.0, 528.0, 346.0, CYAN);
    fill_rect(56.0, 50.0, 528.0, 2.0, tint(CYAN, 200));
    fill_rect(56.0, 50.0, 3.0, 346.0, tint(MAGENTA, 110));

    text_centered("选择路线", 320.0, 60, 24, CYAN);
    text_centered("裂隙分叉 · 走哪条，这一轮就是哪种形状", 320.0, 100, 12, tint(MUTED, 205));

    let next = (game.node_index + 1).min(NODE_COUNT - 1);
    let slot = game::ROUTE_SLOTS[next];

    for index in 0..2 {
        let kind = slot.options[index];
        let color = node_color(kind);
        let selected = index == game.route_cursor;
        let x = 92.0 + index as f32 * 240.0;
        let y = 124.0;
        let w = 216.0;
        let h = 204.0;
        let (detail, perks, tag) = route_copy(kind);

        fill_rect(x, y, w, h, tint(PANEL, if selected { 255 } else { 226 }));
        outline_rect(x, y, w, h, if selected { color } else { tint(GRID, 220) });
        if selected {
            fill_rect(x, y, w, 3.0, tint(color, 230));
            fill_rect(x, y + h - 3.0, w, 3.0, tint(color, 120));
        }

        route_icon(x + w / 2.0, y + 44.0, kind, color);

        let tag_w = text_width(tag, 12) + 12.0;
        let tag_x = x + w - tag_w - 10.0;
        fill_rect(tag_x, y + 10.0, tag_w, 18.0, tint(color, 30));
        outline_rect(tag_x, y + 10.0, tag_w, 18.0, tint(color, 110));
        text(tag, (tag_x + 6.0) as i32, (y + 13.0) as i32, 12, color);

        text_centered(kind.label(), x + w / 2.0, (y + 70.0) as i32, 16, color);
        fill_rect(x + 20.0, y + 96.0, w - 40.0, 1.0, tint(GRID, 190));
        text_centered(detail, x + w / 2.0, (y + 106.0) as i32, 12, TEXT);
        for (i, line) in perks.iter().enumerate() {
            let ly = (y + 128.0 + i as f32 * 18.0) as i32;
            fill_rect(x + 26.0, (ly + 7) as f32, 4.0, 4.0, tint(color, 200));
            text(line, x as i32 + 38, ly, 12, tint(MUTED, 225));
        }

        if selected {
            fill_rect(x + 30.0, y + h - 36.0, w - 60.0, 1.0, tint(color, 90));
            text_centered("A 进入", x + w / 2.0, (y + h - 28.0) as i32, 12, YELLOW);
        }
    }

    let summary = format!(
        "当前构筑  增幅 {} 层 · 数据币 {} · 击杀 {}",
        game.boon_total(),
        game.coins,
        game.kills
    );
    text_centered(&summary, 320.0, 342, 12, tint(MUTED, 215));
    text_centered("←/→ 选择    A 确认", 320.0, 366, 12, tint(MUTED, 225));
}

unsafe fn draw_settlement(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 182));

    let accent = if game.cleared { CYAN } else { MAGENTA };
    fill_rect(70.0, 64.0, 500.0, 352.0, tint(BG, 246));
    outline_rect(70.0, 64.0, 500.0, 352.0, accent);
    fill_rect(70.0, 64.0, 500.0, 2.0, tint(accent, 190));
    fill_rect(70.0, 64.0, 3.0, 352.0, tint(MAGENTA, 110));

    if game.cleared {
        text_centered("裂隙已通关", 320.0, 78, 24, CYAN);
    } else {
        text_centered("信号中断", 320.0, 78, 24, MAGENTA);
    }
    fill_rect(150.0, 110.0, 340.0, 1.0, tint(GRID, 200));

    // 评级：左侧一块方牌，字母越大越靠上
    let rank = game.rank();
    let rank_color = match rank {
        "S" => YELLOW,
        "A" => CYAN,
        "B" => GREEN,
        _ => MUTED,
    };
    fill_rect(98.0, 128.0, 96.0, 96.0, tint(DARK, 220));
    outline_rect(98.0, 128.0, 96.0, 96.0, tint(rank_color, 200));
    fill_rect(98.0, 128.0, 96.0, 2.0, tint(rank_color, 220));
    text_centered(rank, 146.0, 138, 40, rank_color);
    text_centered("评级", 146.0, 200, 12, tint(MUTED, 210));

    // 明细：构筑与货币也进结算，方便判断这一轮是被什么推着走的
    let rows = [
        ("战斗", format!("{} 场", game.rooms_cleared)),
        ("击杀", game.kills.to_string()),
        ("最高连击", format!("×{}", game.best_combo)),
        ("增幅", format!("{} 层", game.boon_total())),
        ("数据币", game.coins_earned.to_string()),
        ("受伤", if game.no_hit { "无伤".to_string() } else { "有".to_string() }),
        ("残响", format!("+{}", game.echoes_gained)),
        ("已存", game.save.echoes.to_string()),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 128 + i as i32 * 27;
        text(label, 228, y, 12, tint(MUTED, 220));
        let color = match *label {
            "残响" => GREEN,
            "数据币" => ORANGE,
            "受伤" if game.no_hit => YELLOW,
            _ => TEXT,
        };
        let w = text_width(value, 12);
        text(value, 546 - w as i32, y, 12, color);
        fill_rect(228.0, (y + 17) as f32, 320.0, 1.0, tint(GRID, 105));
    }

    text_centered("按 A 返回残响站", 320.0, 376, 12, ORANGE);
}

unsafe fn draw_paused(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 178));
    fill_rect(140.0, 108.0, 360.0, 272.0, tint(BG, 248));
    outline_rect(140.0, 108.0, 360.0, 272.0, CYAN);
    fill_rect(140.0, 108.0, 360.0, 2.0, tint(CYAN, 190));
    text_centered("已暂停", 320.0, 122, 24, CYAN);
    fill_rect(200.0, 154.0, 240.0, 1.0, tint(GRID, 200));

    let rows = [
        (
            "节点",
            format!("{}/{}  {}", game.node_index + 1, NODE_COUNT, game.node_kind.label()),
        ),
        ("房间", game.room_name().to_string()),
        (
            "波次",
            if game.node_kind.is_combat() {
                format!("{}/{}", game.wave, game.wave_total)
            } else {
                "—".to_string()
            },
        ),
        ("击杀", game.kills.to_string()),
        ("最高连击", format!("×{}", game.best_combo)),
        ("增幅", format!("{} 层", game.boon_total())),
        ("数据币", game.coins.to_string()),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 166 + i as i32 * 23;
        text(label, 178, y, 12, tint(MUTED, 220));
        let w = text_width(value, 12);
        text(value, 462 - w as i32, y, 12, TEXT);
    }

    text_centered("按 P 继续", 320.0, 336, 12, YELLOW);
    text_centered("关闭窗口返回启动器", 320.0, 358, 12, tint(MUTED, 210));
}

fn read_input(input: &mut Input, time: f64) -> InputState {
    let frame = input.read(time, false);
    let held = |button: Button| frame.mapped.down(button);
    let pressed = |button: Button| frame.presses[button as usize];
    InputState {
        left: held(Button::Left),
        right: held(Button::Right),
        up: held(Button::Up),
        down: held(Button::Down),
        up_pressed: pressed(Button::Up),
        down_pressed: pressed(Button::Down),
        left_pressed: pressed(Button::Left),
        right_pressed: pressed(Button::Right),
        jump: pressed(Button::A),
        fire: held(Button::B),
        dash: held(Button::Down) && pressed(Button::B),
        skill: pressed(Button::X),
        confirm: pressed(Button::A),
        pause: pressed(Button::Start),
    }
}

/// Every scene in one place, so the bench can draw whatever the state says.
unsafe fn draw_current(game: &Game) {
    match game.scene {
        Scene::Station => draw_station(game),
        Scene::Combat => draw_combat(game),
        Scene::Boon => draw_boon_choice(game),
        Scene::Shop => draw_shop(game),
        Scene::Route => draw_route(game),
        Scene::Settlement => draw_settlement(game),
        Scene::Paused => draw_paused(game),
    }
}

/// A late-run loadout: high rate of fire plus every stacking boon maxed, so
/// the bench measures the busiest frame the game can actually produce.
fn arm_fight(game: &mut Game) {
    game.start_run();
    game.weapon = WeaponKind::Storm;
    game.boons[BoonKind::Split.index()] = 3;
    game.boons[BoonKind::Rapid.index()] = 5;
    game.boons[BoonKind::Pierce.index()] = 3;
    game.boons[BoonKind::Power.index()] = 5;
    game.player.max_hp = 999;
    game.player.hp = 999;
    game.player.shield_cap = 9;
    game.player.shield = 9;
}

/// Keep the fight loaded: refill empty slots, restart the room once it is
/// cleared, and never let the player die mid-measurement.
fn keep_fight(game: &mut Game) {
    if game.room_cleared {
        // A cleared room stops spawning, so a long bench would drift into an
        // empty stage.  Reloading keeps the load at a real fight's level.
        arm_fight(game);
    }
    game.player.hp = game.player.max_hp;
    game.player.invuln = 9.0;

    let mut guard = 0;
    while game.enemies.iter().filter(|enemy| enemy.hp > 0).count() < 16 && guard < 24 {
        let live = game.enemies.len();
        let kind = EnemyKind::ALL[(live + guard) % EnemyKind::ALL.len()];
        let x = 96.0 + ((live * 47 + guard * 13) % 420) as f32;
        let floor = if kind.is_flying() { 320.0 } else { 424.0 };
        let mut enemy = Enemy::new(kind, x, floor);
        // Already materialised: the bench wants steady state, not the pop-in.
        enemy.spawn_fx = 0.0;
        game.enemies.push(enemy);
        guard += 1;
    }
    // Corpses linger until the wave ends, which is realistic but unbounded.
    if game.enemies.len() > 64 {
        game.enemies.retain(|enemy| enemy.hp > 0);
    }
}

fn bench_report(label: &str, samples: &mut Vec<f32>) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let avg = samples.iter().sum::<f32>() / samples.len() as f32;
    let p50 = samples[samples.len() / 2];
    let p95 = samples[(samples.len() * 95 / 100).min(samples.len() - 1)];
    let max = samples[samples.len() - 1];
    // Sub-millisecond work reads as 0.00 ms, so this reports microseconds.
    println!(
        "  {label:<6} avg {:7.1} us   p50 {:7.1}   p95 {:7.1}   max {:7.1}   -> {:6.0} fps",
        avg * 1000.0,
        p50 * 1000.0,
        p95 * 1000.0,
        max * 1000.0,
        1000.0 / avg.max(0.000_001)
    );
    avg
}

/// Paced pass: lock to `target` fps and check the frame rate actually holds.
/// A p99 above ~135% of the budget means the machine cannot feed that display.
fn bench_paced(game: &mut Game, target: i32, seconds: f32) {
    let step = 1.0 / 60.0;
    let input = InputState {
        fire: true,
        ..InputState::default()
    };
    unsafe { raylib_sys::SetTargetFPS(target) };

    arm_fight(game);

    // Warm up at the target rate so the pacing loop starts in steady state.
    for _ in 0..(target.clamp(60, 240) / 4 + 30) {
        keep_fight(game);
        game.update(step, input);
        unsafe {
            raylib_sys::BeginDrawing();
            draw_current(game);
            raylib_sys::EndDrawing();
        }
    }

    let budget = 1000.0 / target as f32;
    let mut samples: Vec<f32> = Vec::new();
    let mut worst: f32 = 0.0;
    let deadline = Instant::now() + Duration::from_secs_f32(seconds);
    while Instant::now() < deadline {
        let t = Instant::now();
        keep_fight(game);
        game.update(step, input);
        unsafe {
            raylib_sys::BeginDrawing();
            draw_current(game);
            raylib_sys::EndDrawing();
        }
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        worst = worst.max(ms);
        samples.push(ms);
    }

    let avg = samples.iter().sum::<f32>() / samples.len() as f32;
    let mut sorted = samples.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p99 = sorted[(sorted.len() * 99 / 100).min(sorted.len() - 1)];
    let achieved = 1000.0 / avg.max(0.001);
    let verdict = if p99 <= budget * 1.35 {
        "holds"
    } else if avg <= budget * 1.35 {
        "holds, with spikes"
    } else {
        "cannot keep up"
    };
    println!(
        "  lock {target:>3} Hz  real {achieved:6.1} fps   avg {avg:5.2} / {budget:5.2} ms   p99 {p99:5.2} ms   worst {worst:5.2} ms   {verdict}"
    );
}

/// Fixed-step bench.  Logic is timed on its own and again inside a drawn
/// frame, so the difference is the render cost.  No sleep, no vsync: the
/// number reported is the ceiling, not the 60 fps cap.
fn bench_scene(game: &mut Game, frames: usize, label: &str, fight: bool) {
    let step = 1.0 / 60.0;
    let input = InputState {
        fire: fight,
        ..InputState::default()
    };

    if fight {
        arm_fight(game);
    } else {
        game.scene = Scene::Station;
        game.enemies.clear();
        game.bullets.clear();
        game.particles.clear();
    }

    // Warm-up: shot pattern, particles and sprite animation settle first.
    for _ in 0..120 {
        if fight {
            keep_fight(game);
        }
        game.update(step, input);
        unsafe {
            raylib_sys::BeginDrawing();
            draw_current(game);
            raylib_sys::EndDrawing();
        }
    }

    let mut logic = Vec::with_capacity(frames);
    for _ in 0..frames {
        if fight {
            keep_fight(game);
        }
        let t = Instant::now();
        game.update(step, input);
        logic.push(t.elapsed().as_secs_f32() * 1000.0);
    }

    let mut full = Vec::with_capacity(frames);
    for _ in 0..frames {
        let t = Instant::now();
        if fight {
            keep_fight(game);
        }
        game.update(step, input);
        unsafe {
            raylib_sys::BeginDrawing();
            draw_current(game);
            raylib_sys::EndDrawing();
        }
        full.push(t.elapsed().as_secs_f32() * 1000.0);
    }

    let bullets = game.bullets.iter().filter(|bullet| bullet.active).count();
    println!(
        "[bench] {label}  x{frames}  enemies {}  bullets {bullets}  particles {}",
        game.enemies.len(),
        game.particles.len()
    );
    let logic_avg = bench_report("logic", &mut logic);
    let frame_avg = bench_report("frame", &mut full);
    let render = (frame_avg - logic_avg).max(0.0);
    let budget = 1000.0 / 60.0;
    println!(
        "        render {render:5.2} ms ({:.0}% of the frame)   budget {budget:.2} ms   headroom {:.2} ms\n",
        render / frame_avg.max(0.001) * 100.0,
        (budget - frame_avg).max(0.0)
    );
}

fn main() {
    let title = CString::new("霓虹裂隙 V2").unwrap();
    unsafe {
        raylib_sys::InitWindow(SCREEN_W, SCREEN_H, title.as_ptr());
        raylib_sys::SetTargetFPS(60);
        let _ = ASSETS.set(Assets {
            ui: UiFont::load(),
            sprites: SpriteBank::load(),
            backgrounds: backgrounds::BackgroundBank::load(),
        });
    }

    let mut game = Game::new(save::load());
    // Reseed the room cosmetics from the wall clock, so a fresh launch
    // reshuffles the platform shapes instead of repeating the same layout.
    // The gameplay rolls stay deterministic, which keeps the tests and the
    // benchmark reproducible.
    let layout_seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|span| span.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    game.reseed_layout(layout_seed);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--bench") {
        let frames: usize = args
            .get(1)
            .and_then(|value| value.parse().ok())
            .unwrap_or(900);
        println!(
            "neon-rift-v2 bench: window {SCREEN_W}x{SCREEN_H}, maxed build, 16 per wave (up to ~37 alive)"
        );
        println!("pass 1: locked frame rates (does the display hold?)");

        // Same load, four display rates.  This is the question a player
        // actually asks: can my monitor be fed, and with what headroom?
        for target in [60, 120, 144, 240] {
            bench_paced(&mut game, target, 1.5);
        }

        println!("\npass 2: frame cap unlocked (where is the ceiling?)");
        unsafe { raylib_sys::SetTargetFPS(0) };
        bench_scene(&mut game, frames, "station", false);
        bench_scene(&mut game, frames, "combat", true);
        unsafe {
            println!("raylib GetFPS() during the last pass: {}", raylib_sys::GetFPS());
            raylib_sys::CloseWindow();
            if let Some(assets) = ASSETS.get() {
                assets.ui.unload();
                assets.sprites.unload();
                assets.backgrounds.unload();
            }
        }
        return;
    }

    if args.first().map(String::as_str) == Some("--capture") {
        let scene = args.get(1).map(String::as_str).unwrap_or("combat");
        let path = args.get(2).cloned().unwrap_or_else(|| "capture.png".to_string());
        match scene {
            "station" => {
                game.toast.clear();
                game.toast_timer = 0.0;
                game.save.echoes = 64;
                game.save.runs = 7;
                game.save.best_room = 2;
                game.save.vitality = 1;
                game.save.damage = 1;
                game.save.dash = 1;
                game.station_choice = StationChoice::Damage;
            }
            "gate" => {
                game.start_run();
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.gate_open = true;
                game.room_cleared = true;
                game.rooms_cleared = 1;
                game.kills = 3;
                game.player.rect.x = 560.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.weapon = WeaponKind::Rail;
                game.toast = "房间已清空".into();
                game.toast_timer = 2.0;
            }
            "shots" => {
                // One row of every projectile style, so the silhouettes can be
                // compared side by side in a single capture.
                game.start_run();
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.bullets.clear();
                for (i, kind) in WeaponKind::ALL.iter().enumerate() {
                    game.bullets.push(game::Bullet {
                        active: true,
                        x: 62.0 + i as f32 * 58.0,
                        y: 210.0,
                        vx: 210.0,
                        vy: 0.0,
                        life: 9.0,
                        friendly: true,
                        damage: 1,
                        style: kind.style(),
                        pierce: 0,
                    });
                }
                game.bullets.push(game::Bullet {
                    active: true,
                    x: 250.0,
                    y: 300.0,
                    vx: 210.0,
                    vy: 0.0,
                    life: 9.0,
                    friendly: false,
                    damage: 1,
                    style: 255,
                    pierce: 0,
                });
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "fire" => {
                // Character plus live projectiles at hand height: checks that the
                // shots leave from the right place with no gun drawn on the body.
                game.start_run();
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.bullets.clear();
                game.player.rect.x = 150.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.facing = 1.0;
                game.player.aim_x = 1.0;
                game.player.aim_y = 0.0;
                for (i, kind) in WeaponKind::ALL.iter().enumerate() {
                    game.bullets.push(game::Bullet {
                        active: true,
                        x: 230.0 + i as f32 * 34.0,
                        y: 376.0,
                        vx: 260.0,
                        vy: 0.0,
                        life: 9.0,
                        friendly: true,
                        damage: 1,
                        style: kind.style(),
                        pierce: 0,
                    });
                }
            }
            "wave" => {
                // Full 16-monster wave plus the two elites, for checking crowd
                // readability and the violet elite tint.
                game.start_run();
                game.enemies.clear();
                game.wave = game.wave_total - 1;
                game.start_wave();
                // Let the swarm close in, so the capture is the real fight and
                // not just the spawn layout.
                game.player.facing = 1.0;
                // Soften the trash so the capture shows a real kill chain
                // instead of one lucky hit.
                for enemy in &mut game.enemies {
                    if !enemy.elite {
                        enemy.hp = 1;
                    }
                }
                for _ in 0..110 {
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            fire: true,
                            ..InputState::default()
                        },
                    );
                }
            }
            "drops" => {
                // All six drops beside one weapon pickup: the size relation is
                // the whole point (loot sits at 80% of a gun icon).
                game.start_run();
                game.enemies.clear();
                game.pickups.clear();
                game.drops.clear();
                for (i, kind) in game::DropKind::ALL.iter().enumerate() {
                    let x = 26.0 + i as f32 * 66.0;
                    game.drops.push(game::Drop::new(*kind, x, 398.0));
                }
                // One gun at the end of the row, for an honest size comparison.
                game.pickups.push(game::Pickup {
                    active: true,
                    kind: WeaponKind::Pulse,
                    rect: game::Rect::new(414.0, 398.0, 30.0, 30.0),
                    phase: 0.0,
                });
                game.player.rect.x = 476.0;
                // Show the pickup toast so the Chinese glyphs get checked too.
                game.toast = format!("拾取：{}", game::DropKind::Cell.label());
                game.toast_timer = 3.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "room2" => {
                game.start_run();
                game.preview_room(1);
            }
            "room3" => {
                game.start_run();
                game.preview_room(2);
            }
            // One scene per painted room, for checking the sheets and their
            // weather layers side by side.
            "room4" => {
                game.start_run();
                game.preview_room(3);
            }
            "room5" => {
                game.start_run();
                game.preview_room(4);
            }
            "room6" => {
                game.start_run();
                game.preview_room(5);
            }
            "room7" => {
                game.start_run();
                game.preview_room(6);
            }
            other if other.starts_with("weather") => {
                // One frame per room, advanced to a moment where that room's
                // weather layer is doing something.
                let index = other
                    .chars()
                    .last()
                    .and_then(|c| c.to_digit(10))
                    .unwrap_or(1) as usize;
                let index = index.saturating_sub(1).min(backgrounds::BG_COUNT - 1);
                game.start_run();
                game.preview_room(index);
                // Rain needs time to fall, embers need time to rise.
                game.time = 2.0 + index as f32 * 0.7;
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.enemies.clear();
                game.gate_open = false;
                game.room_cleared = false;
            }
            "settlement" => {
                game.start_run();
                game.preview_room(ROOM_COUNT - 1);
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.gate_open = true;
                game.room_cleared = true;
                game.scene = Scene::Settlement;
                game.cleared = true;
                game.kills = 24;
                game.best_combo = 18;
                game.no_hit = true;
                game.rooms_cleared = MAX_ROOMS_PER_RUN as usize;
                game.echoes_gained = 58;
                game.coins_earned = 96;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Split.index()] = 1;
                game.boons[BoonKind::Aegis.index()] = 1;
                game.save.echoes = 132;
                game.save.runs = 7;
                game.save.best_room = MAX_ROOMS_PER_RUN;
            }
            "spawn" => {
                // First frame of a wave: every monster still wearing its
                // arrival ring.
                game.start_run();
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "combo" => {
                // Locked chain state, for reading the combo readout in a still.
                game.start_run();
                game.player.rect.x = 120.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.kills = 23;
                game.combo = 12;
                game.best_combo = 12;
                game.combo_timer = 1.2;
                game.bonus_echoes = 6;
                game.player.skill_cd = 5.4;
                game.player.dash_cd = 0.7;
                game.player.hp = 3;
                game.player.shield = 2;
            }
            "paused" => {
                game.start_run();
                game.kills = 7;
                game.best_combo = 9;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Rapid.index()] = 1;
                game.coins = 21;
                game.scene = Scene::Paused;
            }
            "route" => {
                // Fork picker: first gate cleared, both destinations on screen.
                game.start_run();
                game.kills = 19;
                game.coins = 22;
                game.rooms_cleared = 1;
                game.boons[BoonKind::Power.index()] = 1;
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.enemies.clear();
                game.gate_open = true;
                game.room_cleared = true;
                game.scene = Scene::Route;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "route2" => {
                // Second fork (补给 vs 增幅) on the mid-run theme.
                game.start_run();
                game.rooms_cleared = 2;
                game.kills = 41;
                game.coins = 34;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Rapid.index()] = 1;
                game.load_node(2);
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.enemies.clear();
                game.gate_open = true;
                game.room_cleared = true;
                game.scene = Scene::Route;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "route3" => {
                // Last fork (补给 vs 风险) in the core chamber.
                game.start_run();
                game.route[1] = NodeKind::Risk;
                game.route_chosen[1] = true;
                game.rooms_cleared = 3;
                game.kills = 63;
                game.coins = 52;
                game.boons[BoonKind::Power.index()] = 3;
                game.boons[BoonKind::Split.index()] = 1;
                game.boons[BoonKind::Aegis.index()] = 1;
                game.load_node(4);
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.enemies.clear();
                game.gate_open = true;
                game.room_cleared = true;
                game.scene = Scene::Route;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "boss" | "boss1" | "boss2" | "boss3" | "boss4" | "boss5" => {
                // The finale on arrival: gauge, palette and the wind-up tell
                // instead of a neutral idle frame.
                let index = scene
                    .chars()
                    .last()
                    .and_then(|c| c.to_digit(10))
                    .unwrap_or(1) as usize;
                let index = index.saturating_sub(1).min(BossKind::ALL.len() - 1);
                game.start_run();
                game.boss = BossKind::ALL[index];
                game.boss_variant = (index as u32 * 47 + 3) % BOSS_VARIANT_COUNT;
                game.route_chosen[NODE_COUNT - 1] = true;
                game.route[NODE_COUNT - 1] = NodeKind::Boss;
                game.coins = 64;
                game.kills = 48;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Aegis.index()] = 1;
                game.load_node(NODE_COUNT - 1);
                game.toast.clear();
                game.toast_timer = 0.0;
                game.player.rect.x = 96.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                if let Some(boss) = game.enemies.iter_mut().find(|enemy| enemy.is_boss()) {
                    boss.spawn_fx = 0.0;
                    boss.boss_timer = 0.30;
                    boss.fire_timer = 1.2;
                    boss.phase = 4.0;
                }
            }
            "palette" => {
                // Three palettes of one boss, same pose: the recolour has to
                // change hue without flattening the sheet's own shading.
                game.start_run();
                game.enemies.clear();
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                for (i, variant) in [3u32, 61, 140].iter().enumerate() {
                    let mut boss = Enemy::new_boss(BossKind::Bell, 96.0 + i as f32 * 224.0, *variant);
                    boss.spawn_fx = 0.0;
                    boss.phase = 0.0;
                    boss.hp = boss.max_hp;
                    game.enemies.push(boss);
                }
                game.gate_open = false;
                game.room_cleared = false;
                game.toast.clear();
                game.toast_timer = 0.0;
            }
            "risk" => {
                // Risk node on arrival: shield gone, elite mixed into wave one.
                game.start_run();
                game.route[1] = NodeKind::Risk;
                game.route_chosen[1] = true;
                game.coins = 30;
                game.boons[BoonKind::Power.index()] = 1;
                game.load_node(1);
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "boon" => {
                // Rest node: three cards, mid-run build already partly built.
                game.start_run();
                game.kills = 34;
                game.combo = 0;
                game.coins = 18;
                game.rooms_cleared = 1;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Rapid.index()] = 1;
                game.load_node(1);
                game.toast.clear();
                game.toast_timer = 0.0;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "shop" => {
                game.start_run();
                game.rooms_cleared = 1;
                game.coins = 26;
                game.coins_earned = 41;
                game.boons[BoonKind::Power.index()] = 1;
                game.load_node(3);
                game.shop_cursor = 2;
                game.player.hp = 4;
                game.toast.clear();
                game.toast_timer = 0.0;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "elite" => {
                // Climax node: three violet elites plus escort, fresh arrivals.
                game.start_run();
                game.rooms_cleared = 2;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Split.index()] = 1;
                game.coins = 34;
                game.load_node(NODE_COUNT - 1);
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            other if other.starts_with("hero") => {
                // hero1..hero7: a combat frame with that character selected,
                // used to check every sheet's anchor against the floor.
                game.start_run();
                let idx: usize = other[4..].parse().unwrap_or(1);
                game.hero = idx.saturating_sub(1).min(actor_frames::HERO_COUNT - 1);
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.vx = 120.0;
            }
            _ => game.start_run(),
        }
        game.player.invuln = 0.0;
        unsafe {
            for _ in 0..4 {
                raylib_sys::BeginDrawing();
                if scene.starts_with("anim") {
                    let offset = scene
                        .split_once(':')
                        .and_then(|(_, value)| value.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    draw_anim_preview(offset);
                } else {
                    match game.scene {
                        Scene::Station => draw_station(&game),
                        Scene::Combat => draw_combat(&game),
                        Scene::Boon => draw_boon_choice(&game),
                        Scene::Shop => draw_shop(&game),
                        Scene::Route => draw_route(&game),
                        Scene::Settlement => draw_settlement(&game),
                        Scene::Paused => draw_paused(&game),
                    }
                }
                raylib_sys::EndDrawing();
            }
            let file = CString::new(path).unwrap();
            raylib_sys::TakeScreenshot(file.as_ptr());
            raylib_sys::CloseWindow();
            if let Some(assets) = ASSETS.get() {
                assets.ui.unload();
                assets.sprites.unload();
                assets.backgrounds.unload();
            }
        }
        return;
    }

    let mut input = Input::default();
    let started = Instant::now();
    let mut last = started;

    while !unsafe { raylib_sys::WindowShouldClose() } {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;
        let time = started.elapsed().as_secs_f64();
        let state = read_input(&mut input, time);
        game.update(dt, state);

        if game.save_dirty {
            if let Err(error) = save::store(&game.save) {
                eprintln!("save failed: {error}");
            }
            game.save_dirty = false;
        }

        unsafe {
            raylib_sys::BeginDrawing();
            match game.scene {
                Scene::Station => draw_station(&game),
                Scene::Combat => draw_combat(&game),
                Scene::Boon => draw_boon_choice(&game),
                Scene::Shop => draw_shop(&game),
                Scene::Route => draw_route(&game),
                Scene::Settlement => draw_settlement(&game),
                Scene::Paused => draw_paused(&game),
            }
            raylib_sys::EndDrawing();
        }
    }

    unsafe {
        raylib_sys::CloseWindow();
        if let Some(assets) = ASSETS.get() {
            assets.ui.unload();
            assets.sprites.unload();
            assets.backgrounds.unload();
        }
    }
}
