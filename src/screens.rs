//! Boot sequence, title screen and the shelter hub with its terminals.
//!
//! Everything here is presentation only: the rules live in `game.rs`.  The
//! three screens share one visual language — a dark plate, a cyan rule, a
//! magenta spine — so the boot cut-scene, the title and the camp read as the
//! same machine.

use crate::actor_frames::HERO_NAMES;
use crate::backgrounds;
use crate::game::{
    self, Game, Panel, Scene, StationChoice, BOOT_LEN, HUB_STATIONS, KIT_COUNT, KIT_STOCK_MAX,
    NODE_COUNT,
};
use crate::palette::{
    tint, BG, BOSS, CYAN, DARK, GREEN, GRID, MAGENTA, MUTED, ORANGE, PANEL, RED, TEXT, YELLOW,
};
use crate::vendor_frames::VENDOR_NAMES;
use crate::{
    assets, draw_player, draw_screen_fx, draw_vendor, fill_circle, fill_rect, line, node_color,
    outline_rect, text, text_centered, text_width, vignette,
};
use raylib_sys::{Color, Vector2};

/// Accent per shelter terminal, in `HUB_STATIONS` order.
const STATION_COLORS: [Color; 6] = [CYAN, GREEN, MAGENTA, ORANGE, BOSS, CYAN];

/// Keeper scale.  A 98–104 px sheet at this size lands within a few pixels of
/// the 47 px hero, so the two read as people standing at the same counter.
const VENDOR_SCALE: f32 = 0.55;

/// Keeper stands at the right end of the counter, the hero answers from the
/// left, so the two read as a conversation rather than a stack.
const VENDOR_OFFSET: f32 = 18.0;
const HERO_OFFSET: f32 = 24.0;

/// Deterministic 0..1 from an integer, so ambient motion costs no RNG state
/// and a still capture always lands on the same frame.
fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    x = x.wrapping_mul(3_266_489_917);
    x ^= x >> 16;
    (x & 0xffff) as f32 / 65_535.0
}

unsafe fn spaced(value: &str, x: f32, y: i32, size: i32, c: Color, gap: f32) {
    let mut cx = x;
    for ch in value.chars() {
        let one = ch.to_string();
        text(&one, cx as i32, y, size, c);
        cx += text_width(&one, size) + gap;
    }
}

// ---------------------------------------------------------------- boot ----

/// Cold start: handshake log, a rift tearing the screen open, then the
/// wordmark.  Any confirm skips straight to the title.
pub unsafe fn draw_boot(game: &Game) {
    let t = game.boot_t;
    raylib_sys::ClearBackground(BG);

    text("GIZLET OS · 残响终端", 20, 14, 12, tint(MUTED, 110));

    // A single scan line sweeps the void before anything else exists.
    if t < 0.62 {
        let y = 110.0 + (t / 0.62) * 260.0;
        fill_rect(0.0, y, 640.0, 1.0, tint(CYAN, 220));
        fill_rect(0.0, y + 1.0, 640.0, 5.0, tint(CYAN, 34));
    }

    // Grid fades up from the bottom, so the room feels assembled.
    let grid = ((t - 0.1) / 0.8).clamp(0.0, 1.0);
    if grid > 0.0 {
        let alpha = (44.0 * grid) as u8;
        let cover = 480.0 * grid;
        let top = 480.0 - cover;
        for x in (0..640).step_by(24) {
            fill_rect(x as f32, top, 1.0, cover, tint(GRID, alpha));
        }
        let mut y = top - top % 24.0;
        while y < 480.0 {
            fill_rect(0.0, y, 640.0, 1.0, tint(GRID, alpha));
            y += 24.0;
        }
    }

    draw_boot_rift(t);
    draw_boot_log(t);
    draw_boot_wordmark(t);

    // Progress bar and skip hint.
    let p = (t / BOOT_LEN).clamp(0.0, 1.0);
    fill_rect(220.0, 396.0, 200.0, 2.0, tint(GRID, 230));
    fill_rect(220.0, 396.0, 200.0 * p, 2.0, CYAN);
    text(
        &format!("{:3}%", (p * 100.0) as u32),
        428,
        387,
        12,
        tint(MUTED, 210),
    );
    if t > 0.85 {
        let blink = if ((t * 2.0) as u32) % 2 == 0 { 210 } else { 110 };
        text("A 跳过", 556, 452, 12, tint(MUTED, blink));
    }

    // Hand-off flash: the last 0.28 s burn to white so the title does not pop.
    if t > BOOT_LEN - 0.3 {
        let a = ((t - (BOOT_LEN - 0.3)) / 0.3).clamp(0.0, 1.0);
        fill_rect(
            0.0,
            0.0,
            640.0,
            480.0,
            tint(TEXT, (a * 255.0) as u8),
        );
    }
}

unsafe fn draw_boot_rift(t: f32) {
    if t < 1.05 {
        return;
    }
    let grow = ((t - 1.05) / 0.95).clamp(0.0, 1.0);
    let half = 104.0 * grow;
    let cx = 320.0;
    // The tear is drawn as three passes of the same jagged path at different
    // widths and opacities: a soft halo, a cyan edge, a white core.  A filled
    // rectangle reads as a pillar, a path with falloff reads as light.
    for (width, alpha, color) in [
        (7.0_f32, 22u8, CYAN),
        (3.0, 70, CYAN),
        (1.0, 240, TEXT),
    ] {
        let mut px = cx;
        let mut py = 240.0 - half;
        let mut i = 0;
        while py < 240.0 + half {
            let nx = cx + (hash01(i * 37 + 11) - 0.5) * 11.0 * grow;
            let ny = (py + 15.0).min(240.0 + half);
            line(px, py, nx, ny, tint(color, alpha));
            if width > 1.0 {
                line(px + width, py, nx + width, ny, tint(color, alpha / 2));
                line(px - width, py, nx - width, ny, tint(color, alpha / 2));
            }
            px = nx;
            py = ny;
            i += 1;
        }
    }
    // Sparks drifting off the seam, so it feels hot rather than drawn.
    for k in 0..10 {
        let seed = k as u32 * 977;
        let life = (t * 1.6 + hash01(seed)).fract();
        let sy = 240.0 - half + life * half * 2.0;
        let sx = cx + (hash01(seed + 5) - 0.5) * 26.0 * grow;
        fill_rect(sx, sy, 1.0, 2.0, tint(if k % 2 == 0 { CYAN } else { MAGENTA }, 130));
    }
}

