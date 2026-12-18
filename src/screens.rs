//! Boot sequence, title screen and the shelter hub with its terminals.
//!
//! Everything here is presentation only: the rules live in `game.rs`.  The
//! three screens share one visual language — a dark plate, a cyan rule, a
//! magenta spine — so the boot cut-scene, the title and the camp read as the
//! same machine.

use crate::actor_frames::HERO_NAMES;
use crate::paint;
use crate::backgrounds;
use crate::game::{
    self, hub_stall_x, Game, Panel, Scene, BOOT_LEN, CHAPTERS, HUB_FIRE_X, HUB_FLOOR_Y,
    HUB_STATIONS, HUB_TENT_X, HUB_WORLD_W, KIT_COUNT, KIT_STOCK_MAX, LAMP_COUNT, LAMPS,
    NODE_COUNT, PANEL_SAVE_PAGES,
};
use crate::talents;
use crate::palette::{
    tint, BG, BOSS, CYAN, DARK, GREEN, GRID, MAGENTA, MUTED, ORANGE, PANEL, RED, TEXT, YELLOW,
};
use crate::vendor_frames::VENDOR_NAMES;
use crate::widgets;
use crate::{
    assets, draw_player, draw_screen_fx, draw_vendor, fill_circle, fill_rect, line, node_color,
    outline_rect, text, text_centered, text_width, vignette, wrap_cjk,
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
    paint::rectangle_gradient_h(
        0,
        0,
        470,
        480,
        tint(DARK, 238),
        Color { a: 0, ..DARK },
    );
    paint::rectangle_gradient_v(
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
    text("霓虹裂隙", 60, 88 + bob as i32, 24, tint(MAGENTA, 150));
    text("霓虹裂隙", 64, 88 + bob as i32, 24, tint(CYAN, 150));
    text("霓虹裂隙", 62, 88 + bob as i32, 24, TEXT);
    spaced("NEON RIFT", 64.0, 132, 12, tint(CYAN, 220), 3.0);
    text("残响协议 · 第七次溢出", 64, 154, 12, tint(MUTED, 215));
    fill_rect(64.0, 178.0, 190.0, 2.0, tint(MAGENTA, 190));
    fill_rect(64.0, 178.0, 58.0, 2.0, CYAN);

    // 菜单三行用和面板同一套切角块：标题页是玩家见到的第一块 UI，
    // 它得先把"这个游戏的面板长什么样"交代清楚。
    let rows = ["开始游戏", "存档", "设置"];
    for (i, label) in rows.iter().enumerate() {
        let y = 248 + i as i32 * 42;
        let on = game.title_cursor == i;
        if on {
            widgets::slab(56.0, y as f32 - 8.0, 216.0, 32.0, tint(CYAN, 28));
            widgets::outline_slab(56.0, y as f32 - 8.0, 216.0, 32.0, tint(CYAN, 190));
            fill_rect(56.0, y as f32 - 8.0, 216.0 - widgets::CUT, 2.0, CYAN);
            fill_rect(56.0, y as f32 - 8.0, 2.0, 32.0, tint(CYAN, 130));
            paint::triangle(
                Vector2 { x: 40.0, y: y as f32 + 8.0 },
                Vector2 { x: 40.0, y: y as f32 - 2.0 },
                Vector2 { x: 50.0, y: y as f32 + 3.0 },
                YELLOW,
            );
        }
        text(
            label,
            70,
            y,
            14,
            if on { YELLOW } else { tint(TEXT, 205) },
        );
        if on {
            text("›", 248, y, 14, tint(CYAN, 230));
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
    // 右侧那组内容常驻不变量，右对齐到版心，不让它看起来像第三列数据的延续。
    text("63 房 · 36 枪 · 60 增幅", 424, 446, 12, tint(MUTED, 185));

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
    p.anim = game.time * game::IDLE_RATE;

    // Pool lamp: a soft cyan disc under the boots plus a cone of light.
    fill_circle(486.0, 404.0, 44.0, tint(CYAN, 20));
    fill_circle(486.0, 404.0, 26.0, tint(CYAN, 26));
    paint::triangle(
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

/// 灾民临时聚集地: a 1280 px boardwalk camp you walk through freely.  Six
/// stalls stand shoulder to shoulder along it; the camera follows the hero
/// and scrolls with them, and a keeper only greets and opens their terminal
/// once the hero actually walks up to the counter.
pub unsafe fn draw_hub(game: &Game) {
    let cam = game.hub_cam();
    backgrounds::draw_sheet(&assets().backgrounds, 0, game.time, 48.0 + cam);
    if game.save.weather {
        backgrounds::draw_weather(0, game.time);
    }
    // Shelter grade: warmer and darker than the combat room, so the hub never
    // reads as a fight that has not started yet.
    fill_rect(0.0, 0.0, 640.0, 480.0, tint(DARK, 120));
    paint::rectangle_gradient_v(0, 200, 640, 280, Color { a: 0, ..DARK }, tint(DARK, 200));
    vignette(150);

    draw_shelter_props(game.time, cam);

    // A plank floor across the viewport; dash marks and seams scroll with the
    // camera so walking reads as real travel over boards.
    fill_rect(0.0, HUB_FLOOR_Y, 640.0, 56.0, tint(DARK, 236));
    fill_rect(0.0, HUB_FLOOR_Y, 640.0, 1.0, tint(CYAN, 80));
    let mut x = -cam.rem_euclid(18.0);
    while x < 640.0 {
        fill_rect(x, HUB_FLOOR_Y, 9.0, 2.0, tint(ORANGE, 70));
        x += 18.0;
    }
    let mut x = 16.0 - cam.rem_euclid(72.0);
    while x < 640.0 {
        fill_rect(x, HUB_FLOOR_Y + 4.0, 1.0, 52.0, tint(GRID, 170));
        x += 72.0;
    }

    draw_floor_dressing(cam);
    draw_canopy(cam);

    let near = game.hub_near_stall();
    let talking = game.panel == Panel::None;
    // A bow only plays while the hero has just walked up; once the timer runs
    // out the keeper is back on their idle loop.
    let greet_elapsed = if game.hub_greet_t > 0.0 {
        Some(crate::game::HUB_GREET_LEN - game.hub_greet_t)
    } else {
        None
    };
    for (i, (name, _panel, tag)) in HUB_STATIONS.iter().enumerate() {
        let cx = hub_stall_x(i);
        if cx + 70.0 < cam || cx - 70.0 > cam + 640.0 {
            continue;
        }
        let focused = near == Some(i);
        draw_stall_back(cx, cam, i, name, tag, focused, game.time);
        draw_vendor_at(
            i,
            cx,
            cam,
            focused && talking,
            greet_elapsed.filter(|_| focused),
            game.time,
        );
        draw_stall_front(cx, cam, i, focused);
    }

    // 主角：脚底中心就是 hub_x；朝向、步态和战斗里是同一套帧。打开面板时
    // 站定不动，把注意力让给面板。
    let sx = game.hub_x - cam;
    let mut p = game::Player::default();
    p.rect.x = sx - p.rect.w * 0.5;
    p.rect.y = HUB_FLOOR_Y - p.rect.h;
    p.facing = game.hub_facing;
    p.on_ground = true;
    p.vx = if game.panel == Panel::None {
        game.hub_vx
    } else {
        0.0
    };
    p.anim = if game.panel == Panel::None {
        game.hub_anim
    } else {
        0.0
    };
    let glow = near.map(|i| STATION_COLORS[i]).unwrap_or(CYAN);
    fill_circle(sx, HUB_FLOOR_Y, 34.0, tint(glow, 22));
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

/// 灯串：相邻两家摊位之间挂一条，皮线垂一点弧，灯泡按布色轮着亮。
unsafe fn draw_string_lights(x0: f32, x1: f32, y: f32, time: f32, cam: f32) {
    let bulbs = [YELLOW, CYAN, MAGENTA, ORANGE, GREEN];
    // 摊位排紧后两家之间只剩 60 px 的皮线：每 10 px 分一段、每 20 px
    // 挂一只灯泡，窄过道里也看得到整串灯而不是孤零零一颗。
    let n = ((x1 - x0) / 10.0).round().max(2.0) as i32;
    let mut px = x0;
    let mut py = y;
    for k in 1..=n {
        let t = k as f32 / n as f32;
        let wx = x0 + (x1 - x0) * t;
        let wy = y + 4.0 * t * (1.0 - t) * 14.0;
        line(px - cam, py, wx - cam, wy, tint(GRID, 150));
        if k % 2 == 0 {
            let c = bulbs[(k as usize / 2) % bulbs.len()];
            let tw = 150.0
                + ((time * (2.0 + (k as usize % 3) as f32 * 0.5) + k as f32).sin() * 0.5 + 0.5)
                    * 90.0;
            let sx = wx - cam;
            fill_rect(sx, wy, 1.0, 3.0, tint(GRID, 170));
            fill_circle(sx, wy + 4.0, 6.0, tint(c, 24));
            fill_circle(sx, wy + 4.0, 1.9, tint(c, tw as u8));
        }
        px = wx;
        py = wy;
    }
}

/// 营地右端的休息帐篷：A 字帆布、暖光帘口，门口一人宽。
unsafe fn draw_tent(x: f32, time: f32) {
    let base = HUB_FLOOR_Y;
    // 拉绳与地钉。
    line(x, 292.0, x - 116.0, base, tint(GRID, 150));
    line(x, 292.0, x + 116.0, base, tint(GRID, 150));
    // 外帐：两片帆布，右片略亮，拼出一道中脊。
    paint::triangle(
        Vector2 { x, y: 288.0 },
        Vector2 { x: x - 96.0, y: base },
        Vector2 { x, y: base },
        tint(PANEL, 246),
    );
    paint::triangle(
        Vector2 { x, y: 288.0 },
        Vector2 { x, y: base },
        Vector2 { x: x + 96.0, y: base },
        tint(PANEL, 232),
    );
    // 布边与缝线：从顶到底的经线。
    for (ex, ey) in [(x - 96.0, base), (x + 96.0, base)] {
        line(x, 288.0, ex, ey, tint(CYAN, 130));
    }
    for (tx, ty) in [(x - 32.0, base), (x + 32.0, base)] {
        line(x, 296.0, tx, ty, tint(GRID, 120));
    }
    // 帘口：暗着的内帐，再往里是一盏暖灯。
    paint::triangle(
        Vector2 { x, y: 322.0 },
        Vector2 { x: x - 38.0, y: base },
        Vector2 { x: x + 38.0, y: base },
        tint(DARK, 250),
    );
    let glow = 0.5 + 0.5 * (time * 4.0 + 0.7).sin();
    paint::triangle(
        Vector2 { x, y: 344.0 },
        Vector2 { x: x - 22.0, y: base },
        Vector2 { x: x + 22.0, y: base },
        tint(ORANGE, (46.0 + glow * 26.0) as u8),
    );
    fill_circle(x, 398.0, 16.0, tint(ORANGE, 26));
    fill_circle(x, 398.0, 6.0, tint(YELLOW, 190));
    fill_rect(x - 1.0, 400.0, 2.0, 24.0, tint(DARK, 240));
    // 两片掀起扎好的门帘。
    paint::triangle(
        Vector2 { x, y: 322.0 },
        Vector2 { x: x - 38.0, y: base },
        Vector2 { x: x - 26.0, y: base },
        tint(CYAN, 92),
    );
    paint::triangle(
        Vector2 { x, y: 322.0 },
        Vector2 { x: x + 26.0, y: base },
        Vector2 { x: x + 38.0, y: base },
        tint(CYAN, 92),
    );
    // 脊杆与小旗。
    fill_rect(x - 1.0, 276.0, 2.0, 14.0, tint(GRID, 210));
    paint::triangle(
        Vector2 { x: x + 1.0, y: 276.0 },
        Vector2 { x: x + 18.0, y: 281.0 },
        Vector2 { x: x + 1.0, y: 286.0 },
        MAGENTA,
    );
}

/// 入口左侧的篝火：石圈、柴、火舌与往上飘的火星。
unsafe fn draw_campfire(x: f32, y: f32, time: f32) {
    let flicker = 0.5 + 0.5 * (time * 7.0).sin();
    fill_circle(x, y - 10.0, 54.0, tint(ORANGE, (10.0 + flicker * 8.0) as u8));
    fill_circle(x, y - 8.0, 28.0, tint(ORANGE, 24));
    // 石圈。
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU + 0.3;
        fill_circle(x + a.cos() * 17.0, y + 2.0 + a.sin() * 3.0, 2.6, tint(PANEL, 240));
    }
    // 柴。
    line(x - 10.0, y + 3.0, x + 8.0, y - 2.0, tint(ORANGE, 150));
    line(x + 10.0, y + 3.0, x - 8.0, y - 2.0, tint(ORANGE, 130));
    // 火舌。
    for k in 0..5 {
        let h = 8.0 + hash01((time * 8.0) as u32 * 5 + k) * 14.0;
        let dx = (k as f32 - 2.0) * 2.3;
        paint::triangle(
            Vector2 { x: x + dx, y: y - h },
            Vector2 { x: x + dx - 3.2, y: y + 2.0 },
            Vector2 { x: x + dx + 3.2, y: y + 2.0 },
            tint(if k % 2 == 0 { ORANGE } else { YELLOW }, 200),
        );
    }
    // 火星。
    for k in 0..4 {
        let p = (time * 0.55 + k as f32 * 0.27).fract();
        let ex = x + (hash01(k * 13 + 5) - 0.5) * 16.0 + (time * 2.0 + k as f32).sin() * 3.0;
        let ey = y - 6.0 - p * 34.0;
        fill_circle(ex, ey, 1.2, tint(YELLOW, (180.0 * (1.0 - p)) as u8));
    }
}

/// 货箱与铁桶：散在摊与摊之间，全是布景，不挡路也不拦人。
unsafe fn draw_camp_crate(x: f32, y: f32, w: f32, h: f32, kind: usize) {
    if kind == 2 {
        fill_rect(x + 2.0, y, w - 4.0, h, tint(PANEL, 240));
        fill_circle(x + w * 0.5, y + 3.0, (w - 4.0) * 0.5, tint(PANEL, 248));
        fill_rect(x + 2.0, y + 1.0, w - 4.0, 1.0, tint(GRID, 200));
        fill_rect(x + 2.0, y + h - 3.0, w - 4.0, 1.0, tint(ORANGE, 90));
        outline_rect(x + 2.0, y, w - 4.0, h, tint(GRID, 215));
        return;
    }
    fill_rect(x, y, w, h, tint(PANEL, 238));
    outline_rect(x, y, w, h, tint(GRID, 225));
    fill_rect(x + 2.0, y + 2.0, w - 4.0, 1.0, tint(ORANGE, 75));
    line(x + 2.0, y + h - 2.0, x + w - 2.0, y + 2.0, tint(GRID, 170));
    if kind == 1 {
        fill_rect(x + 2.0, y + h * 0.5, w - 4.0, 1.0, tint(GRID, 180));
    }
}

/// 营地布景（世界坐标）：灯串、休息帐篷、篝火、货箱与铁桶。帐篷与篝火
/// 都在摊位背后一层的深度上，地板随后盖住它们的底边。摊位排紧之后，
/// 帐篷收在右端、篝火守在左端，货箱只塞进摊位之间的窄缝里。
unsafe fn draw_shelter_props(time: f32, cam: f32) {
    // 相邻摊位之间的灯串。
    for i in 0..HUB_STATIONS.len().saturating_sub(1) {
        let x0 = hub_stall_x(i) + 44.0;
        let x1 = hub_stall_x(i + 1) - 44.0;
        if x1 < cam - 10.0 || x0 > cam + 650.0 {
            continue;
        }
        draw_string_lights(x0, x1, 212.0 + (i % 2) as f32 * 4.0, time, cam);
    }

    // 右端的休息帐篷。
    let tx = HUB_TENT_X;
    if tx + 140.0 > cam && tx - 140.0 < cam + 640.0 {
        draw_tent(tx - cam, time);
    }

    // 左端入口旁的篝火。
    let fx = HUB_FIRE_X - cam;
    if fx > -70.0 && fx < 700.0 {
        draw_campfire(fx, HUB_FLOOR_Y - 6.0, time);
    }

    // 货箱、铁皮盒、铁桶：塞在摊位之间的过道与营地两头。
    for (wx, wy, ww, wh, kind) in [
        (160.0, 400.0, 26.0, 24.0, 0u8),
        (188.0, 410.0, 16.0, 14.0, 1),
        (316.0, 402.0, 24.0, 22.0, 0),
        (342.0, 411.0, 16.0, 13.0, 2),
        (468.0, 404.0, 22.0, 20.0, 0),
        (766.0, 402.0, 24.0, 22.0, 2),
        (792.0, 410.0, 16.0, 14.0, 1),
        (906.0, 398.0, 28.0, 26.0, 0),
        (936.0, 406.0, 22.0, 20.0, 1),
        (1198.0, 402.0, 24.0, 22.0, 0),
        (1226.0, 410.0, 18.0, 14.0, 1),
    ] {
        let sx = wx - cam;
        if sx + ww < -4.0 || sx > 644.0 {
            continue;
        }
        draw_camp_crate(sx, wy, ww, wh, kind as usize);
    }
}

/// 地板上的生活痕迹：帐篷前的花毯、篝火边的垫子、帐篷口两条铺盖、几片
/// 纸屑。这些要等木地板铺好之后才画，所以它们真的"落在地上"。
unsafe fn draw_floor_dressing(cam: f32) {
    // 帐篷口的花毯与入口篝火边的小垫子。
    for (wx, half, c) in [(HUB_TENT_X, 52.0_f32, MAGENTA), (HUB_FIRE_X, 32.0, CYAN)] {
        let sx = wx - cam;
        if sx + half < -10.0 || sx - half > 650.0 {
            continue;
        }
        fill_rect(sx - half, HUB_FLOOR_Y + 6.0, half * 2.0, 16.0, tint(c, 42));
        outline_rect(sx - half, HUB_FLOOR_Y + 6.0, half * 2.0, 16.0, tint(c, 96));
        for k in 0..5 {
            fill_rect(
                sx - half + 8.0 + k as f32 * (half * 2.0 - 16.0) / 4.6,
                HUB_FLOOR_Y + 10.0,
                4.0,
                8.0,
                tint(c, 60),
            );
        }
    }
    // 帐篷口的两条铺盖：卷起的睡袋与一只枕头。
    for (wx, c) in [(HUB_TENT_X - 30.0, CYAN), (HUB_TENT_X + 42.0, MAGENTA)] {
        let sx = wx - cam;
        if sx + 46.0 < 0.0 || sx - 46.0 > 640.0 {
            continue;
        }
        // 只占可见地板那一条（424..448），底下的 HUD 条不会把它盖住。
        fill_rect(sx - 18.0, HUB_FLOOR_Y + 8.0, 36.0, 10.0, tint(PANEL, 240));
        fill_rect(sx - 18.0, HUB_FLOOR_Y + 8.0, 36.0, 2.0, tint(c, 150));
        fill_rect(sx - 14.0, HUB_FLOOR_Y + 11.0, 10.0, 5.0, tint(TEXT, 120));
        fill_circle(sx + 18.0, HUB_FLOOR_Y + 13.0, 5.0, tint(PANEL, 240));
        fill_circle(sx + 18.0, HUB_FLOOR_Y + 13.0, 2.4, tint(c, 120));
        outline_rect(sx - 18.0, HUB_FLOOR_Y + 8.0, 36.0, 10.0, tint(GRID, 200));
    }
    // 木屑与纸片。
    for (wx, dy, w, c) in [
        (24.0_f32, 14.0_f32, 5.0_f32, GRID),
        (88.0, 17.0, 3.0, MUTED),
        (170.0, 13.0, 6.0, GRID),
        (250.0, 18.0, 4.0, MUTED),
        (330.0, 14.0, 5.0, GRID),
        (420.0, 17.0, 3.0, MUTED),
        (520.0, 15.0, 4.0, GRID),
        (640.0, 14.0, 5.0, GRID),
        (730.0, 17.0, 3.0, MUTED),
        (840.0, 14.0, 4.0, MUTED),
        (884.0, 18.0, 5.0, GRID),
        (1020.0, 16.0, 3.0, MUTED),
        (1160.0, 18.0, 5.0, GRID),
        (1250.0, 14.0, 4.0, MUTED),
    ] {
        let sx = wx - cam;
        if sx + w < 0.0 || sx > 640.0 {
            continue;
        }
        fill_rect(sx, HUB_FLOOR_Y + dy, w, 1.0, tint(c, 90));
    }
}

/// A tarpaulin strung over the whole camp.  Without it the upper third of
/// the hub is empty sky, and the camp reads as six isolated boxes.
unsafe fn draw_canopy(cam: f32) {
    fill_rect(0.0, 168.0, 640.0, 22.0, tint(DARK, 240));
    fill_rect(0.0, 168.0, 640.0, 1.0, tint(GRID, 240));
    fill_rect(0.0, 189.0, 640.0, 3.0, tint(GRID, 210));
    fill_rect(0.0, 190.0, 640.0, 1.0, tint(ORANGE, 70));
    // 条纹按世界坐标取模：走起来时顶棚钉在营地头上，不跟着屏幕走。
    let mut x = -cam.rem_euclid(64.0) - 64.0;
    while x < 700.0 {
        fill_rect(x, 169.0, 12.0, 20.0, tint(MAGENTA, 38));
        x += 64.0;
    }
    // Scalloped valance: one triangle per 32 px, alternating deep and light.
    let mut wx = (cam / 32.0).floor() * 32.0 - 32.0;
    while wx < cam + 672.0 {
        let sx = wx - cam;
        let c = if ((wx / 32.0) as i32) % 2 == 0 {
            tint(PANEL, 245)
        } else {
            tint(DARK, 235)
        };
        paint::triangle(
            Vector2 { x: sx, y: 191.0 },
            Vector2 { x: sx + 32.0, y: 191.0 },
            Vector2 { x: sx + 16.0, y: 206.0 },
            c,
        );
        wx += 32.0;
    }
    // Guy ropes at both ends of the camp: only visible when you walk there.
    for (wx, ex) in [(6.0_f32, 0.0_f32), (HUB_WORLD_W - 6.0, HUB_WORLD_W)] {
        let sx = wx - cam;
        if (-20.0..660.0).contains(&sx) {
            line(sx, 170.0, ex - cam, 424.0, tint(GRID, 150));
        }
    }
}

/// Everything behind the vendor: legs, back board, badge and signage.
///
/// The stall is drawn in three passes so a vendor can stand inside it —
/// `_back`, the vendor sprite, then `_front` — and the counter covers their
/// feet instead of the whole stall covering the person.
unsafe fn draw_stall_back(
    cx: f32,
    cam: f32,
    index: usize,
    name: &str,
    tag: &str,
    selected: bool,
    time: f32,
) {
    let cx = cx - cam;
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
    if selected {
        // 底色也压一点 accent：六块背板并排时，1 px 描边不够抢眼。
        fill_rect(cx - 40.0, top, 80.0, 84.0, tint(accent, 20));
    }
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
    // 招牌：名字和职能挤在同一块牌上。分开放的话，中间那行职能会
    // 飘在半空，既不属于牌子也不属于背板。
    let sign_y = 230.0;
    fill_rect(cx - 34.0, sign_y, 68.0, 38.0, tint(DARK, 242));
    outline_rect(
        cx - 34.0,
        sign_y,
        68.0,
        38.0,
        tint(accent, if selected { 235 } else { 95 }),
    );
    fill_rect(cx - 34.0, sign_y, 68.0, 2.0, tint(accent, if selected { 245 } else { 115 }));
    text_centered(
        name,
        cx,
        (sign_y + 6.0) as i32,
        12,
        if selected { YELLOW } else { tint(TEXT, 225) },
    );
    text_centered(
        tag,
        cx,
        (sign_y + 23.0) as i32,
        12,
        tint(accent, if selected { 215 } else { 145 }),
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
        paint::triangle(
            Vector2 { x: cx, y: ay + 7.0 },
            Vector2 { x: cx - 5.0, y: ay },
            Vector2 { x: cx + 5.0, y: ay },
            YELLOW,
        );
    }
}

/// The counter, drawn over the vendor so they stand behind the boards.
unsafe fn draw_stall_front(cx: f32, cam: f32, index: usize, selected: bool) {
    let cx = cx - cam;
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
unsafe fn draw_vendor_at(
    index: usize,
    world_cx: f32,
    cam: f32,
    focused: bool,
    greet: Option<f32>,
    time: f32,
) {
    let cx = world_cx + VENDOR_OFFSET - cam;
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
        // 档案: a three-drawer cabinet.  Three stacked boxes with a pull on
        // each — the one silhouette that reads as "records" at 40 px.
        4 => {
            fill_rect(cx - 10.0, cy - 11.0, 20.0, 23.0, tint(c, 195));
            for k in 0..3 {
                let dy = cy - 9.0 + k as f32 * 7.0;
                fill_rect(cx - 8.0, dy, 16.0, 6.0, tint(DARK, 215));
                fill_rect(cx - 3.0, dy + 2.0, 6.0, 2.0, tint(c, 230));
            }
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
    widgets::slab(0.0, 0.0, 640.0, 54.0, tint(DARK, 240));
    fill_rect(0.0, 54.0, 640.0, 1.0, tint(CYAN, 120));
    fill_rect(0.0, 0.0, 3.0, 54.0, MAGENTA);

    text("灾民临时聚集地", 14, 8, 14, CYAN);
    text("SHELTER 07 · 裂隙前最后一站", 14, 30, 12, tint(MUTED, 210));

    // 右侧三列：标签和值都右对齐到各自的列尾，三个数字成一条竖线，
    // 而不是三串长短不一的字。
    let cols = [
        (
            "残响",
            format!("{}", game.save.echoes),
            GREEN,
            500.0,
        ),
        (
            "轮次",
            format!("{}", game.save.runs),
            tint(MUTED, 230),
            566.0,
        ),
        (
            "最佳",
            format!("{}/{}", game.save.best_room, crate::game::MAX_ROOMS_PER_RUN),
            tint(MUTED, 230),
            628.0,
        ),
    ];
    for (label, value, color, right) in cols {
        widgets::text_right(label, right, 10.0, 12, tint(MUTED, 185));
        widgets::text_right(&value, right, 28.0, 12, color);
    }
}

unsafe fn draw_hub_footer(game: &Game) {
    widgets::slab(0.0, 448.0, 640.0, 32.0, tint(DARK, 232));
    fill_rect(0.0, 448.0, 640.0, 1.0, tint(GRID, 210));
    // 走到柜台前才出现「与某交谈」，走在两摊之间只提示能随便走；返回键
    // 统一叫 ST（手柄 Start），桌面上映射到 Start 的那颗键也一样。
    let mut x = 16.0;
    if let Some(i) = game.hub_near_stall() {
        let talk = format!("与{}交谈", VENDOR_NAMES[i]);
        x += widgets::key_hint(x, 459.0, "A", &talk, 12, CYAN) + 14.0;
        x += widgets::key_hint(x, 459.0, "←/→", "走动", 12, tint(MUTED, 205)) + 16.0;
    } else {
        x += widgets::key_hint(x, 459.0, "←/→", "自由走动", 12, tint(MUTED, 205)) + 16.0;
    }
    widgets::key_hint(x, 459.0, "ST", "回到标题", 12, tint(MUTED, 205));

    let kits = game.save.kit_shield + game.save.kit_coins + game.save.kit_health;
    widgets::text_right(
        &format!("待命补给 {} 件", kits),
        624.0,
        459.0,
        12,
        if kits > 0 { tint(GREEN, 225) } else { tint(MUTED, 175) },
    );
}

// -------------------------------------------------------------- panels ----

unsafe fn draw_panel(game: &Game) {
    fill_rect(0.0, 0.0, 640.0, 480.0, tint(DARK, 206));

    let (x, y, w, h) = (52.0_f32, 44.0_f32, 536.0_f32, 392.0_f32);
    widgets::plate(x, y, w, h, CYAN, 254);
    widgets::masthead(x, y + 12.0, w, game.panel.title(), game.panel.subtitle(), CYAN);
    let back = "ST 返回";
    text(
        back,
        (x + w - 20.0 - text_width(back, 12)) as i32,
        (y + 14.0) as i32,
        12,
        tint(MUTED, 190),
    );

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
        text_centered(&game.toast, x + w * 0.5, (y + h - 56.0) as i32, 12, tint(YELLOW, a));
    }
    fill_rect(x + 24.0, y + h - 34.0, w - 48.0, 1.0, tint(GRID, 205));
    fill_rect(x + 24.0, y + h - 34.0, 72.0, 1.0, tint(CYAN, 150));
    text(
        panel_hint(game),
        (x + 26.0) as i32,
        (y + h - 26.0) as i32,
        12,
        tint(MUTED, 200),
    );
}

fn panel_hint(game: &Game) -> &'static str {
    match game.panel {
        Panel::Map => "ST 返回聚集地 · 出发在下方按钮",
        Panel::Roster => "←/→ 换人    A 确认",
        Panel::Talents => "←/→ 换支系    ↑/↓ 选节点    A 安装",
        Panel::Market => "↑/↓ 选择补给    A 购买",
        Panel::Save => match game.panel_page {
            0 => "←/→ 翻页    ↑/↓ 选章",
            1 => "←/→ 翻页    ↑/↓ 选灯",
            _ => "←/→ 翻页    ↑/↓ 选择    A 确认",
        },
        Panel::Options => "↑/↓ 选择    ←/→ 或 A 调整",
        Panel::None => "",
    }
}

/// 序 + 五章 + 终章，一章一格。
const CHAPTER_MARKS: [&str; NODE_COUNT] = ["序", "一", "二", "三", "四", "五", "终"];

unsafe fn panel_map(game: &Game, x: f32, y: f32, w: f32) {
    // 七格链整条居中：左右边距相等，最后一个格子的标签才不会贴到面板边。
    let top = y + 108.0;
    let step = 62.0;
    let span = step * (NODE_COUNT - 1) as f32 + 18.0;
    let start = x + (w - span) * 0.5 + 9.0;
    for i in 0..NODE_COUNT {
        let cx = start + i as f32 * step;
        // 一格是这一层，不再是"这一格抽到了什么"：房间图是进门才长的，
        // 基地能预告的只有层数与这一章的档案灯。
        let kind = crate::game::NodeKind::Combat;
        let c = node_color(kind);
        if i > 0 {
            let px = start + (i - 1) as f32 * step;
            line(px + 10.0, top, cx - 10.0, top, tint(GRID, 240));
        }
        if i == 0 {
            fill_rect(cx - 1.0, top - 6.0, 2.0, 12.0, tint(TEXT, 210));
        }
        fill_circle(cx, top, 10.0, tint(DARK, 245));
        // 每层一间首领房，画成方块：圆点是过路，方块是这一层的尽头。
        fill_rect(cx - 4.0, top - 4.0, 8.0, 8.0, c);
        fill_rect(cx - 5.0, top - 0.5, 10.0, 1.5, tint(DARK, 240));
        paint::circle_lines(cx as i32, top as i32, 9.0, tint(c, 220));
        text_centered(
            &format!("{} 间", crate::dungeon::rooms_for_floor(i)),
            cx,
            (top + 16.0) as i32,
            12,
            tint(c, 225),
        );
        // 章节号兼档案灯：走过的那一章是亮的，没走到的是灰的。七份档案就是
        // 这七格，所以不需要另开一页去查。
        let filed = game.save.archives & (1u32 << i) != 0;
        let mark = CHAPTER_MARKS[i];
        text_centered(
            mark,
            cx,
            (top - 30.0) as i32,
            12,
            if filed { tint(c, 245) } else { tint(MUTED, 130) },
        );
        if filed {
            fill_circle(cx, top - 40.0, 1.6, tint(c, 220));
        }
    }

    // 终局预告做成一条横幅：这一局最后一道门后面站着谁，是出发前最该
    // 读到的一句话，所以它占一整行，而不是缩在角落。
    let band_y = top + 42.0;
    let (bx, bw) = (x + 22.0, w - 44.0);
    // 这一局的终章身体用哪套配色，横幅就穿哪套色：板子上的预告与最后
    // 那场是真的同一个人。
    let (br, bg, bb) = crate::sprites::boss_accent(game.boss_variant);
    let boss_color = Color { r: br, g: bg, b: bb, a: 255 };
    widgets::slab(bx, band_y, bw, 32.0, tint(DARK, 190));
    widgets::outline_slab(bx, band_y, bw, 32.0, tint(boss_color, 110));
    fill_rect(bx, band_y, bw - widgets::CUT, 2.0, tint(boss_color, 180));

    text("终章", (bx + 12.0) as i32, (band_y + 10.0) as i32, 12, tint(MUTED, 205));
    text(
        crate::game::Game::keeper_of(crate::game::NODE_COUNT - 1),
        (bx + 52.0) as i32,
        (band_y + 10.0) as i32,
        12,
        boss_color,
    );
    let (or_, og, ob) = game.boss_omen.color();
    let omen_color = Color { r: or_, g: og, b: ob, a: 255 };
    text("预兆", (bx + 128.0) as i32, (band_y + 10.0) as i32, 12, tint(MUTED, 190));
    text(
        game.boss_omen.label(),
        (bx + 168.0) as i32,
        (band_y + 10.0) as i32,
        12,
        omen_color,
    );
    // 档案柜的读数：这一行的七个灯里已经点亮几份。
    let filed = game.save.archives.count_ones();
    widgets::text_right(
        &format!("档案 {}/{}", filed, NODE_COUNT),
        bx + bw - 12.0,
        band_y + 10.0,
        12,
        if filed as usize == NODE_COUNT { YELLOW } else { tint(MUTED, 215) },
    );


    // Supplies waiting for this run.
    let kits = [
        ("护盾", game.save.kit_shield),
        ("弹药", game.save.kit_coins),
        ("口粮", game.save.kit_health),
    ];
    let cell_w = (bw - 24.0) / 3.0;
    for (i, (label, stock)) in kits.iter().enumerate() {
        let kx = bx + i as f32 * (cell_w + 12.0);
        let ky = band_y + 44.0;
        widgets::slab(kx, ky, cell_w, 48.0, tint(DARK, 150));
        widgets::outline_slab(kx, ky, cell_w, 48.0, tint(GRID, 205));
        text(label, (kx + 12.0) as i32, (ky + 8.0) as i32, 12, tint(MUTED, 210));
        widgets::text_right(
            &format!("+{}", stock),
            kx + cell_w - 12.0,
            ky + 24.0,
            12,
            if *stock > 0 { GREEN } else { tint(MUTED, 150) },
        );
        if *stock == 0 {
            text("未装", (kx + 12.0) as i32, (ky + 24.0) as i32, 12, tint(MUTED, 145));
        }
    }

    // The only action on this board.
    let by = band_y + 106.0;
    widgets::button(bx, by, bw, 40.0, CYAN, "A 出发 · 进入裂隙", true);
}

unsafe fn panel_roster(game: &Game, x: f32, y: f32, w: f32) {
    let spec = game::hero_spec(game.hero);
    let (ar, ag, ab) = spec.accent;
    let accent = Color { r: ar, g: ag, b: ab, a: 255 };
    let open = game.hero_unlocked(game.hero);

    // Preview: the actual character sheet, so the pick is not a text claim.
    let card_x = x + 22.0;
    let card_y = y + 76.0;
    let card_w = 184.0;
    let card_h = 150.0;
    widgets::slab(card_x, card_y, card_w, card_h, tint(DARK, 160));
    widgets::outline_slab(card_x, card_y, card_w, card_h, tint(GRID, 205));
    fill_rect(card_x, card_y, card_w - widgets::CUT, 2.0, tint(accent, 150));

    let stage = card_x + card_w * 0.5;
    let floor = card_y + card_h - 22.0;
    fill_circle(stage, floor, 42.0, tint(accent, 16));
    fill_circle(stage, floor, 26.0, tint(accent, 22));
    fill_rect(stage - 62.0, floor, 124.0, 2.0, tint(accent, 80));
    let mut p = game::Player::default();
    p.rect.x = stage - p.rect.w * 0.5;
    p.rect.y = floor - p.rect.h;
    p.facing = 1.0;
    p.on_ground = true;
    p.anim = game.time * game::IDLE_RATE;
    draw_player(&p, game.hero);
    // A locked body is drawn through its own silhouette, so the roster reads
    // as "not yet mine" without hiding what the character looks like.
    if !open {
        fill_rect(card_x + 2.0, card_y + 2.0, card_w - 4.0, card_h - 30.0, tint(DARK, 130));
    }

    text_centered(HERO_NAMES[game.hero], stage, (card_y + 10.0) as i32, 12, accent);
    text_centered(
        &format!("CH-{:03} · {}", game.hero + 1, spec.role),
        stage,
        (card_y + card_h + 6.0) as i32,
        12,
        tint(MUTED, 200),
    );

    // The right column is the character: passive, skill, price, and the four
    // numbers the run would actually start with.
    let sx = card_x + card_w + 20.0;
    let sw = x + w - 22.0 - sx;
    text("被动", sx as i32, (y + 78.0) as i32, 12, tint(MUTED, 200));
    text(
        spec.passive,
        (sx + 46.0) as i32,
        (y + 78.0) as i32,
        12,
        accent,
    );
    text(spec.passive_desc, sx as i32, (y + 94.0) as i32, 12, tint(TEXT, 225));

    text("技能", sx as i32, (y + 116.0) as i32, 12, tint(MUTED, 200));
    text(
        spec.skill,
        (sx + 46.0) as i32,
        (y + 116.0) as i32,
        12,
        accent,
    );
    widgets::text_right(
        &format!("{:.0}s", spec.cd),
        sx + sw,
        y + 116.0,
        12,
        tint(MUTED, 215),
    );
    text(spec.skill_desc, sx as i32, (y + 132.0) as i32, 12, tint(TEXT, 225));

    // Four numbers, in two columns, read off a real run build rather than the
    // hero's row: permanents and base cells are already in them.
    let preview = game.hero_preview(game.hero);
    let stats = [
        ("生命", format!("{}", preview.max_hp)),
        ("护盾", format!("{}", preview.shield_cap)),
        ("移速", format!("{:.0}%", spec.speed * 100.0)),
        ("伤害", format!("{}", preview.damage + spec.power)),
    ];
    for (i, (label, value)) in stats.iter().enumerate() {
        let col = sw * 0.5;
        let cx = sx + (i % 2) as f32 * col;
        let cy = y + 156.0 + (i / 2) as f32 * 24.0;
        text(label, cx as i32, cy as i32, 12, tint(MUTED, 205));
        widgets::text_right(value, cx + col - 22.0, cy, 12, tint(TEXT, 235));
    }

    fill_rect(sx, y + 204.0, sw, 1.0, tint(GRID, 190));
    if open {
        text(
            if game.hero == game.save.hero {
                "当前出战"
            } else {
                "A 选为出战"
            },
            sx as i32,
            (y + 212.0) as i32,
            12,
            if game.hero == game.save.hero {
                GREEN
            } else {
                tint(YELLOW, 230)
            },
        );
    } else {
        let cost = spec.unlock;
        let afford = game.save.echoes >= cost;
        text(
            &format!("A 解锁 · {} 残响", cost),
            sx as i32,
            (y + 212.0) as i32,
            12,
            if afford { YELLOW } else { tint(RED, 220) },
        );
        widgets::text_right(
            &format!("持有 {}", game.save.echoes),
            sx + sw,
            y + 212.0,
            12,
            if afford { tint(GREEN, 230) } else { tint(MUTED, 200) },
        );
    }

    // Seven name chips along the bottom.
    let chip_w = 64.0;
    let chip_gap = 4.0;
    let row_w = HERO_NAMES.len() as f32 * chip_w + (HERO_NAMES.len() as f32 - 1.0) * chip_gap;
    let first = x + (w - row_w) * 0.5;
    for (i, name) in HERO_NAMES.iter().enumerate() {
        let bx = first + i as f32 * (chip_w + chip_gap);
        let by = y + 300.0;
        let on = i == game.hero;
        let unlocked = game.hero_unlocked(i);
        let (cr, cg, cb) = game::hero_spec(i).accent;
        let chip_accent = Color { r: cr, g: cg, b: cb, a: 255 };
        if on {
            widgets::slab(bx, by, chip_w, 26.0, tint(chip_accent, 32));
            widgets::outline_slab(bx, by, chip_w, 26.0, chip_accent);
            fill_rect(bx, by, chip_w - widgets::CUT, 2.0, chip_accent);
        } else {
            widgets::slab(bx, by, chip_w, 26.0, tint(DARK, 160));
            widgets::outline_slab(bx, by, chip_w, 26.0, tint(GRID, 200));
        }
        text_centered(
            name,
            bx + chip_w * 0.5,
            (by + 7.0) as i32,
            12,
            if on {
                YELLOW
            } else if unlocked {
                tint(TEXT, 205)
            } else {
                tint(MUTED, 155)
            },
        );
        // A locked chip carries a red pip: the roster has to show the size of
        // the drawer without a second screen.
        if !unlocked {
            fill_rect(bx + 3.0, by + 3.0, 4.0, 4.0, tint(RED, 220));
        }
    }
}

fn branch_color(branch: talents::Branch) -> Color {
    let (r, g, b) = branch.color();
    Color::new(r, g, b, 255)
}

unsafe fn panel_talents(game: &Game, x: f32, y: f32, w: f32) {
    let board = talents::of(&game.save);
    let cur = talents::Branch::ALL[game.talent_branch.min(talents::BRANCHES - 1)];

    // 五条支系横排。每条只占一个窄格：名字两字、右侧层数，正好一条读完。
    let tab_w = 94.0;
    let gap = 5.0;
    let start = x + 22.0;
    for (i, branch) in talents::Branch::ALL.iter().enumerate() {
        let bx = start + i as f32 * (tab_w + gap);
        let on = i == game.talent_branch.min(talents::BRANCHES - 1);
        let c = branch_color(*branch);
        if on {
            widgets::slab(bx, y + 72.0, tab_w, 26.0, tint(c, 46));
            widgets::outline_slab(bx, y + 72.0, tab_w, 26.0, tint(c, 220));
            fill_rect(bx, y + 72.0, tab_w - widgets::CUT, 2.0, c);
        } else {
            widgets::slab(bx, y + 72.0, tab_w, 26.0, tint(DARK, 150));
            widgets::outline_slab(bx, y + 72.0, tab_w, 26.0, tint(GRID, 185));
        }
        let level = board.level(*branch);
        text(
            branch.label(),
            (bx + 7.0) as i32,
            (y + 80.0) as i32,
            12,
            if on { TEXT } else { tint(MUTED, 205) },
        );
        widgets::text_right(
            &format!("{}/{}", level, talents::LAYERS),
            bx + tab_w - 6.0,
            y + 80.0,
            12,
            if level >= talents::LAYERS {
                tint(GREEN, 230)
            } else if on {
                tint(c, 235)
            } else {
                tint(MUTED, 190)
            },
        );
    }

    // 支系的一句话 + 盘上与手头的残响。
    text(cur.motto(), (x + 24.0) as i32, (y + 104.0) as i32, 12, tint(MUTED, 195));
    widgets::text_right(
        &format!("全盘 {}/{}", board.total(), talents::NODE_TOTAL),
        x + w - 150.0,
        y + 104.0,
        12,
        tint(MUTED, 180),
    );
    widgets::text_right(
        &format!("残响 {}", game.save.echoes),
        x + w - 24.0,
        y + 104.0,
        12,
        GREEN,
    );

    // 当前层的五张候补。选中一张只是光标，装上才扣残响。
    let layer = board.offer(cur);
    let nodes = board.offer_nodes(cur);
    let cx = x + 24.0;
    let cw = w - 48.0;
    for slot in 0..talents::SLOTS {
        let ry = y + 122.0 + slot as f32 * 44.0;
        let on = game.panel_cursor == slot && layer.is_some();
        let node = &nodes[slot];
        let c = branch_color(cur);
        match layer {
            None => {
                widgets::slab(cx, ry, cw, 40.0, tint(DARK, 120));
                widgets::outline_slab(cx, ry, cw, 40.0, tint(GRID, 150));
                text(
                    "这一支已经通顶",
                    (cx + 34.0) as i32,
                    (ry + 15.0) as i32,
                    12,
                    tint(MUTED, 170),
                );
            }
            Some(_) => {
                if on {
                    widgets::slab(cx, ry, cw, 40.0, tint(c, 30));
                    widgets::outline_slab(cx, ry, cw, 40.0, tint(c, 215));
                    fill_rect(cx, ry, 4.0, 40.0, c);
                    fill_rect(cx + 4.0, ry, cw - 4.0 - widgets::CUT, 1.0, tint(c, 190));
                } else {
                    widgets::slab(cx, ry, cw, 40.0, tint(DARK, 150));
                    widgets::outline_slab(cx, ry, cw, 40.0, tint(GRID, 195));
                    fill_rect(cx, ry, 3.0, 40.0, tint(c, 130));
                }
                // 图标：一个 12 px 的汉字，和名字同色系，比画小图标省地方。
                text(
                    node.icon,
                    (cx + 13.0) as i32,
                    (ry + 5.0) as i32,
                    12,
                    if on { c } else { tint(c, 170) },
                );
                text(
                    node.name,
                    (cx + 33.0) as i32,
                    (ry + 5.0) as i32,
                    12,
                    if on { YELLOW } else { TEXT },
                );
                widgets::text_right(
                    &format!("{} {}", node.kind.label(), node.value()),
                    cx + cw - 14.0,
                    ry + 5.0,
                    12,
                    if on { tint(c, 245) } else { tint(c, 205) },
                );
                // 第二行：价格在右，技能说明式的"第几层"在左，读起来先贵后深。
                text(
                    &format!("第 {} 层", layer.unwrap_or(0) + 1),
                    (cx + 33.0) as i32,
                    (ry + 21.0) as i32,
                    12,
                    tint(MUTED, 175),
                );
                let afford = game.save.echoes >= node.cost;
                widgets::text_right(
                    &format!("{} 残响", node.cost),
                    cx + cw - 14.0,
                    ry + 21.0,
                    12,
                    if afford { GREEN } else { tint(RED, 215) },
                );
            }
        }
    }

}

unsafe fn panel_market(game: &Game, x: f32, y: f32, w: f32) {
    widgets::text_right(
        &format!("残响 {}", game.save.echoes),
        x + w - 24.0,
        y + 80.0,
        12,
        GREEN,
    );
    for i in 0..KIT_COUNT {
        let ry = y + 100.0 + i as f32 * 62.0;
        let on = game.panel_cursor == i;
        if on {
            widgets::slab(x + 22.0, ry, w - 44.0, 54.0, tint(ORANGE, 24));
            widgets::outline_slab(x + 22.0, ry, w - 44.0, 54.0, tint(ORANGE, 210));
            fill_rect(x + 22.0, ry, w - 44.0 - widgets::CUT, 2.0, ORANGE);
            fill_rect(x + 22.0, ry + 2.0, 2.0, 50.0, tint(ORANGE, 120));
        } else {
            widgets::slab(x + 22.0, ry, w - 44.0, 54.0, tint(DARK, 150));
            widgets::outline_slab(x + 22.0, ry, w - 44.0, 54.0, tint(GRID, 195));
        }
        text(
            game::kit_name(i),
            (x + 38.0) as i32,
            (ry + 8.0) as i32,
            12,
            if on { YELLOW } else { TEXT },
        );
        text(
            game::kit_effect(i),
            (x + 38.0) as i32,
            (ry + 30.0) as i32,
            12,
            tint(MUTED, 200),
        );

        let stock = game.kit_stock(i);
        widgets::text_right(
            &format!("持有 {}/{}", stock, KIT_STOCK_MAX),
            x + w - 40.0,
            ry + 8.0,
            12,
            if stock > 0 { tint(GREEN, 225) } else { tint(MUTED, 175) },
        );
        let cost = game::kit_cost(i);
        let (label, color) = if stock >= KIT_STOCK_MAX {
            ("已装满".to_string(), tint(MUTED, 185))
        } else if game.save.echoes >= cost {
            (format!("{} 残响", cost), GREEN)
        } else {
            (format!("{} 残响", cost), tint(RED, 220))
        };
        widgets::text_right(&label, x + w - 40.0, ry + 30.0, 12, color);
    }
    text(
        "补给在出发时生效，一轮用完",
        (x + 24.0) as i32,
        (y + 310.0) as i32,
        12,
        tint(MUTED, 170),
    );
}

unsafe fn panel_save(game: &Game, x: f32, y: f32, w: f32) {
    // 三个抽屉：七章档案、灯牌墙、统计。页签常驻在标题下，翻页的时候
    // 手指不用猜自己在哪一页。
    let tabs = ["七章", "灯牌", "统计"];
    let mut tx = x + 28.0;
    for (i, label) in tabs.iter().enumerate() {
        let tw = text_width(label, 12) + 24.0;
        let on = game.panel_page == i;
        if on {
            widgets::slab(tx, y + 68.0, tw, 20.0, tint(CYAN, 24));
            fill_rect(tx, y + 68.0, tw, 2.0, tint(CYAN, 215));
        }
        text_centered(
            label,
            tx + tw * 0.5,
            (y + 72.0) as i32,
            12,
            if on { YELLOW } else { tint(MUTED, 175) },
        );
        tx += tw + 6.0;
    }

    match game.panel_page.min(PANEL_SAVE_PAGES - 1) {
        0 => save_archives(game, x, y, w),
        1 => save_lamps(game, x, y, w),
        _ => save_stats(game, x, y, w),
    }
}

/// 第一页：七章档案。每格是一份卷宗，走过的亮着，没走到的只剩一个
/// 空壳——这和地图板上的七个小点是同一件事，只是这里给得出人名。
unsafe fn save_archives(game: &Game, x: f32, y: f32, w: f32) {
    let cell_w = 62.0;
    let gap = 7.0;
    let span = cell_w * NODE_COUNT as f32 + gap * (NODE_COUNT - 1) as f32;
    let start = x + (w - span) * 0.5;
    let top = y + 104.0;
    for i in 0..NODE_COUNT {
        let cx = start + i as f32 * (cell_w + gap);
        let filed = game.save.archives & (1u32 << i) != 0;
        let on = game.panel_cursor == i;
        let accent = if filed { CYAN } else { tint(GRID, 210) };
        widgets::slab(cx, top, cell_w, 100.0, tint(if on { PANEL } else { DARK }, 248));
        widgets::outline_slab(
            cx,
            top,
            cell_w,
            100.0,
            if on { YELLOW } else { accent },
        );
        fill_rect(
            cx,
            top,
            cell_w - widgets::CUT,
            2.0,
            if filed { tint(CYAN, 215) } else { tint(GRID, 200) },
        );
        // 章名占第一行：一格一份卷宗，读到的应该是"第几章"，不是编号。
        text_centered(
            CHAPTERS[i].name,
            cx + cell_w * 0.5,
            (top + 10.0) as i32,
            16,
            if filed { TEXT } else { tint(MUTED, 135) },
        );
        // 区主名三到五个字。按宽度折行会折出「无人守 / 门」这种一头沉的
        // 两段，所以对半分：四个字 2+2、五个字 3+2，两行看起来才是一块。
        let keeper = CHAPTERS[i].keeper;
        let letters: Vec<char> = keeper.chars().collect();
        let lines: Vec<String> = if letters.len() <= 3 {
            vec![keeper.to_string()]
        } else {
            let cut = (letters.len() + 1) / 2;
            vec![
                letters[..cut].iter().collect(),
                letters[cut..].iter().collect(),
            ]
        };
        for (k, line) in lines.iter().take(2).enumerate()
        {
            text_centered(
                line,
                cx + cell_w * 0.5,
                (top + 34.0 + k as f32 * 16.0) as i32,
                12,
                if filed { tint(MAGENTA, 205) } else { tint(MUTED, 115) },
            );
        }
        text_centered(
            if filed { "已归档" } else { "未归档" },
            cx + cell_w * 0.5,
            (top + 78.0) as i32,
            12,
            if filed { tint(GREEN, 210) } else { tint(MUTED, 120) },
        );
    }

    // 底部一句：七个格子里亮了几格，是这一栏唯一需要心算的数字。
    let filed = game.save.archives.count_ones();
    text_centered(
        &format!("档案 {}/{} · 走过一章就留下一份", filed, NODE_COUNT),
        320.0,
        (y + 230.0) as i32,
        12,
        tint(MUTED, 210),
    );
    // 三结局徽记：答过的亮，没答的留一个空灯座。
    let by = y + 262.0;
    let bw = 150.0;
    let bgap = 12.0;
    let bstart = x + (w - (bw * 3.0 + bgap * 2.0)) * 0.5;
    for (i, ending) in game::ENDINGS.iter().enumerate() {
        let bx = bstart + i as f32 * (bw + bgap);
        let got = game.save.endings & ending.bit != 0;
        widgets::slab(bx, by, bw, 50.0, tint(DARK, 232));
        widgets::outline_slab(bx, by, bw, 50.0, if got { tint(ORANGE, 200) } else { tint(GRID, 200) });
        fill_circle(bx + 16.0, by + 18.0, 5.0, if got { ORANGE } else { tint(MUTED, 70) });
        if got {
            fill_circle(bx + 16.0, by + 18.0, 11.0, tint(ORANGE, 26));
        }
        text(
            ending.title,
            (bx + 30.0) as i32,
            (by + 9.0) as i32,
            12,
            if got { tint(ORANGE, 245) } else { tint(MUTED, 150) },
        );
        text(
            if got { ending.badge } else { "未答" },
            (bx + 30.0) as i32,
            (by + 28.0) as i32,
            12,
            if got { tint(TEXT, 215) } else { tint(MUTED, 120) },
        );
    }
}

/// 第二页：八盏灯牌。灯亮着说明做到过，灯下的字写的是条件或进度。
unsafe fn save_lamps(game: &Game, x: f32, y: f32, w: f32) {
    let cols = 4.0;
    let gap = 10.0;
    let cell_w = (w - 56.0 - gap * (cols - 1.0)) / cols;
    let cell_h = 92.0;
    let start = x + 28.0;
    let top = y + 108.0;
    for i in 0..LAMP_COUNT {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let cx = start + col * (cell_w + gap);
        let cy = top + row * (cell_h + 18.0);
        let lit = game.lamp_lit(i);
        let on = game.panel_cursor == i;
        let accent = if lit { YELLOW } else { tint(GRID, 205) };
        widgets::slab(cx, cy, cell_w, cell_h, tint(if on { PANEL } else { DARK }, 246));
        widgets::outline_slab(cx, cy, cell_w, cell_h, if on { CYAN } else { accent });
        fill_rect(
            cx,
            cy,
            cell_w - widgets::CUT,
            2.0,
            if lit { tint(YELLOW, 220) } else { tint(GRID, 190) },
        );
        // 灯座挂在右上角，像一块牌子上的指示灯：文字从同一条左边线起排，
        // 名字与下面几行说明永远对齐，谁也挤不着谁。
        let lx = cx + cell_w - 18.0;
        let ly = cy + 19.0;
        fill_rect(lx - 1.0, ly + 6.0, 2.0, 4.0, tint(GRID, 200));
        if lit {
            fill_circle(lx, ly, 5.0, YELLOW);
            fill_circle(lx, ly, 11.0, tint(YELLOW, 26));
        } else {
            paint::circle_lines(lx as i32, ly as i32, 5.0, tint(MUTED, 150));
        }
        text(
            LAMPS[i].name,
            (cx + 10.0) as i32,
            (cy + 10.0) as i32,
            12,
            if lit { tint(YELLOW, 250) } else { tint(MUTED, 160) },
        );
        let hint = game.lamp_hint(i);
        // 说明区固定三行高：短的那几盏不会把卡片读成空的，长的那几盏也
        // 不会顶到底边。宽度按格子减两侧各 10 px 折行，绝不越界。
        for (k, line) in wrap_cjk(&hint, cell_w - 20.0, 12)
            .iter()
            .take(3)
            .enumerate()
        {
            text(
                line,
                (cx + 10.0) as i32,
                (cy + 34.0 + k as f32 * 16.0) as i32,
                12,
                if lit { tint(TEXT, 205) } else { tint(MUTED, 135) },
            );
        }
    }
    let lit = game.save.lamps.count_ones().min(LAMP_COUNT as u32);
    text_centered(
        &format!("灯牌 {}/{} · 点亮后不再熄灭", lit, LAMP_COUNT),
        320.0,
        (y + 332.0) as i32,
        12,
        tint(MUTED, 210),
    );
}

/// 第三页：统计与两个操作。前半是这盘存档的全部数字，后半是出口。
unsafe fn save_stats(game: &Game, x: f32, y: f32, w: f32) {
    let rows = [
        ("残响", format!("{}", game.save.echoes)),
        ("轮次", format!("{}", game.save.runs)),
        (
            "最佳进度",
            format!("{}/{}", game.save.best_room, crate::game::MAX_ROOMS_PER_RUN),
        ),
        ("天赋总级", format!("{}", game.talent_tiers())),
        ("当前角色", HERO_NAMES[game.hero].to_string()),
        (
            "灯牌",
            format!("{}/{}", game.save.lamps.count_ones().min(LAMP_COUNT as u32), LAMP_COUNT),
        ),
        (
            "自动保存",
            if game.save_dirty {
                "写入中".to_string()
            } else {
                "已同步".to_string()
            },
        ),
    ];
    let lx = x + 28.0;
    let lw = w - 56.0;
    for (i, (label, value)) in rows.iter().enumerate() {
        widgets::stat_row(lx, y + 106.0 + i as f32 * 24.0, lw, label, value, TEXT);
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
        let by = y + 286.0 + i as f32 * 42.0;
        let on = game.panel_cursor == i;
        let danger = i == 1;
        let accent = if danger { RED } else { CYAN };
        if on {
            widgets::slab(x + 28.0, by, w - 56.0, 34.0, tint(accent, 28));
            widgets::outline_slab(x + 28.0, by, w - 56.0, 34.0, tint(accent, 225));
            fill_rect(x + 28.0, by, w - 56.0 - widgets::CUT, 2.0, accent);
        } else {
            widgets::slab(x + 28.0, by, w - 56.0, 34.0, tint(DARK, 160));
            widgets::outline_slab(x + 28.0, by, w - 56.0, 34.0, tint(GRID, 200));
        }
        let text_color = if on {
            if danger { tint(RED, 255) } else { YELLOW }
        } else {
            tint(TEXT, 210)
        };
        let shown = if danger && on && game.panel_armed {
            "再按一次确认清除"
        } else {
            label
        };
        text(shown, (x + 42.0) as i32, (by + 11.0) as i32, 12, text_color);
    }
}

unsafe fn panel_options(game: &Game, x: f32, y: f32, w: f32) {
    let mut rows = vec![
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
            "声音",
            if game.save.sound { "开" } else { "关" }.to_string(),
            "音效与背景循环",
        ),
        (
            "目标帧率",
            format!("{}", game.save.fps),
            "跟随显示器刷新率",
        ),
    ];
    if crate::game::HAS_DISPLAY_TOGGLE {
        rows.push((
            "显示方式",
            crate::game::window_label(game.save.window).to_string(),
            "窗口按整数倍放大 · F11 切换",
        ));
    }
    // 六行要挤进原来五行的位置：行距压到 44、行高 38，最后一行正好停在
    // 页脚分隔线之上。两行字都是 16 px，38 读起来不闷。掌机少一行，行距
    // 不变，底下多留一段空白，比为了五行重新排一次版面稳。
    for (i, (label, value, desc)) in rows.iter().enumerate() {
        let ry = y + 92.0 + i as f32 * 44.0;
        let on = game.panel_cursor == i;
        if on {
            widgets::slab(x + 22.0, ry, w - 44.0, 40.0, tint(CYAN, 24));
            widgets::outline_slab(x + 22.0, ry, w - 44.0, 40.0, tint(CYAN, 205));
            fill_rect(x + 22.0, ry, w - 44.0 - widgets::CUT, 2.0, CYAN);
            fill_rect(x + 22.0, ry + 2.0, 2.0, 36.0, tint(CYAN, 120));
        } else {
            widgets::slab(x + 22.0, ry, w - 44.0, 40.0, tint(DARK, 150));
            widgets::outline_slab(x + 22.0, ry, w - 44.0, 40.0, tint(GRID, 195));
        }
        text(label, (x + 38.0) as i32, (ry + 4.0) as i32, 12, if on { YELLOW } else { TEXT });
        text(desc, (x + 38.0) as i32, (ry + 21.0) as i32, 12, tint(MUTED, 195));
        widgets::text_right(value, x + w - 40.0, ry + 4.0, 12, CYAN);
    }
}