unsafe fn draw_boot_log(t: f32) {
    let lines = [
        "接入残响网络",
        "校验幸存者档案",
        "锁定裂隙坐标",
        "灾民临时聚集地 · 上线",
    ];
    for (i, label) in lines.iter().enumerate() {
        let start = 0.5 + i as f32 * 0.42;
        if t < start {
            break;
        }
        let total = label.chars().count();
        let shown = (((t - start) / 0.28) * total as f32) as usize;
        let shown = shown.min(total);
        let head: String = label.chars().take(shown).collect();
        let y = 314 + i as i32 * 18;
        text(">", 44, y, 12, tint(GREEN, 190));
        text(&head, 58, y, 12, tint(TEXT, 205));
        // Blinking block cursor trails the last line being typed.
        let typing = shown < total;
        if typing && ((t * 8.0) as u32) % 2 == 0 {
            let w = text_width(&head, 12);
            fill_rect(58.0 + w + 2.0, y as f32, 7.0, 12.0, tint(GREEN, 200));
        }
        if !typing && i == lines.len() - 1 && ((t * 3.0) as u32) % 2 == 0 {
            fill_rect(58.0 + text_width(&head, 12) + 2.0, y as f32, 7.0, 12.0, tint(GREEN, 200));
        }
    }
}

unsafe fn draw_boot_wordmark(t: f32) {
    if t < 2.1 {
        return;
    }
    let p = ((t - 2.1) / 0.65).clamp(0.0, 1.0);
    let settle = 1.0 - p;
    // Glitch: two offset copies that snap together as the mark settles.
    let dx = (hash01((t * 90.0) as u32) - 0.5) * 10.0 * settle;
    let dy = (p * 6.0) as i32;
    let a = (p * 255.0) as u8;
    // Halo: four offset copies in near-black pull the mark off the rift.
    for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        text(
            "霓虹裂隙",
            (256.0 + dx) as i32 + ox,
            196 + dy + oy,
            24,
            tint(DARK, (a as f32 * 0.6) as u8),
        );
    }
    text(
        "霓虹裂隙",
        (256.0 + dx - 2.0) as i32,
        196 + dy,
        24,
        tint(MAGENTA, (a as f32 * 0.42) as u8),
    );
    text(
        "霓虹裂隙",
        (256.0 + dx + 2.0) as i32,
        196 + dy,
        24,
        tint(CYAN, (a as f32 * 0.42) as u8),
    );
    text("霓虹裂隙", (256.0 + dx) as i32, 196 + dy, 24, tint(TEXT, a));

    if p > 0.5 {
        let q = ((p - 0.5) / 0.5).clamp(0.0, 1.0);
        let alpha = (q * 210.0) as u8;
        spaced("NEON RIFT", 250.0, 240, 12, tint(CYAN, alpha), 3.0);
        text_centered("残响协议 · 六十三间房", 320.0, 262, 12, tint(MUTED, alpha));
    }
}

// --------------------------------------------------------------- title ----

/// Home screen.  The painted street scrolls behind the menu at quarter speed,
/// so the title still feels like the city the run happens in.
pub unsafe fn draw_title(game: &Game) {
    backgrounds::draw_sheet(&assets().backgrounds, 0, game.time, game.time * 26.0);
    if game.save.weather {
        backgrounds::draw_weather(0, game.time);
    }
    // Left plate for the text, bottom haze for the footer.
    raylib_sys::DrawRectangleGradientH(
        0,
        0,
        470,
        480,
        tint(DARK, 238),
        Color { a: 0, ..DARK },
    );
    raylib_sys::DrawRectangleGradientV(
        0,
        320,
        640,
        160,
        Color { a: 0, ..DARK },
        tint(DARK, 238),
    );
    vignette(120);

    let bob = ((game.time * 1.3).sin() * 2.0).round();

    // Wordmark, same split as the boot animation so the hand-off reads as one
    // logo rather than two designs.
    for (ox, oy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
        text("霓虹裂隙", 62 + ox, 88 + bob as i32 + oy, 24, tint(DARK, 200));
    }
    text("霓虹裂隙", 59, 88 + bob as i32, 24, tint(MAGENTA, 150));
    text("霓虹裂隙", 65, 88 + bob as i32, 24, tint(CYAN, 150));
    text("霓虹裂隙", 62, 88 + bob as i32, 24, TEXT);
    spaced("NEON RIFT", 64.0, 132, 12, tint(CYAN, 220), 3.0);
    text("残响协议 · 第七次溢出", 64, 154, 12, tint(MUTED, 215));
    fill_rect(64.0, 178.0, 190.0, 2.0, tint(MAGENTA, 190));
    fill_rect(64.0, 178.0, 58.0, 2.0, CYAN);

    let rows = ["开始游戏", "存档", "设置"];
    for (i, label) in rows.iter().enumerate() {
        let y = 250 + i as i32 * 44;
        let on = game.title_cursor == i;
        if on {
            fill_rect(54.0, y as f32 - 8.0, 214.0, 32.0, tint(CYAN, 22));
            fill_rect(54.0, y as f32 - 8.0, 3.0, 32.0, CYAN);
            raylib_sys::DrawTriangle(
                Vector2 { x: 40.0, y: y as f32 + 8.0 },
                Vector2 { x: 40.0, y: y as f32 - 2.0 },
                Vector2 { x: 48.0, y: y as f32 + 3.0 },
                YELLOW,
            );
        }
        text(
            label,
            66,
            y,
            14,
            if on { YELLOW } else { tint(TEXT, 210) },
        );
        if on {
            text("›", 244, y, 14, tint(CYAN, 220));
        }
    }

    let hint = match game.title_cursor {
        0 => "进入灾民聚集地，从地图出发",
        1 => "查看残响、进度与存档位置",
        _ => "画面、震动与目标帧率",
    };
    text(hint, 66, 396, 12, tint(MUTED, 205));

    // Footer strip: meta totals, so the title also answers "who am I".
    fill_rect(0.0, 430.0, 640.0, 50.0, tint(DARK, 210));
    fill_rect(0.0, 430.0, 640.0, 1.0, tint(GRID, 200));
    text(&format!("残响 {}", game.save.echoes), 62, 446, 12, GREEN);
    text(
        &format!("轮次 {}", game.save.runs),
        176,
        446,
        12,
        tint(MUTED, 225),
    );
    text(
        &format!("最佳 {}/{}", game.save.best_room, crate::game::MAX_ROOMS_PER_RUN),
        300,
        446,
        12,
        tint(MUTED, 225),
    );
    text("63 房 · 36 枪 · 60 增幅", 424, 446, 12, tint(MUTED, 190));

    draw_title_hero(game);

    draw_screen_fx();

    if game.panel != Panel::None {
        draw_panel(game);
    }
}

/// The hero waits on the right, lit by the sign above.
unsafe fn draw_title_hero(game: &Game) {
    let mut p = game::Player::default();
    p.rect.x = 458.0;
    p.rect.y = 402.0 - p.rect.h;
    p.facing = -1.0;
    p.on_ground = true;
    p.anim = game.time * 1.2;

    // Pool lamp: a soft cyan disc under the boots plus a cone of light.
    fill_circle(486.0, 404.0, 44.0, tint(CYAN, 20));
    fill_circle(486.0, 404.0, 26.0, tint(CYAN, 26));
    raylib_sys::DrawTriangle(
        Vector2 { x: 486.0, y: 236.0 },
        Vector2 { x: 430.0, y: 404.0 },
        Vector2 { x: 542.0, y: 404.0 },
        tint(CYAN, 16),
    );
    fill_rect(444.0, 402.0, 84.0, 2.0, tint(CYAN, 90));
    draw_player(&p, game.hero);

    // A slow scanning line across the hero keeps the screen alive.
    let sy = 210.0 + (game.time * 46.0).rem_euclid(200.0);
    fill_rect(438.0, sy, 96.0, 1.0, tint(CYAN, 34));
}

// ----------------------------------------------------------------- hub ----

/// 灾民临时聚集地: six stalls along a plank floor.  The hero stands at the
/// selected one; the panel behind it opens on confirm.
pub unsafe fn draw_hub(game: &Game) {
    backgrounds::draw_sheet(&assets().backgrounds, 0, game.time, 48.0);
    if game.save.weather {
        backgrounds::draw_weather(0, game.time);
    }
    // Shelter grade: warmer and darker than the combat room, so the hub never
    // reads as a fight that has not started yet.
    fill_rect(0.0, 0.0, 640.0, 480.0, tint(DARK, 120));
    raylib_sys::DrawRectangleGradientV(0, 200, 640, 280, Color { a: 0, ..DARK }, tint(DARK, 200));
    vignette(150);

    draw_shelter_props(game.time);

    // Floor.
    fill_rect(0.0, 424.0, 640.0, 56.0, tint(DARK, 236));
    fill_rect(0.0, 424.0, 640.0, 1.0, tint(CYAN, 80));
    for x in (0..640).step_by(18) {
        fill_rect(x as f32, 424.0, 9.0, 2.0, tint(ORANGE, 70));
    }
    for x in (16..640).step_by(72) {
        fill_rect(x as f32, 428.0, 1.0, 52.0, tint(GRID, 170));
    }

    draw_floor_litter();
    draw_canopy();
    let talking = game.panel == Panel::None;
    // A bow only plays while the hero has just walked up; once the timer runs
    // out the keeper is back on their idle loop.
    let greet_elapsed = if game.hub_greet_t > 0.0 {
        Some(crate::game::HUB_GREET_LEN - game.hub_greet_t)
    } else {
        None
    };
    for (i, (name, _panel, tag)) in HUB_STATIONS.iter().enumerate() {
        let cx = station_center(i);
        let focused = game.hub_focus == i;
        draw_stall_back(cx, i, name, tag, focused, game.time);
        draw_vendor_at(i, focused && talking, greet_elapsed.filter(|_| focused), game.time);
        draw_stall_front(cx, i, focused);
    }

    let cx = station_center(game.hub_focus);

    // Hero in front of the selected stall, half a step left of its keeper.
    // Idle animation stops while a terminal is open, so the panel gets the
    // attention.
    let mut p = game::Player::default();
    p.rect.x = cx - HERO_OFFSET - p.rect.w * 0.5;
    p.rect.y = 424.0 - p.rect.h;
    p.facing = 1.0;
    p.on_ground = true;
    p.anim = if game.panel == Panel::None {
        game.time * 1.2
    } else {
        0.0
    };
    fill_circle(cx - HERO_OFFSET, 424.0, 34.0, tint(STATION_COLORS[game.hub_focus], 22));
    draw_player(&p, game.hero);

    draw_hub_top(game);
    draw_hub_footer(game);

    if game.toast_timer > 0.0 {
        let t = game.toast_timer;
        let a = (t.min(0.4) / 0.4 * 235.0) as u8;
        text_centered(&game.toast, 320.0, 60, 12, tint(YELLOW, a));
    }

    draw_screen_fx();

    if game.panel != Panel::None {
        draw_panel(game);
    }
}

/// Centre of stall `index`, spread evenly with room for the outer margins.
pub fn station_center(index: usize) -> f32 {
    84.0 + index as f32 * 94.0
}

unsafe fn draw_shelter_props(time: f32) {
    // Tarp overhead: three wires with hanging lamps, so the camp has a roof.
    for (i, x0) in [0.0_f32, 210.0, 430.0].iter().enumerate() {
        let y = 96.0 + i as f32 * 6.0;
        line(*x0, y, x0 + 210.0, y + 14.0, tint(GRID, 190));
        for k in 0..3 {
            let x = x0 + 40.0 + k as f32 * 62.0;
            let ly = y + (x - x0) / 210.0 * 14.0;
            let flicker = 130.0 + ((time * 5.0 + k as f32 * 2.1).sin() * 0.5 + 0.5) * 70.0;
            fill_rect(x, ly, 1.0, 10.0, tint(GRID, 190));
            fill_circle(x, ly + 12.0, 2.0, tint(ORANGE, flicker as u8));
            fill_circle(x, ly + 12.0, 7.0, tint(ORANGE, 18));
        }
    }

    // Camp fire at the far left, behind the first stall.
    let cx = 26.0;
    let cy = 416.0;
    fill_circle(cx, cy, 26.0, tint(ORANGE, 26));
    fill_circle(cx, cy, 14.0, tint(ORANGE, 40));
    for k in 0..5 {
        let h = 6.0 + hash01((time * 7.0) as u32 * 5 + k) * 12.0;
        let dx = (k as f32 - 2.0) * 2.2;
        raylib_sys::DrawTriangle(
            Vector2 { x: cx + dx, y: cy - h },
            Vector2 { x: cx + dx - 3.0, y: cy + 2.0 },
            Vector2 { x: cx + dx + 3.0, y: cy + 2.0 },
            tint(if k % 2 == 0 { ORANGE } else { YELLOW }, 190),
        );
    }
    fill_rect(cx - 10.0, 414.0, 20.0, 3.0, tint(DARK, 220));

    // Crates and a barrel between stalls: someone is living here.
    for (bx, by, bw, bh) in [(150.0, 398.0, 26.0, 26.0), (176.0, 408.0, 20.0, 16.0), (452.0, 402.0, 24.0, 22.0), (588.0, 404.0, 22.0, 20.0)] {
        fill_rect(bx, by, bw, bh, tint(PANEL, 235));
        outline_rect(bx, by, bw, bh, tint(GRID, 225));
        fill_rect(bx + 2.0, by + 2.0, bw - 4.0, 1.0, tint(ORANGE, 80));
    }
}

/// A tarpaulin strung over the whole row of stalls.  Without it the upper
/// third of the hub is empty sky, and the camp reads as six isolated boxes.
/// Scraps on the boards: enough to say people sleep here, not enough to pull
/// the eye off the counters.
unsafe fn draw_floor_litter() {
    for (x, y, w, c) in [
        (86.0, 438.0, 5.0, GRID),
        (152.0, 441.0, 3.0, MUTED),
        (268.0, 437.0, 6.0, GRID),
        (352.0, 442.0, 4.0, MUTED),
        (446.0, 438.0, 5.0, GRID),
        (556.0, 441.0, 3.0, MUTED),
    ] {
        fill_rect(x, y, w, 1.0, tint(c, 90));
    }
}

unsafe fn draw_canopy() {
    fill_rect(0.0, 168.0, 640.0, 22.0, tint(DARK, 240));
    fill_rect(0.0, 168.0, 640.0, 1.0, tint(GRID, 240));
    fill_rect(0.0, 189.0, 640.0, 3.0, tint(GRID, 210));
    fill_rect(0.0, 190.0, 640.0, 1.0, tint(ORANGE, 70));
    for x in (0..640).step_by(64) {
        fill_rect(x as f32, 169.0, 12.0, 20.0, tint(MAGENTA, 38));
    }
    // Scalloped valance: one triangle per 32 px, alternating deep and light.
    for x in (0..640).step_by(32) {
        let c = if (x / 32) % 2 == 0 {
            tint(PANEL, 245)
        } else {
            tint(DARK, 235)
        };
        raylib_sys::DrawTriangle(
            Vector2 { x: x as f32, y: 191.0 },
            Vector2 { x: x as f32 + 32.0, y: 191.0 },
            Vector2 { x: x as f32 + 16.0, y: 206.0 },
            c,
        );
    }
    // Guy ropes to the floor at both ends.
    line(6.0, 170.0, 0.0, 424.0, tint(GRID, 150));
    line(634.0, 170.0, 640.0, 424.0, tint(GRID, 150));
}

/// Everything behind the vendor: legs, back board, badge and signage.
///
/// The stall is drawn in three passes so a vendor can stand inside it —
/// `_back`, the vendor sprite, then `_front` — and the counter covers their
/// feet instead of the whole stall covering the person.
unsafe fn draw_stall_back(
    cx: f32,
    index: usize,
    name: &str,
    tag: &str,
    selected: bool,
    time: f32,
) {
    let accent = STATION_COLORS[index];

    // Counter legs.  They stop at the counter surface, so the boards read as a
    // table the keeper stands behind rather than two posts with nothing on top.
    fill_rect(cx - 36.0, 404.0, 4.0, 20.0, tint(DARK, 230));
    fill_rect(cx + 32.0, 404.0, 4.0, 20.0, tint(DARK, 230));

    // Back wall: the sign board sits on top, and the strip under it is the wall
    // the keeper is standing against.
    fill_rect(cx - 40.0, 360.0, 80.0, 44.0, tint(DARK, 200));
    fill_rect(cx - 40.0, 403.0, 80.0, 1.0, tint(GRID, 150));

    // Back board.
    let top = 276.0;
    let board = if selected {
        tint(PANEL, 252)
    } else {
        tint(DARK, 214)
    };
    fill_rect(cx - 40.0, top, 80.0, 84.0, board);
    outline_rect(
        cx - 40.0,
        top,
        80.0,
        84.0,
        if selected { accent } else { tint(GRID, 225) },
    );
    fill_rect(cx - 40.0, top, 80.0, 2.0, tint(accent, if selected { 240 } else { 105 }));
    for k in 1..4 {
        fill_rect(cx - 40.0, top + k as f32 * 21.0, 80.0, 1.0, tint(GRID, 130));
    }

    draw_stall_icon(
        cx,
        top + 38.0,
        index,
        if selected { accent } else { tint(accent, 165) },
    );
    text_centered(tag, cx, 258, 12, tint(MUTED, 200));

    // Hanging sign.
    let sign_y = 236.0;
    fill_rect(cx - 34.0, sign_y, 68.0, 20.0, tint(DARK, 238));
    outline_rect(
        cx - 34.0,
        sign_y,
        68.0,
        20.0,
        tint(accent, if selected { 230 } else { 90 }),
    );
    text_centered(
        name,
        cx,
        sign_y as i32 + 3,
        12,
        if selected { YELLOW } else { tint(TEXT, 210) },
    );

    // Lamp over the sign: steady when idle, breathing when focused.
    let lamp = if selected {
        (180.0 + ((time * 6.0).sin() * 0.5 + 0.5) * 60.0) as u8
    } else {
        80
    };
    fill_rect(cx, sign_y - 9.0, 1.0, 9.0, tint(GRID, 200));
    fill_circle(cx, sign_y - 9.0, 2.0, tint(accent, lamp));
    if selected {
        fill_circle(cx, sign_y - 9.0, 9.0, tint(accent, 22));
        let bob = ((time * 4.0).sin() * 2.0).round();
        let ay = sign_y - 20.0 + bob;
        raylib_sys::DrawTriangle(
            Vector2 { x: cx, y: ay + 7.0 },
            Vector2 { x: cx - 5.0, y: ay },
            Vector2 { x: cx + 5.0, y: ay },
            YELLOW,
        );
    }
}

/// The counter, drawn over the vendor so they stand behind the boards.
unsafe fn draw_stall_front(cx: f32, index: usize, selected: bool) {
    let accent = STATION_COLORS[index];
    // Waist-high counter, a touch narrower than the board behind it so the six
    // stalls still read as six separate booths instead of one long bench.
    fill_rect(cx - 38.0, 404.0, 76.0, 8.0, tint(PANEL, 246));
    fill_rect(cx - 38.0, 404.0, 76.0, 1.0, tint(accent, if selected { 235 } else { 70 }));
    fill_rect(cx - 38.0, 411.0, 76.0, 1.0, tint(DARK, 240));
    // A slim lit edge under the lip, so the boards read as a piece of furniture
    // and not a floating shelf.
    fill_rect(
        cx - 38.0,
        412.0,
        76.0,
        2.0,
        if selected {
            tint(accent, 95)
        } else {
            tint(DARK, 240)
        },
    );
}

/// Draws the keeper of stall `index`.  `greet` carries the elapsed seconds of
/// an in-progress bow: the keeper plays the whole four-frame track from its
/// first frame, so arriving at a stall always produces one clean bow instead of
/// a loop that never settles.
unsafe fn draw_vendor_at(index: usize, focused: bool, greet: Option<f32>, time: f32) {
    let cx = station_center(index) + VENDOR_OFFSET;
    // Idle loops are phase-shifted per keeper so six idle breathing cycles
    // never tick in lockstep.
    let clock = time + index as f32 * 0.37;
    fill_circle(cx, 424.0, 20.0, tint(STATION_COLORS[index], if focused { 30 } else { 12 }));
    fill_circle(cx, 424.0, 11.0, tint(STATION_COLORS[index], if focused { 24 } else { 8 }));
    // A keeper who is being spoken to steps a little closer to the counter.
    let scale = if focused { VENDOR_SCALE * 1.07 } else { VENDOR_SCALE };
    let (track, clock) = match greet {
        Some(elapsed) => ("greet", elapsed),
        None => ("idle", clock),
    };
    draw_vendor(index, track, clock, cx, 424.0, scale);
}

unsafe fn draw_stall_icon(cx: f32, cy: f32, index: usize, c: Color) {
    match index {
        // 地图: three nodes joined by a route.
        0 => {
            let pts = [(cx - 15.0, cy + 6.0), (cx, cy - 7.0), (cx + 15.0, cy + 5.0)];
            line(pts[0].0, pts[0].1, pts[1].0, pts[1].1, c);
            line(pts[1].0, pts[1].1, pts[2].0, pts[2].1, c);
            for p in pts {
                fill_circle(p.0, p.1, 3.0, c);
                fill_circle(p.0, p.1, 1.0, tint(DARK, 230));
            }
        }
        // 角色: head and shoulders.
        1 => {
            fill_circle(cx, cy - 7.0, 6.0, c);
            fill_rect(cx - 10.0, cy + 1.0, 20.0, 10.0, c);
            fill_rect(cx - 4.0, cy - 9.0, 8.0, 2.0, tint(DARK, 200));
        }
        // 天赋: three rising bars.
        2 => {
            for k in 0..3 {
                let h = 8.0 + k as f32 * 6.0;
                fill_rect(cx - 10.0 + k as f32 * 8.0, cy + 8.0 - h, 5.0, h, c);
            }
            fill_rect(cx - 12.0, cy + 9.0, 28.0, 2.0, tint(c, 160));
        }
        // 商店: crate with a strap.
        3 => {
            fill_rect(cx - 11.0, cy - 5.0, 22.0, 16.0, tint(c, 200));
            fill_rect(cx - 11.0, cy - 1.0, 22.0, 2.0, tint(DARK, 220));
            fill_rect(cx - 2.0, cy - 9.0, 4.0, 5.0, c);
        }
        // 存档: disc.
        4 => {
            fill_rect(cx - 10.0, cy - 10.0, 20.0, 20.0, tint(c, 200));
            fill_rect(cx - 5.0, cy - 7.0, 10.0, 6.0, tint(DARK, 225));
            fill_rect(cx - 6.0, cy + 1.0, 12.0, 7.0, tint(DARK, 200));
        }
        // 设置: gear stand-in, ring with four teeth.
        _ => {
            fill_circle(cx, cy, 8.0, tint(c, 190));
            fill_circle(cx, cy, 4.0, tint(DARK, 240));
            for (dx, dy) in [(0.0, -11.0), (0.0, 11.0), (-11.0, 0.0), (11.0, 0.0)] {
                fill_rect(cx + dx - 1.5, cy + dy - 1.5, 3.0, 3.0, c);
            }
        }
    }
}

unsafe fn draw_hub_top(game: &Game) {
    fill_rect(0.0, 0.0, 640.0, 52.0, tint(DARK, 232));
    fill_rect(0.0, 52.0, 640.0, 1.0, tint(CYAN, 110));
    fill_rect(0.0, 0.0, 3.0, 52.0, MAGENTA);

    text("灾民临时聚集地", 14, 9, 14, CYAN);
    text("SHELTER 07 · 裂隙前最后一站", 14, 31, 12, tint(MUTED, 205));
    text("←/→ 走动", 306, 20, 12, tint(MUTED, 170));

    let rows = [
        ("残响", format!("{}", game.save.echoes), GREEN),
        ("轮次", format!("{}", game.save.runs), tint(MUTED, 225)),
        (
            "最佳",
            format!("{}/{}", game.save.best_room, crate::game::MAX_ROOMS_PER_RUN),
            tint(MUTED, 225),
        ),
    ];
    for (i, (label, value, color)) in rows.iter().enumerate() {
        let x = 430 + i as i32 * 70;
        text(label, x, 10, 12, tint(MUTED, 180));
        text(value, x, 28, 12, *color);
    }
}

unsafe fn draw_hub_footer(game: &Game) {
    fill_rect(0.0, 448.0, 640.0, 32.0, tint(DARK, 226));
    fill_rect(0.0, 448.0, 640.0, 1.0, tint(GRID, 200));
    // The counter is a conversation, not a button: name the person you are
    // standing in front of.
    text(
        &format!("A 与{}交谈    P 回到标题", VENDOR_NAMES[game.hub_focus]),
        16,
        458,
        12,
        tint(MUTED, 220),
    );
    let kits = game.save.kit_shield + game.save.kit_coins + game.save.kit_health;
    text(
        &format!("待命补给 {} 件", kits),
        486,
        458,
        12,
        if kits > 0 { tint(GREEN, 220) } else { tint(MUTED, 170) },
    );
}

// -------------------------------------------------------------- panels ----

unsafe fn draw_panel(game: &Game) {
    fill_rect(0.0, 0.0, 640.0, 480.0, tint(DARK, 200));

    let (x, y, w, h) = (64.0_f32, 52.0_f32, 512.0_f32, 376.0_f32);
    fill_rect(x, y, w, h, tint(PANEL, 250));
    outline_rect(x, y, w, h, tint(CYAN, 170));
    fill_rect(x, y, w, 2.0, CYAN);
    fill_rect(x, y, 3.0, h, tint(MAGENTA, 130));
    fill_rect(x + 3.0, y + 52.0, w - 3.0, 1.0, tint(GRID, 220));

    text(game.panel.title(), 82, 64, 14, CYAN);
    text(game.panel.subtitle(), 82, 86, 12, tint(MUTED, 205));
    text("P 返回", 508, 66, 12, tint(MUTED, 170));

    match game.panel {
        Panel::Map => panel_map(game, x, y, w),
        Panel::Roster => panel_roster(game, x, y, w),
        Panel::Talents => panel_talents(game, x, y, w),
        Panel::Market => panel_market(game, x, y, w),
        Panel::Save => panel_save(game, x, y, w),
        Panel::Options => panel_options(game, x, y, w),
        Panel::None => {}
    }

    // Toast and the footer rule sit last so nothing can cover them.
    if game.toast_timer > 0.0 {
        let a = (game.toast_timer.min(0.35) / 0.35 * 235.0) as u8;
        text_centered(&game.toast, x + w * 0.5, (y + h - 52.0) as i32, 12, tint(YELLOW, a));
    }
    fill_rect(x + 16.0, y + h - 34.0, w - 32.0, 1.0, tint(GRID, 190));
    text(panel_hint(game), (x + 18.0) as i32, (y + h - 26.0) as i32, 12, tint(MUTED, 185));
}

fn panel_hint(game: &Game) -> &'static str {
    match game.panel {
        Panel::Map => "P 返回聚集地 · 出发在下方按钮",
        Panel::Roster => "←/→ 换人    A 确认",
        Panel::Talents => "↑/↓ 选择分支    A 安装",
        Panel::Market => "↑/↓ 选择补给    A 购买",
        Panel::Save => "↑/↓ 选择    A 确认",
        Panel::Options => "↑/↓ 选择    ←/→ 或 A 调整",
        Panel::None => "",
    }
}

/// Two characters of a node label, so seven slots fit across the board.
fn short_node(kind: crate::game::NodeKind) -> String {
    kind.label().chars().take(2).collect()
}

unsafe fn panel_map(game: &Game, x: f32, y: f32, w: f32) {
    // The chain of seven slots.
    let top = y + 118.0;
    let step = 62.0;
    let start = x + 52.0;
    for i in 0..NODE_COUNT {
        let cx = start + i as f32 * step;
        let kind = game.route[i];
        let c = node_color(kind);
        if i > 0 {
            let px = start + (i - 1) as f32 * step;
            line(px + 9.0, top, cx - 9.0, top, tint(GRID, 235));
        }
        if i == 0 {
            // Start marker.
            fill_rect(cx - 1.0, top - 5.0, 2.0, 10.0, tint(TEXT, 200));
        }
        fill_circle(cx, top, 9.0, tint(DARK, 240));
        outline_rect(cx - 9.0, top - 9.0, 18.0, 18.0, tint(c, 210));
        fill_circle(cx, top, 4.0, c);
        text_centered(&short_node(kind), cx, (top + 15.0) as i32, 12, tint(c, 220));
        text_centered(&format!("{}", i + 1), cx, (top - 30.0) as i32, 12, tint(MUTED, 150));
        // Fork badge: two cards, so the board shows where the route splits.
        if game.route_options[i][0] != game.route_options[i][1] {
            // A little Y over the node: this is where the route splits.
            line(cx, top - 12.0, cx - 5.0, top - 21.0, tint(MAGENTA, 210));
            line(cx, top - 12.0, cx + 5.0, top - 21.0, tint(MAGENTA, 210));
            fill_circle(cx - 5.0, top - 22.0, 1.5, tint(MAGENTA, 230));
            fill_circle(cx + 5.0, top - 22.0, 1.5, tint(MAGENTA, 230));
        }
    }

    text(
        &format!("最佳 {}/{}", game.save.best_room, crate::game::MAX_ROOMS_PER_RUN),
        (x + w - 96.0) as i32,
        (y + 70.0) as i32,
        12,
        GREEN,
    );

    // Boss preview: rolled on arrival at the shelter, so the board promises
    // the run it is about to hand over rather than the one just finished.
    text("终局", 82, (top + 44.0) as i32, 12, tint(MUTED, 195));
    text(game.boss.label(), 122, (top + 44.0) as i32, 12, tint(BOSS, 225));
    // The omen belongs on this board: this is where supplies are bought, so
    // the rule the last fight will play by has to be readable before the kit
    // is chosen.
    let (or_, og, ob) = game.boss_omen.color();
    let omen_color = Color { r: or_, g: og, b: ob, a: 255 };
    text("预兆", 170, (top + 44.0) as i32, 12, tint(MUTED, 175));
    text(game.boss_omen.label(), 210, (top + 44.0) as i32, 12, omen_color);
    let tail = "七格 · 三次分叉";
    let tail_w = text_width(tail, 12) as i32;
    text(
        tail,
        (x + w - 20.0) as i32 - tail_w,
        (top + 44.0) as i32,
        12,
        tint(MUTED, 170),
    );

    // Supplies waiting for this run.
    let kits = [
        ("护盾", game.save.kit_shield),
        ("弹药", game.save.kit_coins),
        ("口粮", game.save.kit_health),
    ];
    for (i, (label, stock)) in kits.iter().enumerate() {
        let bx = x + 20.0 + i as f32 * 158.0;
        let by = top + 66.0;
        fill_rect(bx, by, 148.0, 40.0, tint(DARK, 130));
        outline_rect(bx, by, 148.0, 40.0, tint(GRID, 200));
        text(label, (bx + 10.0) as i32, (by + 6.0) as i32, 12, tint(MUTED, 205));
        text(
            &format!("+{}", stock),
            (bx + 10.0) as i32,
            (by + 21.0) as i32,
            14,
            if *stock > 0 { GREEN } else { tint(MUTED, 150) },
        );
        if *stock == 0 {
            text("未装", (bx + 104.0) as i32, (by + 13.0) as i32, 12, tint(MUTED, 140));
        }
    }

    // The only action on this board.
    let cy = top + 116.0;
    fill_rect(x + 20.0, cy, w - 40.0, 30.0, tint(CYAN, 22));
    outline_rect(x + 20.0, cy, w - 40.0, 30.0, tint(CYAN, 200));
    text_centered("A 出发 · 进入裂隙", x + w * 0.5, (cy + 8.0) as i32, 14, YELLOW);
}

unsafe fn panel_roster(game: &Game, x: f32, y: f32, w: f32) {
    // Preview: the actual character sheet, so the pick is not a text claim.
    let stage = x + 106.0;
    fill_rect(x + 20.0, y + 66.0, 172.0, 158.0, tint(DARK, 140));
    outline_rect(x + 20.0, y + 66.0, 172.0, 158.0, tint(GRID, 200));
    fill_circle(stage, y + 212.0, 40.0, tint(CYAN, 18));
    fill_rect(x + 40.0, y + 216.0, 132.0, 2.0, tint(CYAN, 80));
    let mut p = game::Player::default();
    p.rect.x = stage - p.rect.w * 0.5;
    p.rect.y = y + 214.0 - p.rect.h;
    p.facing = 1.0;
    p.on_ground = true;
    p.anim = game.time * 1.2;
    draw_player(&p, game.hero);
    text_centered(HERO_NAMES[game.hero], stage, (y + 76.0) as i32, 14, CYAN);
    text_centered(
        &format!("CH-{:03}", game.hero + 1),
        stage,
        (y + 232.0) as i32,
        12,
        tint(MUTED, 170),
    );

    // Stats are the run's real numbers, upgrading included.
    let stats = [
        ("生命上限", format!("{}", game.player.max_hp)),
        ("伤害", format!("{}", game.player.damage)),
        (
            "闪避冷却",
            format!("{:.2}s", game.player.dash_cd_max),
        ),
        ("护盾", format!("{}", game.player.shield_cap)),
    ];
    for (i, (label, value)) in stats.iter().enumerate() {
        let ry = y + 84.0 + i as f32 * 30.0;
        text(label, (x + 214.0) as i32, ry as i32, 12, tint(MUTED, 205));
        let vw = text_width(value, 12);
        text(value, (x + w - 24.0 - vw) as i32, ry as i32, 12, TEXT);
        fill_rect(x + 214.0, ry + 18.0, w - 238.0, 1.0, tint(GRID, 170));
    }
    text(
        "体型只影响外观，属性来自天赋与补给",
        (x + 214.0) as i32,
        (y + 214.0) as i32,
        12,
        tint(MUTED, 165),
    );

    text(
        "出发后仍可在裂隙里叠加增幅、换枪",
        (x + 24.0) as i32,
        (y + 300.0) as i32,
        12,
        tint(MUTED, 180),
    );

    // Seven name chips along the bottom.
    for (i, name) in HERO_NAMES.iter().enumerate() {
        let bw = 62.0;
        let bx = x + 22.0 + i as f32 * (bw + 4.0);
        let by = y + 250.0;
        let on = i == game.hero;
        fill_rect(bx, by, bw, 24.0, if on { tint(CYAN, 30) } else { tint(DARK, 150) });
        outline_rect(bx, by, bw, 24.0, if on { CYAN } else { tint(GRID, 200) });
        text_centered(name, bx + bw * 0.5, (by + 5.0) as i32, 12, if on { YELLOW } else { tint(TEXT, 200) });
    }
}

unsafe fn panel_talents(game: &Game, x: f32, y: f32, w: f32) {
    text(
        &format!("残响 {}", game.save.echoes),
        (x + w - 92.0) as i32,
        (y + 70.0) as i32,
        12,
        GREEN,
    );
    let rows = [
        (StationChoice::Vitality, "生命上限", "每级 +1 生命，五级封顶"),
        (StationChoice::Damage, "伤害", "每级 +1 伤害，五级封顶"),
        (StationChoice::Dash, "闪避冷却", "每级 -8% 冷却，五级封顶"),
    ];
    for (i, (choice, name, desc)) in rows.iter().enumerate() {
        let ry = y + 104.0 + i as f32 * 62.0;
        let on = game.panel_cursor == i;
        fill_rect(x + 20.0, ry, w - 40.0, 54.0, if on { tint(CYAN, 24) } else { tint(DARK, 130) });
        if on {
            fill_rect(x + 20.0, ry, 3.0, 54.0, CYAN);
        }
        outline_rect(
            x + 20.0,
            ry,
            w - 40.0,
            54.0,
            if on { tint(CYAN, 200) } else { tint(GRID, 180) },
        );
        text(name, (x + 34.0) as i32, (ry + 8.0) as i32, 14, if on { YELLOW } else { TEXT });
        text(desc, (x + 34.0) as i32, (ry + 30.0) as i32, 12, tint(MUTED, 195));

        let level = game.upgrade_level(*choice);
        for k in 0..5u32 {
            let bx = x + 300.0 + k as f32 * 15.0;
            let filled = k < level;
            fill_rect(bx, ry + 16.0, 11.0, 8.0, if filled { CYAN } else { tint(GRID, 210) });
            if filled {
                fill_rect(bx, ry + 16.0, 11.0, 1.0, tint(TEXT, 150));
            }
        }
        let cost = game.station_cost(*choice);
        let (label, color) = if cost == u32::MAX {
            ("已满".to_string(), tint(MUTED, 180))
        } else if game.save.echoes >= cost {
            (format!("{} 残响", cost), GREEN)
        } else {
            (format!("{} 残响", cost), tint(RED, 215))
        };
        let cw = text_width(&label, 12);
        text(&label, (x + w - 26.0 - cw) as i32, (ry + 30.0) as i32, 12, color);
    }
    text(
        "永久生效，死亡也不会退回",
        (x + 22.0) as i32,
        (y + 300.0) as i32,
        12,
        tint(MUTED, 165),
    );
}

unsafe fn panel_market(game: &Game, x: f32, y: f32, w: f32) {
    text(
        &format!("残响 {}", game.save.echoes),
        (x + w - 92.0) as i32,
        (y + 70.0) as i32,
        12,
        GREEN,
    );
    for i in 0..KIT_COUNT {
        let ry = y + 104.0 + i as f32 * 58.0;
        let on = game.panel_cursor == i;
        fill_rect(x + 20.0, ry, w - 40.0, 50.0, if on { tint(ORANGE, 22) } else { tint(DARK, 130) });
        if on {
            fill_rect(x + 20.0, ry, 3.0, 50.0, ORANGE);
        }
        outline_rect(
            x + 20.0,
            ry,
            w - 40.0,
            50.0,
            if on { tint(ORANGE, 200) } else { tint(GRID, 180) },
        );
        text(
            game::kit_name(i),
            (x + 34.0) as i32,
            (ry + 7.0) as i32,
            14,
            if on { YELLOW } else { TEXT },
        );
        text(
            game::kit_effect(i),
            (x + 34.0) as i32,
            (ry + 28.0) as i32,
            12,
            tint(MUTED, 195),
        );
        let stock = game.kit_stock(i);
        text(
            &format!("持有 {}/{}", stock, KIT_STOCK_MAX),
            (x + w - 190.0) as i32,
            (ry + 7.0) as i32,
            12,
            if stock > 0 { tint(GREEN, 220) } else { tint(MUTED, 160) },
        );
        let cost = game::kit_cost(i);
        let (label, color) = if stock >= KIT_STOCK_MAX {
            ("已装满".to_string(), tint(MUTED, 180))
        } else if game.save.echoes >= cost {
            (format!("{} 残响", cost), GREEN)
        } else {
            (format!("{} 残响", cost), tint(RED, 215))
        };
        let cw = text_width(&label, 12);
        text(&label, (x + w - 26.0 - cw) as i32, (ry + 28.0) as i32, 12, color);
    }
    text(
        "补给在出发时生效，一轮用完",
        (x + 22.0) as i32,
        (y + 288.0) as i32,
        12,
        tint(MUTED, 165),
    );
}

unsafe fn panel_save(game: &Game, x: f32, y: f32, w: f32) {
    let rows = [
        ("残响", format!("{}", game.save.echoes)),
        ("轮次", format!("{}", game.save.runs)),
        (
            "最佳进度",
            format!("{}/{}", game.save.best_room, crate::game::MAX_ROOMS_PER_RUN),
        ),
        ("天赋总级", format!("{}", game.talent_tiers())),
        ("当前角色", HERO_NAMES[game.hero].to_string()),
        ("存档文件", "neon-rift-v2.json".to_string()),
        (
            "自动保存",
            if game.save_dirty {
                "写入中".to_string()
            } else {
                "已同步".to_string()
            },
        ),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let ry = y + 74.0 + i as f32 * 23.0;
        text(label, (x + 30.0) as i32, ry as i32, 12, tint(MUTED, 200));
        let vw = text_width(value, 12);
        text(value, (x + w - 30.0 - vw) as i32, ry as i32, 12, TEXT);
        fill_rect(x + 30.0, ry + 17.0, w - 60.0, 1.0, tint(GRID, 150));
    }

    // Two actions, the second one destructive and two-step.  The label
    // follows where the board was opened from, so it never promises a door
    // that is not behind it.
    let back = if game.panel_origin == Scene::Title {
        "返回标题"
    } else {
        "返回聚集地"
    };
    let actions = [back, "清除进度"];
    for (i, label) in actions.iter().enumerate() {
        let ry = y + 254.0 + i as f32 * 36.0;
        let on = game.panel_cursor == i;
        let danger = i == 1;
        let accent = if danger { RED } else { CYAN };
        fill_rect(
            x + 30.0,
            ry,
            w - 60.0,
            30.0,
            if on { tint(accent, 26) } else { tint(DARK, 140) },
        );
        outline_rect(
            x + 30.0,
            ry,
            w - 60.0,
            30.0,
            if on { tint(accent, 220) } else { tint(GRID, 190) },
        );
        let text_color = if on {
            if danger { tint(RED, 255) } else { YELLOW }
        } else {
            tint(TEXT, 205)
        };
        let shown = if danger && on && game.panel_armed {
            "再按一次确认清除"
        } else {
            label
        };
        text(shown, (x + 44.0) as i32, (ry + 9.0) as i32, 12, text_color);
    }
}

unsafe fn panel_options(game: &Game, x: f32, y: f32, w: f32) {
    let rows = [
        (
            "特效密度",
            if game.save.fx_lite { "精简" } else { "完整" }.to_string(),
            "粒子与火花数量",
        ),
        (
            "屏幕震动",
            if game.save.shake { "开" } else { "关" }.to_string(),
            "受击与爆炸的抖动",
        ),
        (
            "动态天气",
            if game.save.weather { "开" } else { "关" }.to_string(),
            "雨、灰烬与数据流",
        ),
        (
            "目标帧率",
            format!("{}", game.save.fps),
            "跟随显示器刷新率",
        ),
    ];
    for (i, (label, value, desc)) in rows.iter().enumerate() {
        let ry = y + 100.0 + i as f32 * 54.0;
        let on = game.panel_cursor == i;
        fill_rect(x + 20.0, ry, w - 40.0, 46.0, if on { tint(CYAN, 22) } else { tint(DARK, 130) });
        if on {
            fill_rect(x + 20.0, ry, 3.0, 46.0, CYAN);
        }
        outline_rect(
            x + 20.0,
            ry,
            w - 40.0,
            46.0,
            if on { tint(CYAN, 195) } else { tint(GRID, 175) },
        );
        text(label, (x + 34.0) as i32, (ry + 7.0) as i32, 14, if on { YELLOW } else { TEXT });
        text(desc, (x + 34.0) as i32, (ry + 27.0) as i32, 12, tint(MUTED, 190));
        let vw = text_width(value, 14);
        text(value, (x + w - 34.0 - vw) as i32, (ry + 8.0) as i32, 14, CYAN);
    }
}
