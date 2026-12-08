mod actor_frames;
mod backgrounds;
mod boss_frames;
mod bullets;
mod dungeon;
mod game;
mod palette;
mod particles;
mod platforms;
mod portals;
mod save;
mod screens;
mod sprites;
mod ui;
mod ui_atlas;
mod ui_hud_atlas;
mod vendor_frames;
mod widgets;

use game::{
    gate_rect, BoonFamily, BoonKind, BossKind, BossOmen, Enemy, EnemyKind, Game, InputState,
    NodeKind, Panel, Scene, WeaponKind, BOSS_BREAK_TIME, BOSS_POSE_TIME, BOSS_VARIANT_COUNT,
    CHAPTER_CARD_TIME, ENDINGS, ENDING_COUNT, FAMILY_STEPS, MAX_ROOMS_PER_RUN, NODE_COUNT, ROOM_COUNT, SCREEN_H,
    SCREEN_W, WAVE_SIZE, WORLD_W,
};
use actor_frames::HERO_NAMES;
use particles::{Fx, LAYER_BACK, LAYER_FRONT, LAYER_UI};
use gizlet_device_input::{Button, Input};
use platforms::Material;
use raylib_sys::{Color, DrawEllipse, Vector2 as Vec2};
use sprites::SpriteBank;
use std::ffi::{c_float, c_int, CString};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use ui::UiFont;

use crate::palette::{
    tint, BG, BOSS, CYAN, DARK, GREEN, GRID, MAGENTA, MUTED, ORANGE, PANEL, RED, SCANLINE, TEXT,
    YELLOW,
};

struct Assets {
    ui: UiFont,
    /// 14 px 的一套：只给常驻 HUD 用，菜单和卡片仍用 16 px。
    ui_hud: UiFont,
    sprites: SpriteBank,
    backgrounds: backgrounds::BackgroundBank,
}

// GPU handles are only touched from the main/raylib thread. Keeping the
// container Sync lets the asset bundle live in a OnceLock without static mut.
unsafe impl Send for Assets {}
unsafe impl Sync for Assets {}

static ASSETS: OnceLock<Assets> = OnceLock::new();

pub(crate) unsafe fn assets() -> &'static Assets {
    ASSETS.get().expect("assets not initialized")
}

/// HUD 专用的小号字：字号写 10 就走 14 px 的那套点阵字库，原尺寸绘制。
/// 常驻面板占的是"能不能看清地上的怪"这笔账，所以顶部三块和底部操作
/// 条用这一档；菜单与卡片仍然 16 px，读起来不累。
/// 14 px 是重新排版出来的独立字形，不是把 16 px 缩一半 —— 缩放会把
/// 中文的一像素笔画整行吃掉，那样省下来的空间全赔在可读性上。12 px
/// 试过，笔画糊成块，读起来比 16 px 还累，所以停在 14。
pub(crate) const HUD_TEXT: i32 = 10;

fn text_scale(size: i32) -> f32 {
    // 三档：12/14/16 走原尺寸，20-28 走双倍（标题），32 以上走三倍。
    // 三倍档只给结算评级用 —— 那是全游戏唯一需要"一眼看到"的单字。
    // 10 号不进这张表，它走 12 px 字库。
    if size >= 32 {
        3.0
    } else if size >= 20 {
        2.0
    } else {
        1.0
    }
}

pub(crate) unsafe fn fill_rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    raylib_sys::DrawRectangle(x as c_int, y as c_int, w as c_int, h as c_int, c);
}

pub(crate) unsafe fn outline_rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    raylib_sys::DrawRectangleLines(x as c_int, y as c_int, w as c_int, h as c_int, c);
}

pub(crate) unsafe fn fill_circle(x: f32, y: f32, radius: f32, c: Color) {
    raylib_sys::DrawCircle(x as c_int, y as c_int, radius as c_float, c);
}

pub(crate) unsafe fn line(x1: f32, y1: f32, x2: f32, y2: f32, c: Color) {
    raylib_sys::DrawLine(x1 as c_int, y1 as c_int, x2 as c_int, y2 as c_int, c);
}

pub(crate) unsafe fn text(value: &str, x: i32, y: i32, size: i32, c: Color) {
    if size <= HUD_TEXT {
        assets().ui_hud.draw(value, x as f32, y as f32, 1.0, c);
        return;
    }
    let scale = text_scale(size);
    assets().ui.draw(value, x as f32, y as f32, scale, c);
}

pub(crate) unsafe fn text_width(value: &str, size: i32) -> f32 {
    if size <= HUD_TEXT {
        return assets().ui_hud.width(value, 1.0);
    }
    assets().ui.width(value, text_scale(size))
}

pub(crate) unsafe fn text_centered(value: &str, center_x: f32, y: i32, size: i32, c: Color) {
    if size <= HUD_TEXT {
        assets().ui_hud.draw_centered(value, center_x, y as f32, 1.0, c);
        return;
    }
    let scale = text_scale(size);
    assets().ui.draw_centered(value, center_x, y as f32, scale, c);
}

/// Break a sentence to fit `max_w`.  The UI font is fixed-width and Chinese has
/// no word gaps, so measuring one character at a time is both the simplest and
/// the only correct way to wrap it.
pub(crate) unsafe fn wrap_cjk(value: &str, max_w: f32, size: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for ch in value.chars() {
        line.push(ch);
        if text_width(&line, size) > max_w && line.chars().count() > 1 {
            line.pop();
            lines.push(std::mem::take(&mut line));
            line.push(ch);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

unsafe fn draw_backdrop(game: &Game) {
    let room = game.room_index;
    backgrounds::draw_sheet(&assets().backgrounds, room, game.time, game.camera_x);
    if game.save.weather {
        backgrounds::draw_weather(room, game.time);
    }
    // 四周暗角：把注意力压回画面中心，同时让 HUD 边缘更沉
    vignette(78);
    fill_rect(0.0, 0.0, SCREEN_W as f32, 6.0, MAGENTA);
    fill_rect(0.0, 0.0, SCREEN_W as f32, 1.0, tint(CYAN, 150));
}

/// Four gradient bars, transparent at the middle and near-black at the frame.
pub(crate) unsafe fn vignette(strength: u8) {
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

pub(crate) unsafe fn draw_screen_fx() {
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
/// silhouette of its own, so the shot in the air tells you what you are holding.
unsafe fn draw_bullet(b: &game::Bullet, time: f32) {
    bullets::draw_bullet(b, time);
}

/// UI-layer effects are drawn after each panel so their sweep lines never get
/// buried under the card they belong to.
unsafe fn draw_ui_fx(game: &Game) {
    game.particles.draw_layer(LAYER_UI);
}

unsafe fn draw_gate(game: &Game) {
    // 门跟着房间图走：左右两头各一个口（只画连通的那头），中段再多一口
    // 竖井（地面上的是下行，天花板的是上行）。一层的形状因此写在房间里，
    // 不用退出去看地图。
    let material = Material::of_room(game.room_index);
    let accent = room_accent(game);
    let g = gate_rect();
    let cell = game.map.at(game.cell);
    let opens = |door: u8| cell.map(|c| c.has(door)).unwrap_or(false);
    let boss_room = game.node_kind == NodeKind::Boss;
    let east = boss_room || opens(dungeon::DOOR_E);
    let west = opens(dungeon::DOOR_W);
    let south = opens(dungeon::DOOR_S);
    let north = opens(dungeon::DOOR_N);

    if east {
        portals::draw_portal_frame(material, game.gate_open, game.time);
        portals::draw_portal(material, game.gate_open, game.time, accent);
        portal_sign(g.x, g.y, g.w, game.gate_open, boss_room);
    }
    if west {
        let wx = 10.0;
        portals::draw_portal_frame_at(wx, g.y, g.w, g.h, material);
        portals::draw_portal_at(
            wx,
            g.y,
            g.w,
            g.h,
            material,
            game.gate_open,
            game.time,
            accent,
        );
        portal_sign(wx, g.y, g.w, game.gate_open, false);
    }
    let sx = WORLD_W * 0.5 - g.w * 0.5;
    if south {
        draw_shaft(sx, 398.0, true, game.gate_open, accent, game.time);
    }
    if north {
        draw_shaft(sx, 210.0, false, game.gate_open, accent, game.time);
    }
}

/// 门上方那条灯与门牌。
unsafe fn portal_sign(x: f32, y: f32, w: f32, open: bool, boss: bool) {
    let c = if open { CYAN } else { MAGENTA };
    fill_rect(x - 8.0, y - 36.0, w + 8.0, 2.0, tint(c, 200));
    let label = if boss {
        if open { "下行" } else { "封锁" }
    } else if open {
        "出口"
    } else {
        "封锁"
    };
    text_centered(label, x + w * 0.5, y as i32 - 50, 12, c);
}

/// 中段的竖井：地面上一个发光的洞（下行），或天花板上一个通风口（上行）。
unsafe fn draw_shaft(x: f32, y: f32, down: bool, open: bool, accent: Color, time: f32) {
    let c = if open {
        accent
    } else {
        tint(accent, 90)
    };
    let w = 58.0;
    let cx = x + w * 0.5;
    // 井口：三层压扁的椭圆，越里越亮。
    for k in 0..3 {
        let shrink = k as f32 * 7.0;
        DrawEllipse(
            cx as i32,
            y as i32,
            (w * 0.5 - shrink).max(2.0),
            (9.0 - k as f32 * 2.0).max(1.0),
            tint(c, (30 + k * 26) as u8),
        );
    }
    // 箭头：两条斜方块拼成 V（下行）或 ∧（上行），轻轻上下浮动。
    let dir = if down { 1.0 } else { -1.0 };
    let bob = (time * 2.6).sin() * 2.0;
    let ay = y + dir * (12.0 + bob);
    for k in 0..5 {
        let off = k as f32;
        let yy = ay + dir * off * 3.0;
        fill_rect(cx - off * 3.0 - 2.0, yy, 3.0, 2.0, c);
        fill_rect(cx + off * 3.0, yy, 3.0, 2.0, c);
    }
}

/// The character sheet already holds the weapon pose, so nothing is attached
/// to the body: the gun only exists as a floor pickup and as projectiles.
pub(crate) unsafe fn draw_player(player: &game::Player, hero: usize) {
    sprites::draw_player(&assets().sprites, player, hero);
}

/// Stall vendor: `track` is "idle" while the hero is elsewhere and "greet"
/// while the hero is standing at that counter.
pub(crate) unsafe fn draw_vendor(
    index: usize,
    track: &str,
    time: f32,
    center_x: f32,
    bottom: f32,
    scale: f32,
) {
    sprites::draw_vendor(
        &assets().sprites,
        index,
        track,
        time,
        center_x,
        bottom,
        scale,
    );
}

unsafe fn draw_enemy(enemy: &Enemy) {
    sprites::draw_enemy(&assets().sprites, enemy);
}

unsafe fn draw_pickup(pickup: &game::Pickup, hot: bool) {
    sprites::draw_pickup(&assets().sprites, pickup, hot);
}

unsafe fn draw_drop(drop: &game::Drop) {
    sprites::draw_drop(&assets().sprites, drop);
}

/// One cell per point of a discrete resource, so "two hits left" is readable
/// at a glance instead of estimated from a fill ratio.
/// Segmented health: one cell per hit point, so a 5 HP hero reads as five
/// steps rather than a continuous smear.  Each lit cell gets a one-pixel
/// highlight along the top, which is what makes the bar look lit rather
/// than painted on.
unsafe fn seg_bar(x: f32, y: f32, w: f32, h: f32, count: i32, max: i32, fill: Color, back: Color) {
    let n = max.max(1);
    let gap = if n > 6 { 1.0 } else { 2.0 };
    let cell = (w - gap * (n - 1) as f32) / n as f32;
    for i in 0..n {
        let cx = x + i as f32 * (cell + gap);
        fill_rect(cx, y, cell, h, back);
        if i < count {
            fill_rect(cx, y, cell, h, fill);
            if h >= 6.0 {
                fill_rect(cx, y, cell, 1.0, tint(TEXT, 70));
            }
        }
    }
}

// ------------------------------------------------------------ hud grid ----

/// 顶部三块等宽等距：8..210 / 219..421 / 430..632，左右边距都是 8，
/// 中间两道缝各 9 px。底部操作条、增幅条、首领血条全部从这个栅格推
/// 出来，所以三组面板永远对得上，不会出现 62 / 72 这种说不清的间距。
const HUD_W: f32 = 202.0;
/// 面板压到 40 px 高：原来是 76 px 的三行结构，480 的量程里上下 HUD
/// 合起来吃掉四分之一，能走位的地面反而不够。现在一律两行，10 号字
/// 12 px 高，行距 17，面板只比两行文字高一点点。
const HUD_H: f32 = 44.0;
const HUD_Y: f32 = 6.0;
const HUD_GAP: f32 = 9.0;
/// 底部操作条的顶边：与三块面板同宽同列。
const BAR_Y: f32 = 432.0;
const BAR_H: f32 = 42.0;

fn hud_x(slot: usize) -> f32 {
    8.0 + slot as f32 * (HUD_W + HUD_GAP)
}

/// Per-room accent.  HUD blocks, floor trim and platform edges all read from
/// this, so a room change is felt before a single word is read.
fn room_accent(game: &Game) -> Color {
    backgrounds::room_accent(game.room_index)
}

/// Palette per node kind, shared by the route bar, the fork cards and the HUD.
pub(crate) fn node_color(kind: NodeKind) -> Color {
    match kind {
        NodeKind::Combat => CYAN,
        NodeKind::Boon => YELLOW,
        NodeKind::Shop => GREEN,
        NodeKind::Risk => ORANGE,
        NodeKind::Elite => RED,
        NodeKind::Boss => BOSS,
        // 与首领同族、暗一档：守门人是小一号的首领，配色上就该看得出关系。
        NodeKind::Gate => Color { r: 0xd0, g: 0x5a, b: 0xa0, a: 255 },
        NodeKind::Weapon => Color { r: 0x9a, g: 0xe0, b: 0xff, a: 255 },
        NodeKind::Reward => YELLOW,
        NodeKind::Trial => Color { r: 0xff, g: 0x6a, b: 0xc8, a: 255 },
        NodeKind::Event => Color { r: 0xc8, g: 0xa8, b: 0xff, a: 255 },
        NodeKind::Curse => Color { r: 0xff, g: 0x50, b: 0x70, a: 255 },
        NodeKind::Vault => Color { r: 0xff, g: 0xd8, b: 0x80, a: 255 },
    }
}

/// One cell per route slot.  Cleared slots are solid, the slot the run stands
/// on fills with its own progress, and an unresolved fork is split down the
/// middle so both destinations show before the pick is made.  Slots still
/// ahead are drawn as frames only: what has happened is solid, what is only
/// promised is an outline.
unsafe fn route_bar(x: f32, y: f32, w: f32, h: f32, game: &Game, progress: f32) {
    let n = NODE_COUNT as f32;
    let gap = 2.0;
    let cell = (w - gap * (n - 1.0)) / n;
    for i in 0..NODE_COUNT {
        let cx = x + i as f32 * (cell + gap);
        let slot = game::ROUTE_SLOTS[i];
        let color = node_color(game.route[i]);
        fill_rect(cx, y, cell, h, tint(DARK, 245));
        if i < game.node_index {
            fill_rect(cx, y, cell, h, tint(color, 215));
        } else if i == game.node_index {
            fill_rect(cx, y, cell, h, tint(color, 70));
            let fw = (cell * progress.clamp(0.0, 1.0)).max(2.0);
            fill_rect(cx, y, fw, h, tint(color, 230));
            fill_rect(cx, y + h + 1.0, cell, 1.0, tint(TEXT, 215));
        } else if slot.is_fork() && !game.route_chosen[i] {
            let half = cell * 0.5;
            fill_rect(cx, y, half, h, tint(node_color(slot.options[0]), 160));
            fill_rect(cx + half, y, half, h, tint(node_color(slot.options[1]), 160));
            fill_rect(cx + half - 1.0, y, 1.0, h, tint(DARK, 240));
        } else {
            fill_rect(cx, y, cell, 1.0, tint(color, 155));
            fill_rect(cx, y + h - 1.0, cell, 1.0, tint(color, 155));
            fill_rect(cx, y, 1.0, h, tint(color, 155));
            fill_rect(cx + cell - 1.0, y, 1.0, h, tint(color, 155));
        }
    }
}

/// Build readout: one charge bar per owned boon, in table order so the strip
/// never reshuffles as the run grows.  Each cell fills from the bottom, so a
/// build that is nearly finished reads as eight nearly-full columns.
unsafe fn boon_strip(game: &Game) {
    let (x, y, w, h) = (8.0, 52.0, HUD_W, 24.0);
    widgets::plate(x, y, w, h, MAGENTA, 240);
    text("增幅", (x + 9.0) as i32, (y + 5.0) as i32, HUD_TEXT, tint(MUTED, 235));
    // 一条竖线分开标签和格子，格子的起点从此不随字数变化。
    fill_rect(x + 48.0, y + 5.0, 1.0, h - 10.0, tint(GRID, 220));
    let owned: Vec<(BoonKind, u32)> = BoonKind::ALL
        .iter()
        .copied()
        .map(|kind| (kind, game.boon(kind)))
        .filter(|(_, level)| *level > 0)
        .collect();
    if owned.is_empty() {
        text("尚未装配", (x + 56.0) as i32, (y + 5.0) as i32, HUD_TEXT, tint(MUTED, 175));
        return;
    }
    // 八格：11 px 方块、4 px 间隔，正好铺满 202 宽的面板。六十张卡的池子
    // 意味着后期拥有的远不止八张，所以多出来的只报数，不挤格子。
    for (i, (kind, level)) in owned.iter().take(8).enumerate() {
        let (r, g, b) = kind.color();
        let color = Color { r, g, b, a: 255 };
        // Debug scenes and tests can push a card past its cap; keep the cell
        // inside its box even then.
        let frac = (*level as f32 / kind.max() as f32).min(1.0);
        let slot = x + 56.0 + i as f32 * 15.0;
        fill_rect(slot, y + 5.0, 11.0, 12.0, tint(DARK, 245));
        fill_rect(slot, y + 17.0 - 12.0 * frac, 11.0, 12.0 * frac, tint(color, 215));
        fill_rect(slot, y + 17.0 - 12.0 * frac, 11.0, 1.0, tint(TEXT, 90));
        outline_rect(slot, y + 5.0, 11.0, 12.0, tint(color, 115));
    }
    if owned.len() > 8 {
        text(
            &format!("+{}", owned.len() - 8),
            (x + 56.0 + 8.0 * 15.0) as i32,
            (y + 5.0) as i32,
            HUD_TEXT,
            tint(MUTED, 215),
        );
    }
}

/// Boss gauge.  Sits in the strip under the three top panels and spans the
/// middle and right columns as one banner — a boss is not a room detail, so
/// it gets more than one panel's width.  Half-health is marked with a lit
/// tick because that is where the second phase starts.
unsafe fn draw_boss_gauge(game: &Game) {
    let Some(enemy) = game.boss_enemy() else {
        return;
    };
    if enemy.boss.is_none() {
        return;
    }
    let (x, y, w, h) = (hud_x(1), 78.0, HUD_W * 2.0 + HUD_GAP, 30.0);
    // The second half is a different fight, so it gets a different reading:
    // the pink chrome turns hot and the label says which half this is.
    let phase = if enemy.boss_broken { ORANGE } else { BOSS };
    widgets::plate(x, y, w, h, phase, 246);

    // 守门战读章节表的守门人，终章读剪影的代号：血条上的字是玩家
    // 唯一能确认"打的到底是哪一位"的地方。
    let name = if game.boss_is_gate() {
        format!("守门 · {}", game.boss_title())
    } else {
        format!("首领 · {}", game.boss_title())
    };
    text(&name, (x + 9.0) as i32, (y + 4.0) as i32, HUD_TEXT, phase);
    if enemy.boss_broken {
        let nw = text_width(&name, HUD_TEXT);
        text("二阶段", (x + 13.0 + nw) as i32, (y + 4.0) as i32, HUD_TEXT, tint(ORANGE, 240));
    }
    // 「样式」两字在这里被右边界切掉过一半：中文字宽比 text_width 估得宽，
    // 换成 # 前缀既短又能读成编号。
    let tag = format!("#{:03}/{}", enemy.boss_variant + 1, BOSS_VARIANT_COUNT);
    widgets::text_right(&tag, x + w - 9.0, y + 4.0, HUD_TEXT, tint(MUTED, 220));
    // The omen sits beside the palette tag: both answer "which fight is this",
    // and both were already named at the shelter, so the player arrives with
    // the words the gauge repeats.
    let (or_, og, ob) = game.boss_omen.color();
    let omen_color = Color { r: or_, g: og, b: ob, a: 255 };
    let omen = game.boss_omen.label();
    let ow = text_width(omen, HUD_TEXT);
    let tw = text_width(&tag, HUD_TEXT);
    text(
        omen,
        (x + w - 9.0 - tw - 14.0 - ow) as i32,
        (y + 4.0) as i32,
        HUD_TEXT,
        omen_color,
    );
    fill_rect(x + w - 9.0 - tw - 7.0, y + 6.0, 1.0, 9.0, tint(GRID, 240));

    // 血条两侧各缩 12 px：贴着边框画会和边框糊成一条，不像血条像下沿。
    let bar_x = x + 12.0;
    let bar_y = y + 19.0;
    let bar_w = w - 24.0;
    fill_rect(bar_x, bar_y, bar_w, 8.0, tint(BG, 250));
    let frac = (enemy.hp as f32 / enemy.max_hp.max(1) as f32).clamp(0.0, 1.0);
    if frac > 0.0 {
        fill_rect(bar_x, bar_y, bar_w * frac, 8.0, phase);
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
    for k in 1..4 {
        fill_rect(bar_x + bar_w * 0.25 * k as f32, bar_y + 5.0, 1.0, 3.0, tint(DARK, 210));
    }
    // 半血门槛：一根亮竖线，二阶段从这里开始。
    fill_rect(bar_x + bar_w * 0.5 - 1.0, bar_y - 2.0, 2.0, 11.0, tint(TEXT, 160));
}

/// A slim strip inside the centre panel: the lit window is the visible half
/// of the room, the yellow tick is the hero and the right tick is the exit.
/// Without it a player who never scrolls would not know the room continues.
/// Hostiles show up as one-pixel marks, so "there is something off screen"
/// is readable without leaving the HUD.
unsafe fn world_bar(x: f32, y: f32, w: f32, h: f32, game: &Game) {
    fill_rect(x, y, w, h, tint(DARK, 245));
    fill_rect(x, y, w, 1.0, tint(GRID, 235));
    fill_rect(x, y + h - 1.0, w, 1.0, tint(GRID, 235));
    let view_w = w * SCREEN_W as f32 / WORLD_W;
    let view_x = x + (game.camera_x / WORLD_W) * w;
    fill_rect(view_x, y + 1.0, view_w, h - 2.0, tint(CYAN, 42));
    fill_rect(view_x, y, 1.0, h, tint(CYAN, 200));
    fill_rect(view_x + view_w - 1.0, y, 1.0, h, tint(CYAN, 200));

    for enemy in &game.enemies {
        if enemy.hp <= 0 {
            continue;
        }
        let ex = x + (enemy.rect.x / WORLD_W) * w;
        let c = if enemy.elite { tint(MAGENTA, 235) } else { tint(RED, 205) };
        fill_rect(ex, y + 1.0, 1.0, h - 2.0, c);
    }

    let px = x + ((game.player.rect.x + game.player.rect.w * 0.5) / WORLD_W) * w;
    fill_rect(px - 1.0, y - 2.0, 2.0, h + 4.0, YELLOW);
    let gate = gate_rect();
    let gx = x + ((gate.x + gate.w * 0.5) / WORLD_W) * w;
    fill_rect(
        gx - 1.0,
        y - 1.0,
        2.0,
        h + 2.0,
        if game.gate_open { GREEN } else { MAGENTA },
    );
}

unsafe fn draw_hud(game: &Game) {
    let hp = game.player.hp.max(0);
    let max_hp = game.player.max_hp.max(1);
    let hp_color = if hp * 100 / max_hp < 35 { RED } else { GREEN };
    let cap = game.player.shield_cap.max(1);
    let shield = game.player.shield.max(0);

    // ---------- 左上：生命 / 护盾 ----------
    // 两行：标签在左、条在中间、数值在右，全部压在同一行里。原来是
    // 「文字一行、条一行」的四行结构，光这一块就吃掉 76 px。
    let left = hud_x(0);
    widgets::plate(left, HUD_Y, HUD_W, HUD_H, CYAN, 246);
    // 14 px 的数值比 12 px 宽一圈：条让出 60 px 给右对齐的数字，
    // 否则「120/120」会压在条尾上。
    let bar_x = left + 46.0;
    let bar_w = HUD_W - 46.0 - 60.0;
    text("生命", (left + 9.0) as i32, 7, HUD_TEXT, tint(MUTED, 240));
    seg_bar(bar_x, 9.0, bar_w, 8.0, hp, max_hp, hp_color, tint(DARK, 248));
    widgets::text_right(
        &format!("{}/{}", hp, max_hp),
        left + HUD_W - 9.0,
        7.0,
        HUD_TEXT,
        hp_color,
    );
    text("护盾", (left + 9.0) as i32, 23, HUD_TEXT, tint(MUTED, 240));
    widgets::meter(
        bar_x,
        25.0,
        bar_w,
        6.0,
        shield as f32 / cap as f32,
        CYAN,
        tint(DARK, 248),
    );
    // 分格：Aegis 会把上限抬高，格子跟着变多，所以"上限涨了"是看得见的。
    for i in 1..cap {
        fill_rect(
            bar_x + bar_w * i as f32 / cap as f32,
            25.0,
            1.0,
            6.0,
            tint(DARK, 205),
        );
    }
    widgets::text_right(
        &format!("{}/{}", shield, cap),
        left + HUD_W - 9.0,
        23.0,
        HUD_TEXT,
        if shield > 0 { tint(CYAN, 235) } else { tint(MUTED, 185) },
    );

    // ---------- 中上：节点 / 波次 / 路线 ----------
    let mid = hud_x(1);
    let remaining = game.enemies.iter().filter(|enemy| enemy.hp > 0).count();
    let boss_alive = game.boss_enemy().is_some();
    widgets::plate(mid, HUD_Y, HUD_W, HUD_H, room_accent(game), 246);

    let node_label = format!(
        "第 {} 层 · {}",
        game.node_index + 1,
        game.node_kind.label()
    );
    text_centered(&node_label, mid + HUD_W * 0.5, 7, HUD_TEXT, TEXT);

    // 精英词缀只剩一行的位置：战斗房报波次，精英房把这行让给词缀，
    // 「剩几只」和「带着什么」本来就是同一件事的两面。
    let marks = game::squad_marks(&game.enemies);
    let (line, line_color) = if game.gate_open {
        ("出口已开启".to_string(), GREEN)
    } else {
        match game.node_kind {
            NodeKind::Combat | NodeKind::Risk => (
                format!("第 {}/{} 波 · 剩 {}", game.wave, game.wave_total, remaining),
                if remaining == 0 { GREEN } else { tint(MUTED, 235) },
            ),
            NodeKind::Elite => {
                let text = if marks.is_empty() {
                    format!("剩 {}", remaining)
                } else {
                    format!("剩 {} · {}", remaining, marks)
                };
                let color = if marks.is_empty() {
                    if remaining == 0 { GREEN } else { tint(RED, 235) }
                } else {
                    tint(YELLOW, 240)
                };
                (text, color)
            }
            NodeKind::Boss | NodeKind::Gate => (
                // 名字和血条已经在同一屏上了，这里只报"这一房是什么"，
                // 省下来的宽度正好让这行不再贴边。
                if game.boss_is_gate() {
                    "守门战 · 一位".to_string()
                } else {
                    "首领战 · 一位".to_string()
                },
                if remaining == 0 {
                    GREEN
                } else if game.boss_is_gate() {
                    node_color(NodeKind::Gate)
                } else {
                    BOSS
                },
            ),
            _ => ("读档中".to_string(), tint(MUTED, 220)),
        }
    };
    text_centered(&line, mid + HUD_W * 0.5, 23, HUD_TEXT, line_color);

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
    // 本层进度：跑完了多少间。整层的形状在暂停页的地图上，这里只给摘要。
    let total = game.map.cells.iter().flatten().count().max(1);
    let done = game
        .map
        .cells
        .iter()
        .flatten()
        .filter(|cell| cell.cleared)
        .count();
    widgets::meter(
        mid + 9.0,
        42.0,
        HUD_W - 18.0,
        4.0,
        done as f32 / total as f32,
        room_accent(game),
        tint(DARK, 240),
    );
    let _ = progress;

    // ---------- 右上：残响 / 数据币 / 击杀 ----------
    let right = hud_x(2);
    widgets::plate(right, HUD_Y, HUD_W, HUD_H, ORANGE, 246);
    text(
        &format!("残响 +{}", game.pending_echoes()),
        (right + 9.0) as i32,
        7,
        HUD_TEXT,
        GREEN,
    );
    widgets::text_right(
        &format!("总计 {}", game.save.echoes),
        right + HUD_W - 9.0,
        7.0,
        HUD_TEXT,
        tint(MUTED, 220),
    );
    text(
        &format!("击杀 {}", game.kills),
        (right + 9.0) as i32,
        23,
        HUD_TEXT,
        tint(MUTED, 240),
    );
    widgets::text_right(
        &format!("数据币 {}", game.coins),
        right + HUD_W - 9.0,
        23.0,
        HUD_TEXT,
        ORANGE,
    );

    boon_strip(game);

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
        text_centered(&label, 320.0, 124, size, tint(color, 240));
        // 连击剩余时间
        let left_t = game.combo_timer / 1.8;
        fill_rect(280.0, 146.0, 80.0, 2.0, tint(DARK, 200));
        fill_rect(280.0, 146.0, 80.0 * left_t, 2.0, tint(color, 200));
    }

    // ---------- 房间雷达：一条横贯屏幕的剖面 ----------
    // 视野窗、主角、出口、屏幕外还有几只敌人都在这条上。它不挂在任何一块
    // 面板里，因为它描述的是场地，而三块面板描述的是「我」。
    world_bar(8.0, 426.0, 624.0, 4.0, game);

    // ---------- 底部操作条 ----------
    widgets::plate(8.0, BAR_Y, HUD_W, BAR_H, CYAN, 246);
    widgets::plate(hud_x(1), BAR_Y, HUD_W, BAR_H, CYAN, 246);
    widgets::plate(hud_x(2), BAR_Y, HUD_W, BAR_H, ORANGE, 246);

    // 技能：名字与冷却都来自角色的那一行，所以换人之后这块面板不用改代码。
    let spec = game.hero_spec();
    let (sr, sg, sb) = spec.accent;
    let hero_accent = Color { r: sr, g: sg, b: sb, a: 255 };
    let skill_ready = game.player.skill_cd <= 0.0;
    widgets::key_hint(
        16.0,
        440.0,
        "X",
        spec.skill,
        HUD_TEXT,
        if skill_ready { hero_accent } else { tint(hero_accent, 150) },
    );
    let skill_state = if skill_ready {
        "就绪".to_string()
    } else {
        format!("{:.1}s", game.player.skill_cd)
    };
    widgets::text_right(
        &skill_state,
        8.0 + HUD_W - 9.0,
        440.0,
        HUD_TEXT,
        if skill_ready { GREEN } else { tint(MUTED, 215) },
    );
    widgets::meter(
        16.0,
        461.0,
        HUD_W - 16.0,
        5.0,
        1.0 - (game.player.skill_cd / spec.cd).clamp(0.0, 1.0),
        if skill_ready { hero_accent } else { tint(hero_accent, 90) },
        tint(DARK, 248),
    );

    // 冲刺
    let dash_ready = game.player.dash_cd <= 0.0;
    let dash_x = hud_x(1) + 8.0;
    widgets::key_hint(
        dash_x,
        440.0,
        "↓+B",
        "闪避",
        HUD_TEXT,
        if dash_ready { CYAN } else { tint(CYAN, 150) },
    );
    let dash_state = if dash_ready {
        "就绪".to_string()
    } else {
        format!("{:.1}s", game.player.dash_cd)
    };
    widgets::text_right(
        &dash_state,
        hud_x(1) + HUD_W - 9.0,
        440.0,
        HUD_TEXT,
        if dash_ready { GREEN } else { tint(MUTED, 215) },
    );
    let dash_max = game.player.dash_cd_max.max(0.001);
    widgets::meter(
        dash_x,
        461.0,
        HUD_W - 16.0,
        5.0,
        1.0 - (game.player.dash_cd / dash_max).clamp(0.0, 1.0),
        if dash_ready { CYAN } else { tint(CYAN, 90) },
        tint(DARK, 248),
    );

    // 武器：把增幅折算进显示伤害，HUD 与实际出伤一致
    let wx = hud_x(2) + 8.0;
    sprites::draw_item_icon(&assets().sprites, game.weapon, wx, 435.0, 16.0);
    let (ar, ag, ab) = game.weapon.accent();
    text(
        &format!(
            "{} · 伤害 {}",
            game.weapon.label(),
            game.player.damage
                + game.weapon.damage_bonus()
                + game.boon_family(BoonFamily::Power).round() as i32
        ),
        (wx + 26.0) as i32,
        437,
        HUD_TEXT,
        Color { r: ar, g: ag, b: ab, a: 255 },
    );
    widgets::key_hint(wx, 456.0, "B", "射击", HUD_TEXT, tint(CYAN, 215));
    widgets::key_hint(wx + 62.0, 456.0, "A", "跳跃", HUD_TEXT, tint(CYAN, 215));

    if game.gate_open {
        let cell = game.map.at(game.cell);
        let widens = |door: u8| cell.map(|c| c.has(door)).unwrap_or(false);
        if let Some(door) = game.door_near() {
            let label = match door {
                dungeon::DOOR_S => "按 A 下到另一间",
                dungeon::DOOR_N => "按 A 上到另一间",
                _ if game.node_kind == NodeKind::Boss => "按 A 下行",
                _ => "按 A 进入下一间",
            };
            widgets::banner(320.0, 396.0, label, YELLOW);
        } else {
            // 门开着但人还没走到：只指方向，不喊话。
            let hint = if game.node_kind == NodeKind::Boss || widens(dungeon::DOOR_E) {
                "下一间在右侧 >"
            } else if widens(dungeon::DOOR_W) {
                "< 下一间在左侧"
            } else if widens(dungeon::DOOR_S) {
                "中段竖井向下"
            } else if widens(dungeon::DOOR_N) {
                "中段竖井向上"
            } else {
                ""
            };
            if !hint.is_empty() {
                widgets::banner(320.0, 396.0, hint, tint(CYAN, 220));
            }
        }
    }
    // A gun on the floor is taken with a press, so it needs the same prompt a
    // door gets.  The exit keeps the lower slot when both are in reach.
    let standing_on = game
        .near_pickup
        .and_then(|i| game.pickups.get(i))
        .map(|p| p.kind);
    if let Some(kind) = standing_on {
        let at_gate = game.door_near().is_some();
        if !at_gate {
            widgets::banner(
                320.0,
                368.0,
                &format!("按 A 拾取 · {}", kind.label()),
                YELLOW,
            );
        }
    }
    if game.toast_timer > 0.0 {
        let w = text_width(&game.toast, 12) + 28.0;
        let x = 320.0 - w / 2.0;
        let fade = (game.toast_timer * 3.0).min(1.0);
        let a = |v: f32| (v * fade) as u8;
        // 首领血条占了 78..108，平时那一条 toast 会正好压在血条的名字上。
        // 有血条时往下让 4 px，把"打的是谁"留给血条自己说。
        let ty = if game.boss_enemy().is_some() { 112.0 } else { 80.0 };
        widgets::slab(x, ty, w, 22.0, tint(DARK, a(218.0)));
        widgets::outline_slab(x, ty, w, 22.0, tint(YELLOW, a(155.0)));
        fill_rect(x, ty, w - widgets::CUT, 2.0, tint(YELLOW, a(180.0)));
        text_centered(&game.toast, 320.0, (ty + 5.0) as i32, 12, tint(YELLOW, a(255.0)));
    }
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

/// Debug board: every gun in the pack, one shot each, so all thirty-six
/// silhouettes can be compared side by side in a single capture.
unsafe fn draw_gun_board() {
    raylib_sys::ClearBackground(BG);
    for x in (0..SCREEN_W as i32).step_by(32) {
        fill_rect(x as f32, 0.0, 1.0, SCREEN_H as f32, tint(GRID, 70));
    }
    for y in (0..SCREEN_H as i32).step_by(32) {
        fill_rect(0.0, y as f32, SCREEN_W as f32, 1.0, tint(GRID, 70));
    }
    text("武器弹道 · 36 式", 12, 8, 12, CYAN);

    for (i, kind) in WeaponKind::ALL.iter().enumerate() {
        let column = (i % 6) as f32;
        let row = (i / 6) as f32;
        let cell_x = 10.0 + column * 104.0;
        let cell_y = 32.0 + row * 72.0;
        outline_rect(cell_x, cell_y, 100.0, 66.0, tint(GRID, 150));
        let shot = game::Bullet {
            active: true,
            x: cell_x + 50.0,
            y: cell_y + 24.0,
            vx: 220.0,
            vy: 0.0,
            life: 9.0,
            friendly: true,
            damage: 1,
            style: kind.style(),
            pierce: 0,
        };
        bullets::draw_bullet(&shot, 0.6);
        text(&format!("{:02}", i), cell_x as i32 + 4, cell_y as i32 + 44, 12, MUTED);
        text(kind.label(), cell_x as i32 + 24, cell_y as i32 + 44, 12, CYAN);
    }
}

/// Debug board: all twenty-eight particle templates firing in their own cells.
/// Captured through the real pool draw path, so the sheet cannot drift from
/// what the game renders.
unsafe fn draw_fx_board(game: &Game) {
    raylib_sys::ClearBackground(BG);
    for (i, fx) in Fx::ALL.iter().enumerate() {
        let col = (i % 7) as f32;
        let row = (i / 7) as f32;
        let x = 58.0 + col * 84.0;
        let y = 94.0 + row * 92.0;
        outline_rect(x - 4.0, y - 38.0, 78.0, 70.0, tint(GRID, 190));
        text(&format!("{:02}", i), (x - 2.0) as i32, (y - 36.0) as i32, 10, MUTED);
        text(fx.label(), (x - 2.0) as i32, (y + 22.0) as i32, 10, CYAN);
    }
    text_centered("粒子库 · 28 式", 320.0, 12, 16, CYAN);
    text_centered("战斗 7 · 环境 8 · 裂隙 7 · UI 6", 320.0, 38, 12, tint(MUTED, 220));
    game.particles.draw_layer(LAYER_BACK);
    game.particles.draw_layer(LAYER_FRONT);
    game.particles.draw_layer(LAYER_UI);
    draw_screen_fx();
}

unsafe fn draw_floor(y: f32, accent: Color, material: Material, time: f32) {
    // The painted sheet already carries a floor, so the game only adds a
    // translucent shadow band plus the surface treatment of that room's
    // material.  The picture reads through and the actors still have a
    // horizon to stand on.
    platforms::draw_floor(material, y, accent, time);
}

unsafe fn draw_world(game: &Game) {
    // The painted sheet and HUD stay in screen space.  Everything with a
    // world position is drawn through the camera, so a 1280 px room reads as
    // two viewports without changing the pixel scale of any sprite.
    draw_backdrop(game);
    // Impact shake lives on the camera offset, not on the world: the HUD and
    // the painted backdrop stay put, so the screen jolts without the text
    // wobbling.  The setting turns it off for players who feel it.
    let shake = if game.save.shake { game.shake } else { 0.0 };
    let ox = ((game.time * 61.0).sin() * shake).round();
    let oy = ((game.time * 47.0).cos() * shake * 0.6).round();
    let camera = raylib_sys::Camera2D {
        offset: Vec2 { x: ox, y: oy },
        target: Vec2 { x: game.camera_x, y: 0.0 },
        rotation: 0.0,
        zoom: 1.0,
    };
    raylib_sys::BeginMode2D(camera);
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
    // Weather and rift motes sit behind the actors; combat sparks sit in
    // front.  Both come from the same pool, so the world still has one
    // particle layer from the outside.
    game.particles.draw_layer(LAYER_BACK);
    for drop in game.drops.iter().filter(|d| d.active) {
        draw_drop(drop);
    }
    for (index, pickup) in game.pickups.iter().enumerate() {
        draw_pickup(pickup, game.near_pickup == Some(index));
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
    game.particles.draw_layer(LAYER_FRONT);
    raylib_sys::EndMode2D();
    draw_screen_fx();
}

unsafe fn draw_combat(game: &Game) {
    draw_world(game);
    draw_hud(game);
    draw_chapter_card(game);
}

/// 章节卡：进站那两秒里报一次站名。 七格路线就是七个章节，所以这一条是
/// 这趟下行唯一的"目录"，比一条 toast 更有分量，但只在开头出现，不挡视线。
unsafe fn draw_chapter_card(game: &Game) {
    if game.chapter_t <= 0.0 || game.scene != Scene::Combat {
        return;
    }
    let chapter = game.chapter();
    // 0.3 秒淡入，0.55 秒淡出，中间停住。
    let fade = ((CHAPTER_CARD_TIME - game.chapter_t) / 0.3)
        .clamp(0.0, 1.0)
        .min((game.chapter_t / 0.55).clamp(0.0, 1.0));
    if fade <= 0.0 {
        return;
    }
    let a = |v: f32| (v * fade).clamp(0.0, 255.0) as u8;
    let title = game.chapter_line();
    // 有守门战的那一章说「守门」，其余的只是这一区的主宰，说「区主」：
    // 卡片上写下的字，玩家会当成承诺。
    let keeper = if game::gate_spec(game.node_index).is_some() {
        format!("守门 · {}", chapter.keeper)
    } else {
        format!("区主 · {}", chapter.keeper)
    };
    let w = text_width(&title, 24)
        .max(text_width(chapter.line, 12))
        .max(text_width(&keeper, 12))
        + 72.0;
    let x = 320.0 - w * 0.5;
    // 画面上三分之一：脚下那块地是唯一不能挡的东西，怪从哪边来全靠看得见。
    // 有首领血条的那一房，血条 78..108、让位后的 toast 112..134，卡片
    // 必须整块让到 140 以下，否则那三条黄字会压在标题上。
    let y = if game.boss_enemy().is_some() { 140.0 } else { 108.0 };

    widgets::slab(x, y, w, 78.0, tint(DARK, a(214.0)));
    widgets::outline_slab(x, y, w, 78.0, tint(CYAN, a(170.0)));
    fill_rect(x, y, 3.0, 78.0, tint(CYAN, a(230.0)));
    fill_rect(x + 3.0, y, w - 3.0 - widgets::CUT, 2.0, tint(CYAN, a(200.0)));
    text_centered(&title, 320.0, (y + 8.0) as i32, 24, tint(CYAN, a(255.0)));
    text_centered(chapter.line, 320.0, (y + 42.0) as i32, 12, tint(MUTED, a(225.0)));
    text_centered(&keeper, 320.0, (y + 60.0) as i32, 12, tint(MAGENTA, a(205.0)));
}

/// One glyph per build piece, so three cards never read as three blocks of
/// text.  Small on purpose: it sits in a 152 px card.
unsafe fn boon_sigil(cx: f32, cy: f32, kind: BoonKind, color: Color) {
    fill_circle(cx, cy, 24.0, tint(color, 30));
    fill_circle(cx, cy, 16.0, tint(color, 42));
    let c = Vec2 { x: cx, y: cy };
    // Cards of one family share a silhouette; their own colour and the card
    // text tell them apart.  Eight glyphs stay readable at 152 px wide.
    match kind.family() {
        BoonFamily::Power => {
            raylib_sys::DrawPoly(c, 3, 11.0, 90.0, color);
            raylib_sys::DrawPoly(c, 3, 5.0, 90.0, tint(DARK, 210));
        }
        BoonFamily::Rapid => {
            line(cx + 4.0, cy - 12.0, cx - 5.0, cy + 1.0, color);
            line(cx - 5.0, cy + 1.0, cx + 2.0, cy + 1.0, color);
            line(cx + 2.0, cy + 1.0, cx - 4.0, cy + 12.0, color);
        }
        BoonFamily::Split => {
            for k in -1..=1 {
                let ax = k as f32 * 0.42;
                line(cx, cy + 10.0, cx + ax * 22.0, cy - 10.0, color);
            }
        }
        BoonFamily::Pierce => {
            fill_rect(cx - 12.0, cy - 2.0, 24.0, 2.0, color);
            raylib_sys::DrawTriangle(
                Vec2 { x: cx + 15.0, y: cy - 1.0 },
                Vec2 { x: cx + 5.0, y: cy - 7.0 },
                Vec2 { x: cx + 5.0, y: cy + 7.0 },
                color,
            );
            fill_rect(cx - 2.0, cy - 10.0, 2.0, 20.0, tint(color, 120));
        }
        BoonFamily::Crit => {
            raylib_sys::DrawRing(c, 8.0, 10.0, 0.0, 360.0, 20, color);
            fill_rect(cx - 1.0, cy - 14.0, 2.0, 6.0, color);
            fill_rect(cx - 1.0, cy + 8.0, 2.0, 6.0, color);
            fill_rect(cx - 14.0, cy - 1.0, 6.0, 2.0, color);
            fill_rect(cx + 8.0, cy - 1.0, 6.0, 2.0, color);
            fill_circle(cx, cy, 2.0, color);
        }
        BoonFamily::Leech => {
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
        BoonFamily::Aegis => {
            raylib_sys::DrawPoly(c, 6, 11.0, 90.0, color);
            raylib_sys::DrawPoly(c, 6, 6.5, 90.0, tint(DARK, 210));
        }
        BoonFamily::Sprint => {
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
/// The build choice.  Cards are wide enough for one 12 px rule line plus one
/// flavour line, and the level pips show what a second copy buys.
unsafe fn draw_boon_choice(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 182));

    let (px, pw) = (44.0, 552.0);
    widgets::plate(px, 44.0, pw, 392.0, CYAN, 252);
    widgets::masthead(px, 55.0, pw, "裂隙增幅", "选一项装进本轮构筑，同类可叠加", CYAN);

    let offered = game.boon_choices.len().max(1) as f32;
    let gap = 16.0;
    let cw = 160.0;
    let row_w = offered * cw + (offered - 1.0) * gap;
    let first_x = 320.0 - row_w / 2.0;
    let card_y = 130.0;
    let card_h = 238.0;

    for (index, kind) in game.boon_choices.iter().enumerate() {
        let selected = index == game.boon_cursor;
        let x = first_x + index as f32 * (cw + gap);
        let (r, g, b) = kind.color();
        let color = Color { r, g, b, a: 255 };
        let level = game.boon(*kind);

        widgets::card(x, card_y, cw, card_h, color, selected);

        boon_sigil(x + cw * 0.5, card_y + 52.0, *kind, color);
        text_centered(kind.label(), x + cw * 0.5, (card_y + 86.0) as i32, 12, color);

        // 等级：当前 → 下一级，下面再用方块标出上限
        let next = (level + 1).min(kind.max());
        let lv_text = format!("Lv {} → {}", level, next);
        text_centered(&lv_text, x + cw * 0.5, (card_y + 106.0) as i32, 12, tint(MUTED, 225));
        let max = kind.max();
        let pip = 7.0;
        let total = max as f32 * (pip + 2.0) - 2.0;
        for k in 0..max {
            let px_ = x + cw * 0.5 - total / 2.0 + k as f32 * (pip + 2.0);
            let filled = k < level;
            let now = k == level;
            fill_rect(
                px_,
                card_y + 124.0,
                pip,
                5.0,
                if filled {
                    color
                } else if now {
                    // 下一级用"暗填充 + 亮顶边"表示：它还不是你的，但这
                    // 一格已经被这次选择预定了。
                    tint(color, 80)
                } else {
                    tint(MUTED, 85)
                },
            );
            if now && !filled {
                fill_rect(px_, card_y + 124.0, pip, 1.0, tint(color, 220));
            }
        }

        fill_rect(x + 18.0, card_y + 142.0, cw - 36.0, 1.0, tint(GRID, 200));
        text_centered(kind.detail(), x + cw * 0.5, (card_y + 152.0) as i32, 12, TEXT);

        // 族进度：这张卡属于哪一族、那一族已经堆了多少点、下一道门槛还差
        // 多少。行宽只有 124 px，所以解锁消息单独占风味那一行，用短箭头写法。
        let family = kind.family();
        let (fr, fg, fb) = family.color();
        let fam_color = Color { r: fr, g: fg, b: fb, a: 255 };
        let points = game.boon_family(family);
        let progress = match game.family_next(family) {
            Some((step, _)) => format!("{} {}/{}", family.label(), points as u32, step.need),
            None => format!("{} 满阶", family.label()),
        };
        text_centered(
            &progress,
            x + cw * 0.5,
            (card_y + 170.0) as i32,
            12,
            tint(fam_color, 205),
        );
        let unlock = family
            .milestones()
            .iter()
            .find(|step| points < step.need as f32 && points + kind.potency() >= step.need as f32);
        match unlock {
            Some(step) => text_centered(
                &format!("解锁{}", step.label),
                x + cw * 0.5,
                (card_y + 186.0) as i32,
                12,
                fam_color,
            ),
            None => text_centered(
                kind.flavour(),
                x + cw * 0.5,
                (card_y + 186.0) as i32,
                12,
                tint(MUTED, 175),
            ),
        }

        // 卡片底部永远留一条按钮带：选中的那张才写下按键，别的留空，
        // 这样三张卡的内容区高度一致，切换选择时文字不会跳。
        if selected {
            fill_rect(x + 18.0, card_y + 202.0, cw - 36.0, 1.0, tint(color, 80));
            text_centered("A 装入", x + cw * 0.5, (card_y + 212.0) as i32, 12, YELLOW);
        }
    }

    text_centered("←/→ 选择    A 确认", 320.0, 400, 12, tint(MUTED, 225));
}

/// The 武器房 overlay: same three-card frame as 增幅, but each card is a gun
/// with its own colour and projectile style.
/// The 武器房 overlay: same three-card frame as 增幅, but each card is a gun
/// with its own colour and projectile style.
unsafe fn draw_weapon_choice(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 182));

    let (px, pw) = (44.0, 552.0);
    widgets::plate(px, 44.0, pw, 392.0, CYAN, 252);
    widgets::masthead(px, 55.0, pw, "武器房", "三把枪里选一把，替换当前武器", CYAN);

    let gap = 16.0;
    let cw = 160.0;
    let row_w = 3.0 * cw + 2.0 * gap;
    let first_x = 320.0 - row_w / 2.0;
    let card_y = 130.0;
    let card_h = 238.0;

    for (index, kind) in game.weapon_choices.iter().enumerate() {
        let selected = index == game.weapon_cursor;
        let x = first_x + index as f32 * (cw + gap);
        let (r, g, b) = kind.accent();
        let color = Color { r, g, b, a: 255 };

        widgets::card(x, card_y, cw, card_h, color, selected);

        fill_circle(x + cw * 0.5, card_y + 52.0, 30.0, tint(color, 30));
        sprites::draw_item_icon(
            &assets().sprites,
            *kind,
            x + cw * 0.5 - 22.0,
            card_y + 30.0,
            44.0,
        );
        text_centered(kind.label(), x + cw * 0.5, (card_y + 86.0) as i32, 12, color);
        fill_rect(x + 18.0, card_y + 104.0, cw - 36.0, 1.0, tint(GRID, 200));

        // 两行参数直接和手里的枪比：比现在强就是绿的，弱就压暗。
        // 三选一的价值就是"换不换"，所以这个比较必须写在卡上。
        let spec = kind.spec();
        let cur = game.weapon.spec();
        let rate = (1.0 / spec.cooldown.max(0.01)).round() as i32;
        let cur_rate = (1.0 / cur.cooldown.max(0.01)).round() as i32;
        let dmg = spec.damage + 1;
        let cur_dmg = cur.damage + 1;
        let better = |now: i32, before: i32| {
            if now > before {
                GREEN
            } else if now < before {
                tint(MUTED, 205)
            } else {
                TEXT
            }
        };
        text_centered(
            &format!("伤害 {}", dmg),
            x + cw * 0.5,
            (card_y + 116.0) as i32,
            12,
            better(dmg, cur_dmg),
        );
        text_centered(
            &format!("射速 {}", rate),
            x + cw * 0.5,
            (card_y + 136.0) as i32,
            12,
            better(rate, cur_rate),
        );
        text_centered(
            if spec.offsets.len() > 1 { "多弹道齐射" } else { "单发直射" },
            x + cw * 0.5,
            (card_y + 158.0) as i32,
            12,
            tint(MUTED, 195),
        );

        if selected {
            fill_rect(x + 18.0, card_y + 202.0, cw - 36.0, 1.0, tint(color, 80));
            text_centered("A 换装", x + cw * 0.5, (card_y + 212.0) as i32, 12, YELLOW);
        }
    }

    // 参照物：现在手里那把。卡片上的绿/灰就是相对它算的。
    let cur = game.weapon.spec();
    let cur_rate = (1.0 / cur.cooldown.max(0.01)).round() as i32;
    text(
        &format!(
            "现用 {} · 伤害 {} · 射速 {}",
            game.weapon.label(),
            cur.damage + 1,
            cur_rate
        ),
        64,
        400,
        12,
        tint(MUTED, 205),
    );
    let hint = "←/→ 选择    A 确认";
    text(
        &hint,
        (576.0 - text_width(hint, 12)) as i32,
        400,
        12,
        tint(MUTED, 225),
    );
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
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 190));

    let (px, pw) = (44.0, 552.0);
    widgets::plate(px, 44.0, pw, 392.0, GREEN, 252);
    widgets::masthead(px, 55.0, pw, "残响补给站", "站台的最后一台售货机还亮着", GREEN);
    // 钱包挂在标题右上：买东西的时候它必须一直在视野里。
    widgets::text_right(&format!("数据币 {}", game.coins), px + pw - 22.0, 66.0, 12, ORANGE);

    let row_h = 46.0;
    let row_gap = 6.0;
    let top = 132.0;
    let left = px + 20.0;
    let rw = pw - 40.0;

    for (index, entry) in game.shop.iter().enumerate() {
        let y = top + index as f32 * (row_h + row_gap);
        let selected = index == game.shop_cursor;
        let affordable = game.coins >= entry.item.price();
        let accent = if entry.sold {
            tint(MUTED, 130)
        } else if affordable {
            GREEN
        } else {
            RED
        };

        if selected {
            widgets::slab(left, y, rw, row_h, tint(GREEN, 26));
            widgets::outline_slab(left, y, rw, row_h, tint(GREEN, 215));
            fill_rect(left, y, rw - widgets::CUT, 2.0, GREEN);
            fill_rect(left, y + 2.0, 2.0, row_h - 4.0, tint(GREEN, 120));
        } else {
            widgets::slab(left, y, rw, row_h, tint(PANEL, 212));
            widgets::outline_slab(left, y, rw, row_h, tint(GRID, 205));
        }

        // 图标住在一块小方牌里，牌子的颜色就是「买不买得起」。
        fill_rect(left + 12.0, y + 9.0, 28.0, 28.0, tint(DARK, 205));
        outline_rect(left + 12.0, y + 9.0, 28.0, 28.0, tint(accent, 140));
        shop_icon(left + 26.0, y + 23.0, entry.item, accent);

        text(
            entry.item.label(),
            (left + 50.0) as i32,
            (y + 7.0) as i32,
            12,
            if entry.sold {
                tint(MUTED, 150)
            } else if selected {
                YELLOW
            } else {
                TEXT
            },
        );
        text(
            entry.item.detail(),
            (left + 50.0) as i32,
            (y + 25.0) as i32,
            12,
            tint(MUTED, 200),
        );

        if entry.sold {
            widgets::text_right("已售出", left + rw - 14.0, y + 15.0, 12, tint(MUTED, 175));
        } else {
            let price = format!("{} 币", entry.item.price());
            widgets::text_right(
                &price,
                left + rw - 14.0,
                y + 16.0,
                12,
                if affordable { ORANGE } else { tint(RED, 205) },
            );
        }
    }

    // 离开行。它和商品行同宽同高，但用按钮样式，因为它是"走人"不是"挑选"。
    let y = top + game.shop.len() as f32 * (row_h + row_gap) + 6.0;
    widgets::button(
        left,
        y,
        rw,
        row_h,
        CYAN,
        "离开商店",
        game.shop_cursor >= game.shop.len(),
    );

    text_centered("↑/↓ 选择    A 购买    B 离开", 320.0, 400, 12, tint(MUTED, 225));
}


unsafe fn draw_event(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 190));

    let (px, pw) = (44.0, 552.0);
    let (er, eg, eb) = game.event.accent();
    let accent = Color {
        r: er,
        g: eg,
        b: eb,
        a: 255,
    };
    widgets::plate(px, 44.0, pw, 392.0, accent, 252);
    widgets::masthead(px, 55.0, pw, game.event.title(), game.event.who(), accent);
    widgets::text_right(&format!("数据币 {}", game.coins), px + pw - 22.0, 66.0, 12, ORANGE);

    // 环境一句用主色，正文用灰：先看见"这是哪儿"，再读"要付什么"。
    text(game.event.line(), (px + 24.0) as i32, 128, 12, tint(accent, 235));
    for (i, line) in wrap_cjk(game.event.body(), pw - 48.0, 12)
        .iter()
        .take(3)
        .enumerate()
    {
        text(
            line,
            (px + 24.0) as i32,
            149 + i as i32 * 17,
            12,
            tint(MUTED, 225),
        );
    }

    let row_h = 54.0;
    let row_gap = 8.0;
    let top = 212.0;
    let left = px + 20.0;
    let rw = pw - 40.0;

    for index in 0..game::EVENT_OFFERS {
        let option = match game.event_offer(index) {
            Some(option) => option,
            None => continue,
        };
        let y = top + index as f32 * (row_h + row_gap);
        let selected = index == game.event_cursor;
        let taken = game.event_taken[index];
        let affordable = game.can_pay(option.price);
        let tint_color = if taken {
            tint(MUTED, 130)
        } else if affordable {
            accent
        } else {
            RED
        };

        if selected {
            widgets::slab(left, y, rw, row_h, tint(accent, 26));
            widgets::outline_slab(left, y, rw, row_h, tint(accent, 215));
            fill_rect(left, y, rw - widgets::CUT, 2.0, accent);
            fill_rect(left, y + 2.0, 2.0, row_h - 4.0, tint(accent, 120));
        } else {
            widgets::slab(left, y, rw, row_h, tint(PANEL, 212));
            widgets::outline_slab(left, y, rw, row_h, tint(GRID, 205));
        }

        fill_rect(left + 12.0, y + 13.0, 28.0, 28.0, tint(DARK, 205));
        outline_rect(left + 12.0, y + 13.0, 28.0, 28.0, tint(tint_color, 140));
        event_icon(left + 26.0, y + 27.0, game.event, index, tint_color);

        text(
            option.label,
            (left + 50.0) as i32,
            (y + 11.0) as i32,
            12,
            if taken {
                tint(MUTED, 150)
            } else if selected {
                YELLOW
            } else {
                TEXT
            },
        );
        text(
            option.detail,
            (left + 50.0) as i32,
            (y + 31.0) as i32,
            12,
            tint(MUTED, 200),
        );

        if taken {
            widgets::text_right("已换", left + rw - 14.0, y + 19.0, 12, tint(MUTED, 175));
        } else {
            widgets::text_right(
                &option.price.tag(),
                left + rw - 14.0,
                y + 19.0,
                12,
                if affordable { ORANGE } else { tint(RED, 205) },
            );
        }
    }

    let y = top + game::EVENT_OFFERS as f32 * (row_h + row_gap) + 4.0;
    widgets::button(
        left,
        y,
        rw,
        38.0,
        accent,
        "起身离开",
        game.event_cursor >= game::EVENT_OFFERS,
    );

    text_centered("↑/↓ 选择    A 交换    B 离开", 320.0, 400, 12, tint(MUTED, 225));
}

/// 交易的两行各自的记号：第一行是"他要什么"，第二行是"他给什么"。
unsafe fn event_icon(cx: f32, cy: f32, kind: game::EventKind, index: usize, color: Color) {
    let c = Vec2 { x: cx, y: cy };
    match (kind, index) {
        (game::EventKind::Merchant, 0) => {
            // 枪：一条枪管加一个握把。
            fill_rect(cx - 10.0, cy - 3.0, 20.0, 4.0, color);
            fill_rect(cx - 2.0, cy + 1.0, 5.0, 8.0, tint(color, 210));
            fill_rect(cx + 6.0, cy - 6.0, 3.0, 4.0, color);
        }
        (game::EventKind::Merchant, _) => {
            raylib_sys::DrawPoly(c, 4, 8.0, 45.0, color);
            raylib_sys::DrawPoly(c, 4, 4.0, 45.0, tint(DARK, 235));
        }
        (game::EventKind::Agent, 0) => {
            // 补给箱：盖子上一个十字。
            fill_rect(cx - 8.0, cy - 6.0, 16.0, 13.0, tint(color, 60));
            outline_rect(cx - 8.0, cy - 6.0, 16.0, 13.0, color);
            fill_rect(cx - 1.0, cy - 4.0, 2.0, 9.0, color);
            fill_rect(cx - 5.0, cy - 1.0, 10.0, 2.0, color);
        }
        (game::EventKind::Agent, _) => {
            // 终端：一块亮着的屏，右下角缺一口。
            fill_rect(cx - 8.0, cy - 7.0, 16.0, 14.0, tint(color, 55));
            outline_rect(cx - 8.0, cy - 7.0, 16.0, 14.0, color);
            fill_rect(cx - 5.0, cy - 4.0, 10.0, 2.0, tint(color, 190));
            fill_rect(cx - 5.0, cy + 0.0, 6.0, 2.0, tint(color, 150));
        }
        (game::EventKind::Altar, 0) => {
            // 一滴血：尖朝上的菱形。
            raylib_sys::DrawPoly(c, 4, 9.0, 0.0, color);
            raylib_sys::DrawPoly(c, 4, 4.0, 0.0, tint(DARK, 235));
        }
        (game::EventKind::Altar, _) => {
            // 护盾电池：一节电芯，顶上一个正极帽。画成盾牌在这个尺寸下
            // 只剩一个空方框，反而看不出是"护盾"。
            fill_rect(cx - 6.0, cy - 5.0, 12.0, 14.0, tint(color, 55));
            outline_rect(cx - 6.0, cy - 5.0, 12.0, 14.0, color);
            fill_rect(cx - 3.0, cy - 8.0, 6.0, 3.0, color);
            fill_rect(cx - 3.0, cy - 1.0, 6.0, 2.0, tint(color, 210));
            fill_rect(cx - 3.0, cy + 3.0, 6.0, 2.0, tint(color, 150));
        }
        (game::EventKind::Terminal, 0) => {
            // 一卷档案：三条横线。
            for i in 0..3 {
                fill_rect(cx - 8.0, cy - 6.0 + i as f32 * 5.0, 16.0 - i as f32 * 3.0, 2.0, color);
            }
        }
        (game::EventKind::Terminal, _) => {
            // 写入：一支往下的箭头。杆要够粗、头要够宽，否则 28 px 的
            // 方牌里它会读成一个感叹号。
            fill_rect(cx - 2.0, cy - 9.0, 4.0, 12.0, color);
            // 箭头用五条横杠叠出来，不用 DrawTriangle：这个尺寸下三角形
            // 的绕向在 y 轴翻转后不可靠，画出来是空的，而叠条永远对得上像素网格。
            for i in 0..5 {
                let w = 16.0 - i as f32 * 3.2;
                fill_rect(cx - w * 0.5, cy + 2.0 + i as f32 * 1.8, w, 1.8, color);
            }
        }
    }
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
        NodeKind::Weapon => {
            // A gun silhouette: barrel plus grip.
            fill_rect(cx - 13.0, cy - 7.0, 22.0, 7.0, tint(color, 220));
            fill_rect(cx - 5.0, cy, 7.0, 12.0, tint(color, 180));
            fill_rect(cx + 9.0, cy - 5.0, 6.0, 3.0, color);
            fill_circle(cx - 8.0, cy - 3.0, 2.0, color);
        }
        NodeKind::Reward => {
            // A chest with its lid lifted.
            fill_rect(cx - 13.0, cy - 2.0, 26.0, 13.0, tint(color, 75));
            outline_rect(cx - 13.0, cy - 2.0, 26.0, 13.0, color);
            fill_rect(cx - 11.0, cy - 12.0, 22.0, 6.0, color);
            fill_rect(cx - 2.0, cy + 2.0, 4.0, 6.0, color);
        }
        NodeKind::Trial => {
            // An hourglass inside a ring.
            raylib_sys::DrawCircleLines(cx as c_int, cy as c_int, 14.0, color);
            raylib_sys::DrawTriangle(
                Vec2 { x: cx - 7.0, y: cy - 9.0 },
                Vec2 { x: cx + 7.0, y: cy - 9.0 },
                Vec2 { x: cx, y: cy },
                tint(color, 210),
            );
            raylib_sys::DrawTriangle(
                Vec2 { x: cx - 7.0, y: cy + 9.0 },
                Vec2 { x: cx + 7.0, y: cy + 9.0 },
                Vec2 { x: cx, y: cy },
                color,
            );
        }
        NodeKind::Event => {
            // A question mark built from an arc and a dot.
            raylib_sys::DrawRing(c, 5.0, 8.0, 90.0, 300.0, 14, color);
            fill_rect(cx + 2.0, cy - 3.0, 5.0, 4.0, color);
            fill_rect(cx + 2.0, cy + 1.0, 3.0, 7.0, color);
            fill_circle(cx, cy + 12.0, 2.0, color);
        }
        NodeKind::Curse => {
            // A hooked sigil: ring with a thorn.
            raylib_sys::DrawRing(c, 8.0, 11.0, 0.0, 360.0, 20, color);
            raylib_sys::DrawTriangle(
                Vec2 { x: cx, y: cy - 16.0 },
                Vec2 { x: cx - 5.0, y: cy - 6.0 },
                Vec2 { x: cx + 5.0, y: cy - 6.0 },
                color,
            );
            fill_circle(cx, cy, 3.0, tint(DARK, 230));
        }
        NodeKind::Vault => {
            // A stacked bar of gold behind a keyhole.
            fill_rect(cx - 12.0, cy - 10.0, 24.0, 20.0, tint(color, 60));
            outline_rect(cx - 12.0, cy - 10.0, 24.0, 20.0, color);
            fill_circle(cx, cy - 3.0, 4.0, color);
            fill_rect(cx - 2.0, cy - 3.0, 4.0, 9.0, color);
        }
        NodeKind::Gate => {
            // 守门：落下的闸门（门框 + 闸齿 + 底梁），最后一只眼。
            // 不复用首领的冠：冠是"终点"，闸是"你过不去"。
            outline_rect(cx - 13.0, cy - 14.0, 26.0, 24.0, tint(color, 210));
            for i in 0..4 {
                fill_rect(cx - 11.0 + i as f32 * 6.0, cy - 12.0, 4.6, 11.0, tint(color, 150));
            }
            fill_rect(cx - 13.0, cy + 1.0, 26.0, 3.0, color);
            fill_circle(cx, cy + 9.0, 3.0, tint(color, 235));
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
        NodeKind::Gate => (
            "两波杂兵，然后守门人到场",
            ["血条比终章短一截", "赢了掉一件增幅"],
            "守门",
        ),
        NodeKind::Weapon => (
            "三把枪里挑一把",
            ["立刻换掉手中武器", "每把弹道都不同"],
            "换枪",
        ),
        NodeKind::Reward => (
            "数据币、回血、护盾",
            ["进门就结算", "不用打"],
            "白拿",
        ),
        NodeKind::Trial => (
            "带条件的短战斗",
            ["无伤或不放技能", "达成才给奖励"],
            "试炼",
        ),
        NodeKind::Event => (
            "裂隙里的一次抉择",
            ["代价与收获同时给", "没有标准答案"],
            "事件",
        ),
        NodeKind::Curse => (
            "一层强增幅，一份代价",
            ["强度高于普通增幅", "会削掉一项属性"],
            "诅咒",
        ),
        NodeKind::Vault => (
            "一小波守卫，一地掉落",
            ["掉落密度翻倍", "打完直接开箱"],
            "藏宝",
        ),
    }
}

unsafe fn draw_route(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 196));

    let (px, pw) = (44.0, 552.0);
    widgets::plate(px, 44.0, pw, 392.0, CYAN, 252);
    widgets::masthead(px, 55.0, pw, "选择路线", "裂隙分叉 · 走哪条，这一轮就是哪种形状", CYAN);

    let next = (game.node_index + 1).min(NODE_COUNT - 1);
    let cw = 216.0;
    let card_y = 124.0;
    let card_h = 236.0;

    for index in 0..2 {
        let kind = game.route_options[next][index];
        let color = node_color(kind);
        let selected = index == game.route_cursor;
        let x = 92.0 + index as f32 * 240.0;
        let (detail, perks, tag) = route_copy(kind);

        widgets::card(x, card_y, cw, card_h, color, selected);

        // 标签芯片放左上：右上角被切掉了，那里只能留空。
        let tag_w = text_width(tag, 12) + 12.0;
        fill_rect(x + 10.0, card_y + 10.0, tag_w, 18.0, tint(color, 34));
        outline_rect(x + 10.0, card_y + 10.0, tag_w, 18.0, tint(color, 120));
        text(tag, (x + 16.0) as i32, (card_y + 13.0) as i32, 12, color);

        route_icon(x + cw * 0.5, card_y + 48.0, kind, color);
        text_centered(kind.label(), x + cw * 0.5, (card_y + 80.0) as i32, 12, color);
        fill_rect(x + 18.0, card_y + 100.0, cw - 36.0, 1.0, tint(GRID, 200));

        if kind == NodeKind::Elite {
            // 悬赏：精英节点的三个词缀在开局就抽定了。卡片把这一局会遇到的
            // 三道题写在门口，玩家可以带着构筑去挑，而不是进门才被告知。
            text("本局悬赏", (x + 16.0) as i32, (card_y + 110.0) as i32, 12, tint(MUTED, 210));
            for (i, affix) in game.elite_marks.iter().enumerate() {
                let ly = card_y + 130.0 + i as f32 * 20.0;
                let (r, g, b) = affix.color();
                let mark = Color { r, g, b, a: 255 };
                fill_rect(x + 16.0, ly + 4.0, 5.0, 5.0, mark);
                text(affix.label(), (x + 28.0) as i32, ly as i32, 12, mark);
                text(affix.note(), (x + 66.0) as i32, ly as i32, 12, tint(MUTED, 235));
            }
        } else {
            text_centered(detail, x + cw * 0.5, (card_y + 110.0) as i32, 12, TEXT);
            for (i, line) in perks.iter().enumerate() {
                let ly = (card_y + 136.0 + i as f32 * 22.0) as i32;
                fill_rect(x + 22.0, (ly + 7) as f32, 4.0, 4.0, tint(color, 210));
                text(line, (x + 34.0) as i32, ly, 12, tint(MUTED, 230));
            }
        }

        // 卡片底部按钮带：两张卡永远在同一基线上，切换时不会跳。
        let band = card_y + card_h - 34.0;
        fill_rect(x + 18.0, band, cw - 36.0, 1.0, tint(color, if selected { 90 } else { 40 }));
        if selected {
            text_centered("A 进入", x + cw * 0.5, (band + 10.0) as i32, 12, YELLOW);
        }
    }

    // 出发前的简报条：终点是谁、这局攒了什么、按什么出发。三件事一行读完。
    let foot_y = 370.0;
    let (fx, fw) = (px + 20.0, pw - 40.0);
    widgets::slab(fx, foot_y, fw, 48.0, tint(DARK, 190));
    widgets::outline_slab(fx, foot_y, fw, 48.0, tint(GRID, 210));

    let (br, bg, bb) = sprites::boss_accent(game.boss_variant);
    let boss_color = Color { r: br, g: bg, b: bb, a: 255 };
    // 菱形而不是方块：方块在这个界面里已经被节点格子占用了，菱形读起来
    // 是「标记」，不会被误认成又一个节点。
    raylib_sys::DrawPoly(Vec2 { x: fx + 16.0, y: foot_y + 15.0 }, 4, 4.6, 0.0, boss_color);
    let boss_line = format!("终点 · 首领 {}", game.boss.label());
    text(&boss_line, (fx + 28.0) as i32, (foot_y + 9.0) as i32, 12, boss_color);
    // 预兆 is part of the promise, not a surprise: the last fork is chosen
    // with this line in view.
    let (or_, og, ob) = game.boss_omen.color();
    let omen_color = Color { r: or_, g: og, b: ob, a: 255 };
    let ox = fx + 28.0 + text_width(&boss_line, 12) + 12.0;
    text("·", ox as i32, (foot_y + 9.0) as i32, 12, tint(MUTED, 200));
    text(game.boss_omen.label(), (ox + 10.0) as i32, (foot_y + 9.0) as i32, 12, omen_color);

    // 按键提示和终点同行右对齐：第二行留给数字，两行各占一侧，
    // 否则"击杀 68"会和"←/→ 选择"挤成一句。
    let hint = "←/→ 选择    A 确认";
    text(
        &hint,
        (fx + fw - 14.0 - text_width(hint, 12)) as i32,
        (foot_y + 9.0) as i32,
        12,
        tint(MUTED, 235),
    );

    let summary = format!(
        "当前构筑  增幅 {} 层 · 数据币 {} · 击杀 {}",
        game.boon_total(),
        game.coins,
        game.kills
    );
    text(&summary, (fx + 28.0) as i32, (foot_y + 28.0) as i32, 12, tint(MUTED, 220));
}

/// One colour per answer: cold for sealing, warm for taking the rift into the
/// city, and the character's own violet for the one that is not a person any
/// more.
fn ending_color(index: usize) -> Color {
    match index {
        0 => CYAN,
        1 => ORANGE,
        _ => MAGENTA,
    }
}

/// 终章之后: the core asks, and three answers stand on the table.  Same card
/// language as the fork picker, except each card is a whole ending and the body
/// is what it costs.
unsafe fn draw_ending(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 222));

    let (px, py, pw, ph) = (44.0, 22.0, 552.0, 408.0);
    widgets::plate(px, py, pw, ph, MAGENTA, 253);
    widgets::masthead(
        px,
        py + 11.0,
        pw,
        "裂隙核心",
        "它不恨你，只是一直在问：你还要再回来几次？",
        MAGENTA,
    );

    let (cw, ch, gap) = (168.0, 252.0, 16.0);
    let left = px + (pw - (cw * 3.0 + gap * 2.0)) * 0.5;
    let card_y = 112.0;

    for index in 0..ENDING_COUNT {
        let ending = &ENDINGS[index];
        let open = game.ending_available(index);
        let selected = index == game.ending_cursor;
        let color = if open { ending_color(index) } else { tint(MUTED, 200) };
        let x = left + index as f32 * (cw + gap);
        widgets::card(x, card_y, cw, ch, color, selected && open);
        if !open {
            // A locked answer keeps the card, greys the art: the shape of the
            // hidden ending should be visible before it can be taken.
            fill_rect(x + 2.0, card_y + 2.0, cw - 4.0, ch - 4.0, tint(DARK, 132));
        }

        let tag_w = text_width(ending.tag, 12) + 12.0;
        fill_rect(x + 10.0, card_y + 10.0, tag_w, 18.0, tint(color, 34));
        outline_rect(x + 10.0, card_y + 10.0, tag_w, 18.0, tint(color, 120));
        text(ending.tag, (x + 16.0) as i32, (card_y + 13.0) as i32, 12, color);

        text_centered(ending.title, x + cw * 0.5, (card_y + 40.0) as i32, 24, color);
        fill_rect(x + 14.0, card_y + 74.0, cw - 28.0, 1.0, tint(GRID, 200));
        text_centered(
            ending.choice,
            x + cw * 0.5,
            (card_y + 84.0) as i32,
            12,
            if open { TEXT } else { tint(MUTED, 210) },
        );

        for (i, line) in wrap_cjk(ending.body, cw - 20.0, 12).iter().take(8).enumerate() {
            text(
                line,
                (x + 10.0) as i32,
                (card_y + 102.0 + i as f32 * 16.0) as i32,
                12,
                tint(MUTED, if open { 230 } else { 170 }),
            );
        }

        let band = card_y + ch - 30.0;
        fill_rect(x + 14.0, band, cw - 28.0, 1.0, tint(color, if selected { 90 } else { 40 }));
        if open {
            text_centered(ending.badge, x + cw * 0.5, (band + 8.0) as i32, 12, color);
        } else {
            text_centered(
                game.ending_hint(index),
                x + cw * 0.5,
                (band + 8.0) as i32,
                12,
                tint(MUTED, 205),
            );
        }
    }

    text_centered("←/→ 选择    A 回答", 320.0, 386, 12, tint(MUTED, 235));
}

/// The answer, written out.  One short paragraph, the neon sign it lights, and
/// nothing else competing for the eye.
unsafe fn draw_epilogue(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 238));

    let Some(index) = ENDINGS.iter().position(|e| e.bit == game.ending_taken) else {
        return;
    };
    let ending = &ENDINGS[index];
    let color = ending_color(index);

    let fade = (game.epilogue_t * 1.6).min(1.0);
    let a = |v: f32| (v * fade).clamp(0.0, 255.0) as u8;
    let ink = |c: Color, v: f32| Color { r: c.r, g: c.g, b: c.b, a: a(v) };

    fill_rect(0.0, 74.0, SCREEN_W as f32, 1.0, ink(color, 90.0));
    fill_rect(180.0, 74.0, 280.0, 1.0, ink(color, 220.0));

    text_centered(ending.tag, 320.0, 92, 12, ink(color, 220.0));
    text_centered(ending.title, 320.0, 108, 32, ink(color, 255.0));
    // 32 号字实际占 48 px，所以下面这行要让到 168，否则引号会压到大字的下沿。
    text_centered(&format!("「{}」", ending.choice), 320.0, 168, 12, ink(TEXT, 200.0));

    let lines = wrap_cjk(ending.body, 420.0, 12);
    let top = 202.0;
    for (i, line) in lines.iter().enumerate() {
        text_centered(line, 320.0, (top + i as f32 * 20.0) as i32, 12, ink(TEXT, 236.0));
    }

    // 点亮的灯牌：结局的实物形状，比一个勾更像个纪念品。
    let badge_y = top + lines.len() as f32 * 20.0 + 34.0;
    let label = format!("灯牌点亮 · {}", ending.badge);
    let bw = text_width(&label, 12) + 46.0;
    let bx = 320.0 - bw * 0.5;
    widgets::slab(bx, badge_y, bw, 26.0, ink(DARK, 226.0));
    widgets::outline_slab(bx, badge_y, bw, 26.0, ink(color, 190.0));
    fill_rect(bx, badge_y, bw - widgets::CUT, 2.0, ink(color, 255.0));
    // 一颗菱形灯在左端，给牌子一个"亮着"的实物感。
    raylib_sys::DrawPoly(
        Vec2 { x: bx + 16.0, y: badge_y + 13.0 },
        4,
        4.5,
        0.0,
        ink(color, 240.0),
    );
    text_centered(&label, 320.0, (badge_y + 7.0) as i32, 12, ink(color, 245.0));

    if game.epilogue_t > 0.6 {
        text_centered("A 返回残响站", 320.0, 410, 12, ink(YELLOW, 230.0));
    }
}

unsafe fn draw_settlement(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 184));

    let accent = if game.cleared { CYAN } else { MAGENTA };
    let (px, py, pw, ph) = (56.0, 48.0, 528.0, 384.0);
    widgets::plate(px, py, pw, ph, accent, 252);

    if game.cleared {
        text_centered("裂隙已通关", 320.0, 62, 24, CYAN);
    } else {
        text_centered("信号中断", 320.0, 62, 24, MAGENTA);
    }
    // 通关的那一局要说清是哪一个结局：结局是这一轮唯一带到局外的东西。
    let answered = ENDINGS.iter().position(|e| e.bit == game.ending_taken);
    let sub = match answered {
        Some(index) => format!("{} · {}", ENDINGS[index].tag, ENDINGS[index].title),
        None => if game.cleared {
            "这一轮走到最后一道门后面"
        } else {
            "这一轮的记录留在下面的表里"
        }
        .to_string(),
    };
    text_centered(&sub, 320.0, 98, 12, tint(MUTED, 210));
    fill_rect(px + 24.0, 120.0, pw - 48.0, 1.0, tint(accent, 70));
    fill_rect(px + 24.0, 120.0, 88.0, 1.0, tint(accent, 210));

    // 评级：左侧一块方牌，字母越大越靠上。牌外再加一圈描边，把它从
    // 明细表里单独提出来 —— 结算页只有一个是"结论"，其余都是"账"。
    let rank = game.rank();
    let rank_color = match rank {
        "S" => YELLOW,
        "A" => CYAN,
        "B" => GREEN,
        _ => MUTED,
    };
    let (rx, ry, rs) = (px + 24.0, 138.0, 108.0);
    widgets::outline_slab(rx - 3.0, ry - 3.0, rs + 6.0, rs + 6.0, tint(rank_color, 40));
    widgets::slab(rx, ry, rs, rs, tint(DARK, 225));
    widgets::outline_slab(rx, ry, rs, rs, tint(rank_color, 210));
    fill_rect(rx, ry, rs - widgets::CUT, 3.0, rank_color);
    text_centered(rank, rx + rs * 0.5, (ry + 24.0) as i32, 32, rank_color);
    text_centered("评级", rx + rs * 0.5, (ry + 84.0) as i32, 12, tint(MUTED, 220));

    // 明细：构筑与货币也进结算，方便判断这一轮是被什么推着的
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
    let lx = px + 152.0;
    let lw = pw - 152.0 - 24.0;
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 138.0 + i as f32 * 26.0;
        let color = match *label {
            "残响" => GREEN,
            "数据币" => ORANGE,
            "受伤" if game.no_hit => YELLOW,
            _ => TEXT,
        };
        widgets::stat_row(lx, y, lw, label, value, color);
    }

    widgets::button(
        px + 24.0,
        py + ph - 56.0,
        pw - 48.0,
        30.0,
        ORANGE,
        "A 返回残响站",
        true,
    );
}

/// 本层地图：九乘七的格子，走过的是暗块，清过的是实块，脚下那格套一圈
/// 黄边，首领房没打掉之前点一颗红芯。暂停时看，战斗时 HUD 只报进度。
unsafe fn draw_minimap(game: &Game, x: f32, y: f32) {
    let cw = 7.0;
    let gap = 1.0;
    let w = dungeon::MAP_W as f32 * (cw + gap) + 5.0;
    let h = dungeon::MAP_H as f32 * (cw + gap) + 5.0;
    widgets::plate(x, y, w, h, CYAN, 236);
    text(
        "本层",
        (x + 4.0) as i32,
        (y - 16.0) as i32,
        12,
        tint(MUTED, 235),
    );
    for gy in 0..dungeon::MAP_H {
        for gx in 0..dungeon::MAP_W {
            let pos = dungeon::Pos::new(gx, gy);
            let Some(cell) = game.map.at(pos) else {
                continue;
            };
            let px = x + 2.0 + gx as f32 * (cw + gap);
            let py = y + 2.0 + gy as f32 * (cw + gap);
            let color = node_color(cell.kind);
            if cell.cleared {
                fill_rect(px, py, cw, cw, tint(color, 225));
            } else if cell.visited {
                fill_rect(px, py, cw, cw, tint(color, 55));
                outline_rect(px, py, cw, cw, tint(color, 200));
            } else {
                // 没走到过的房也画出来：这一层的形状要能提前看，不然地图
                // 只是一块空框。
                fill_rect(px, py, cw, cw, tint(DARK, 160));
                outline_rect(px, py, cw, cw, tint(MUTED, 120));
            }
            if cell.kind == NodeKind::Boss && !cell.cleared {
                fill_rect(px + 2.0, py + 2.0, 2.0, 2.0, BOSS);
            }
            if pos == game.cell {
                outline_rect(px - 1.0, py - 1.0, cw + 2.0, cw + 2.0, YELLOW);
            }
        }
    }
}

unsafe fn draw_paused(game: &Game) {
    draw_world(game);
    fill_rect(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32, tint(DARK, 182));
    let (px, py, pw, ph) = (148.0, 72.0, 344.0, 336.0);
    widgets::plate(px, py, pw, ph, CYAN, 252);
    text_centered("已暂停", 320.0, (py + 14.0) as i32, 24, CYAN);
    // Who is holding the controller, in that character's own colour.  The
    // pause board is where a run is judged, so it should say whose run it is.
    fill_rect(px + 24.0, py + 62.0, pw - 48.0, 1.0, tint(CYAN, 70));
    fill_rect(px + 24.0, py + 62.0, 88.0, 1.0, tint(CYAN, 210));

    let rows = [
        (
            "节点",
            format!("{}/{}  {}", game.node_index + 1, NODE_COUNT, game.node_kind.label()),
        ),
        // 章节在这一局里是"我在哪"，比粒子档位更该占这行。
        ("章节", game.chapter_line()),
        (
            "房间",
            format!("{}·{}", game.room_name(), game.room_layout()),
        ),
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
        ("数据币", game.coins.to_string()),
    ];
    let lx = px + 22.0;
    let lw = pw - 44.0;
    for (i, (label, value)) in rows.iter().enumerate() {
        widgets::stat_row(lx, py + 74.0 + i as f32 * 20.0, lw, label, value, TEXT);
    }
    // Whose run this is, in that character's own colour.  The board is where a
    // run gets judged, so it should name the build behind it.
    let spec = game.hero_spec();
    let (hr, hg, hb) = spec.accent;
    let hero_color = Color { r: hr, g: hg, b: hb, a: 255 };
    widgets::stat_row(
        lx,
        py + 74.0 + rows.len() as f32 * 20.0,
        lw,
        "角色",
        &format!("{} · {}", HERO_NAMES[game.hero], spec.role),
        hero_color,
    );

    // 这一层的形状：暂停时才看得全，战斗时看它只会分心。
    draw_minimap(game, SCREEN_W as f32 - 84.0, 96.0);

    // 套装进度：八族各两格，亮起来的那格就是已经生效的门槛。放在暂停面板
    // 是因为它是"我现在是一套什么构筑"，不是战斗中要一直盯着的东西。
    let cell = (pw - 44.0) / 8.0;
    let gy = py + 240.0;
    fill_rect(lx, gy - 12.0, lw, 1.0, tint(GRID, 190));
    for (i, family) in BoonFamily::ALL.iter().enumerate() {
        let cx = lx + cell * (i as f32 + 0.5);
        let (r, g, b) = family.color();
        let color = Color { r, g, b, a: 255 };
        let tier = game.family_tier(*family);
        let points = game.boon_family(*family);
        for k in 0..2usize {
            let bx = cx - 10.0 + k as f32 * 12.0;
            let lit = points >= FAMILY_STEPS[k] as f32;
            fill_rect(bx, gy, 9.0, 8.0, if lit { color } else { tint(GRID, 205) });
            outline_rect(
                bx,
                gy,
                9.0,
                8.0,
                tint(color, if lit { 210 } else { 95 }),
            );
        }
        text_centered(
            family.label(),
            cx,
            (gy + 12.0) as i32,
            12,
            if tier > 0 {
                tint(color, 235)
            } else {
                tint(MUTED, 190)
            },
        );
    }

    let hint_y = py + ph - 56.0;
    text_centered("按 P 继续", 320.0, hint_y as i32, 12, YELLOW);
    text_centered("Y / F 切换粒子密度", 320.0, (hint_y + 18.0) as i32, 12, tint(CYAN, 220));
    text_centered("关闭窗口返回启动器", 320.0, (hint_y + 36.0) as i32, 12, tint(MUTED, 210));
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
        fx_toggle: pressed(Button::Y)
            || unsafe { raylib_sys::IsKeyPressed(raylib_sys::KeyboardKey::KEY_F as i32) },
    }
}

/// Every scene in one place, so the bench can draw whatever the state says.
pub(crate) unsafe fn draw_current(game: &Game) {
    match game.scene {
        Scene::Boot => screens::draw_boot(game),
        Scene::Title => screens::draw_title(game),
        Scene::Station => screens::draw_hub(game),
        Scene::Combat => draw_combat(game),
        Scene::Boon => draw_boon_choice(game),
        Scene::Weapon => draw_weapon_choice(game),
        Scene::Shop => draw_shop(game),
        Scene::Event => draw_event(game),
        Scene::Route => draw_route(game),
        Scene::Ending => draw_ending(game),
        Scene::Epilogue => draw_epilogue(game),
        Scene::Settlement => draw_settlement(game),
        Scene::Paused => draw_paused(game),
    }
    draw_ui_fx(game);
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

/// Fixed shelter state for stills: generous echo totals, a few talents and a
/// stocked kit shelf, so every panel has something to show.  Never marked
/// dirty, so a capture cannot overwrite the player's real save.
fn demo_shelter(game: &mut Game) {
    game.save.echoes = 148;
    game.save.runs = 7;
    game.save.best_room = 4;
    game.save.vitality = 2;
    game.save.damage = 3;
    game.save.dash = 1;
    game.save.kit_shield = 1;
    game.save.kit_coins = 2;
    game.save.kit_health = 1;
    // The shelter demo shows an open drawer: the roster's locked state has
    // its own capture scene.
    game.save.unlocked = u32::MAX;
    game.save.hero = 3;
    game.hero = 3;
    game.refresh_player();
    // A still must not show the "第 1 波" toast left over from preloading.
    game.toast.clear();
    game.toast_timer = 0.0;
    game.save_dirty = false;
}

fn main() {
    let title = CString::new("霓虹裂隙 V2").unwrap();
    unsafe {
        raylib_sys::InitWindow(SCREEN_W, SCREEN_H, title.as_ptr());
        raylib_sys::SetTargetFPS(60);
        let _ = ASSETS.set(Assets {
            ui: UiFont::load(),
            ui_hud: UiFont::load_hud(),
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
            "neon-rift-v2 bench: window {SCREEN_W}x{SCREEN_H}, maxed build, 16 bodies held alive (a stress ceiling above the 10-per-wave layout)"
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
            assets.ui_hud.unload();
                assets.ui_hud.unload();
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
            "boot" => {
                // boot [seconds]: freeze the opening animation for a still.
                game.scene = Scene::Boot;
                game.boot_t = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(1.9);
            }
            "title" => {
                demo_shelter(&mut game);
                game.scene = Scene::Title;
                game.title_cursor = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0usize)
                    .min(2);
                match game.title_cursor {
                    1 => game.open_panel(Panel::Save, Scene::Title),
                    2 => game.open_panel(Panel::Options, Scene::Title),
                    _ => {}
                }
            }
            "station" | "hub" => {
                demo_shelter(&mut game);
                // station [seconds] [greet]: hold the camp at a given clock, so
                // the idle loops of the six residents can be checked frame by
                // frame.  The optional greet offset pins the bow mid-way.
                game.time = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0.0);
                if let Some(greet) = args.get(4).and_then(|v| v.parse::<f32>().ok()) {
                    game.hub_greet_t = (crate::game::HUB_GREET_LEN - greet).max(0.0);
                }
                game.toast.clear();
                game.toast_timer = 0.0;
                game.scene = Scene::Station;
            }
            "hubmap" | "hubroster" | "hubroster2" | "hubtalents" | "hubmarket" | "hubsave"
            | "huboptions" => {
                demo_shelter(&mut game);
                game.scene = Scene::Station;
                if scene == "hubroster2" {
                    // A locked card: echoes short of the price, and a roster
                    // that only has the two starters open.
                    game.save.unlocked = 0b000_0011;
                    game.hero = 5;
                    game.save.echoes = 148;
                }
                let panel = match scene {
                    "hubmap" => Panel::Map,
                    "hubroster" | "hubroster2" => Panel::Roster,
                    "hubtalents" => Panel::Talents,
                    "hubmarket" => Panel::Market,
                    "hubsave" => Panel::Save,
                    _ => Panel::Options,
                };
                game.hub_focus = match panel {
                    Panel::Map => 0,
                    Panel::Roster => 1,
                    Panel::Talents => 2,
                    Panel::Market => 3,
                    Panel::Save => 4,
                    _ => 5,
                };
                game.open_panel(panel, Scene::Station);
                // 档案柜有三个抽屉，截图时用第 4 个参数指定页。
                if panel == Panel::Save {
                    game.panel_page = args
                        .get(4)
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(0usize)
                        .min(game::PANEL_SAVE_PAGES - 1);
                }
                game.panel_cursor = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0usize)
                    .min(game.panel_rows().saturating_sub(1));
            }
            "map" => {
                // 暂停页：一层的地图、套装进度和这一局的读数一起看。
                game.start_run();
                game.paused_from = Scene::Combat;
                game.scene = Scene::Paused;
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
                game.player.rect.x = gate_rect().x - 46.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.camera_x = WORLD_W - SCREEN_W as f32;
                game.weapon = WeaponKind::Rail;
                game.toast = "房间已清空".into();
                game.toast_timer = 2.0;
            }
            "shots" => {
                // The hostile bolt on its own, so it can be compared with the
                // player shots on the "guns" board and never be mistaken for
                // one of them.
                game.start_run();
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.bullets.clear();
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
            "hud" => {
                // A run as 锤骨, so the skill block, the accent and the shot
                // maths are all the second character's rather than 凛's.
                game.save.unlocked = u32::MAX;
                game.save.hero = 3;
                game.hero = 3;
                game.start_run();
                game.scene = Scene::Combat;
            }
            "wave" => {
                // A full ten-monster wave plus the elite escort, for checking
                // crowd readability and the violet elite tint.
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
                    life: game::PICKUP_LIFE,
                });
                game.player.rect.x = 476.0;
                // Show the pickup toast so the Chinese glyphs get checked too.
                game.toast = format!("拾取：{}", game::DropKind::Cell.label());
                game.toast_timer = 3.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "pickup" | "pickup_fade" => {
                // A gun under the hero with the prompt up: guns are taken with
                // a press now, so the capture has to prove the banner reads and
                // the halo lifts the right icon.  `pickup_fade` runs the same
                // shot with the floor clock almost out, to check that a gun on
                // its way off the floor is still legible.
                game.start_run();
                game.enemies.clear();
                game.bullets.clear();
                game.pickups.clear();
                game.player.rect.x = 96.0;
                game.player.facing = 1.0;
                let cx = game.player.rect.x + game.player.rect.w * 0.5;
                let life = if scene == "pickup_fade" {
                    game::PICKUP_FADE * 0.32
                } else {
                    game::PICKUP_LIFE
                };
                game.pickups.push(game::Pickup {
                    active: true,
                    kind: WeaponKind::Pulse,
                    rect: game::Rect::new(cx + 18.0, 424.0 - 34.0, 30.0, 30.0),
                    phase: 0.0,
                    life,
                });
                // The clock is set after the short warm-up so the fade lands on
                // the captured frame instead of three frames earlier.
                for _ in 0..20 {
                    game.update(1.0 / 60.0, InputState::default());
                }
                if let Some(pickup) = game.pickups.first_mut() {
                    pickup.life = life;
                }
            }
            "event" | "event_agent" | "event_altar" | "event_terminal" | "event_dark" => {
                // 事件房四张脸。`event_dark` 停在商人那张，但把钱包和生命压低，
                // 验证付不起时价格变红、整行仍然可读。
                game.start_run();
                game.enemies.clear();
                game.bullets.clear();
                game.pickups.clear();
                game.event = match scene {
                    "event_agent" => game::EventKind::Agent,
                    "event_altar" => game::EventKind::Altar,
                    "event_terminal" => game::EventKind::Terminal,
                    _ => game::EventKind::Merchant,
                };
                game.event_cursor = 0;
                game.event_taken = [false; game::EVENT_OFFERS];
                if scene == "event_dark" {
                    game.coins = 0;
                    game.player.hp = 2;
                    game.player.max_hp = 2;
                    game.player.shield_cap = 2;
                } else {
                    // 钱包里得有钱，截图才能看出"付得起"这一档的颜色。
                    game.coins = 62;
                }
                game.scene = Scene::Event;
            }
            "keeper" => {
                // 守门战：清掉两波杂兵让守门人出场，把血条、名字与站姿
                // 一起截下来。章节卡在这里收掉——它进房只停 2.6 秒，截图
                // 要验的是血条那一块。
                game.start_run();
                // 第 4 个参数挑哪一道门：默认第五章，传 2 就是第二章那道。
                let node = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(4usize);
                game.load_node(node);
                let mut guard = 0;
                while !game.gate_woken && guard < 400 {
                    for enemy in &mut game.enemies {
                        if !enemy.is_boss() {
                            enemy.hp = 0;
                        }
                    }
                    game.player.hp = game.player.max_hp;
                    game.player.shield = game.player.shield_cap;
                    game.update(1.0 / 30.0, InputState::default());
                    guard += 1;
                }
                game.chapter_t = 0.0;
                // 出场动画走一段，但别让 boss 把玩家打死，截图里要有人站着。
                for _ in 0..26 {
                    game.update(1.0 / 30.0, InputState::default());
                    game.player.hp = game.player.max_hp;
                }
                // 把镜头挪到守门人身上：它落在房间偏右，默认相机看不到。
                let keeper_x = game
                    .enemies
                    .iter()
                    .find(|enemy| enemy.is_boss())
                    .map(|enemy| enemy.rect.x + enemy.rect.w * 0.5)
                    .unwrap_or(WORLD_W * 0.66);
                game.player.rect.x = keeper_x - 170.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.facing = 1.0;
                game.camera_x = (keeper_x - SCREEN_W as f32 * 0.5)
                    .clamp(0.0, WORLD_W - SCREEN_W as f32);
            }
            "ending" | "ending_open" => {
                // 终章三选一。`ending_open` 把档案补满并换成缄默，验证隐藏
                // 结局从灰变亮的那张卡。
                game.start_run();
                game.enemies.clear();
                game.bullets.clear();
                let open = scene == "ending_open";
                if open {
                    game.save.archives = (1u32 << NODE_COUNT) - 1;
                    game.hero = 2;
                    game.save.unlocked = u32::MAX;
                } else {
                    game.save.archives = 0b011_0011;
                }
                game.ending_cursor = if open { 2 } else { 0 };
                game.scene = Scene::Ending;
            }
            "epilogue" => {
                // 结局正文：取「接管」，因为它的两句话最长，最容易撑破版面。
                game.start_run();
                game.enemies.clear();
                game.bullets.clear();
                game.ending_taken = game::ENDING_TAKE;
                game.epilogue_t = 2.4;
                game.scene = Scene::Epilogue;
            }
            "chapter" => {
                // 章节卡停在中段：第三章的站名、环境句与守门人同时上屏。
                game.start_run();
                game.enemies.clear();
                game.bullets.clear();
                game.pickups.clear();
                game.node_index = 3;
                game.node_kind = NodeKind::Combat;
                game.chapter_t = 1.9;
                game.scene = Scene::Combat;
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
            // Two stops along the doubled room, for checking that the camera
            // reveals real content and not an empty half-map.
            "mid" | "far" => {
                game.start_run();
                game.preview_room(0);
                game.player.rect.x = if scene == "mid" {
                    WORLD_W * 0.5
                } else {
                    WORLD_W - 120.0
                };
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.camera_x = (game.player.rect.x + game.player.rect.w * 0.5
                    - SCREEN_W as f32 * 0.5)
                    .clamp(0.0, WORLD_W - SCREEN_W as f32);
            }
            // seam<N>: room N with the camera parked across the middle, so the
            // mirrored far half and the connectors can be checked in one shot.
            other if other.starts_with("seam") => {
                let index: usize = other[4..].parse().unwrap_or(0);
                game.start_run();
                game.preview_room(index.min(ROOM_COUNT - 1));
                game.player.rect.x = WORLD_W * 0.5;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.camera_x = (WORLD_W - SCREEN_W as f32) * 0.5;
            }
            // r0 .. rNN: capture any room in the pool by index, for checking
            // the painted variants and their weather layers.
            other if other.starts_with('r')
                && other.len() > 1
                && other[1..].parse::<usize>().is_ok() =>
            {
                let index = other[1..].parse::<usize>().unwrap_or(0);
                game.start_run();
                game.preview_room(index);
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
                // Run the real emitter for a moment so the still shows the
                // weather particles and not just the painted backdrop.
                for _ in 0..48 {
                    game.weather.update(
                        0.05,
                        game.room_index,
                        &game.player.rect,
                        game.camera_x,
                        &mut game.particles,
                    );
                    game.particles.update(0.05, &game.platforms);
                }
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
                // A fat build: enough cards to push the HUD strip past its
                // seven visible pips and exercise the overflow count.
                for (i, kind) in BoonKind::ALL.iter().enumerate().take(10) {
                    game.boons[kind.index()] = 1 + (i % 3) as u32;
                }
                game.player.skill_cd = 5.4;
                game.player.dash_cd = 0.7;
                game.player.hp = 3;
                game.player.shield = 2;
            }
            "paused" => {
                // Pause panel: also checks the room/layout readout, so the
                // capture can walk the skeleton names against the atlas.
                game.start_run();
                let index: usize = args
                    .get(3)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(0);
                game.preview_room(index.min(ROOM_COUNT - 1));
                game.kills = 7;
                game.best_combo = 9;
                game.boons[BoonKind::Power.index()] = 3;
                game.boons[BoonKind::Tungsten.index()] = 4;
                game.boons[BoonKind::Rapid.index()] = 1;
                game.boons[BoonKind::SplitMatrix.index()] = 2;
                game.boons[BoonKind::ShieldMatrix.index()] = 3;
                game.coins = 21;
                game.scene = Scene::Paused;
            }
            "paused_gate" => {
                // 暂停面板里的路线板：第五格换成了守门节点，顺便验图标与配色。
                game.start_run();
                game.load_node(4);
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.enemies.clear();
                game.chapter_t = 0.0;
                game.kills = 26;
                game.best_combo = 12;
                game.coins = 31;
                game.boons[BoonKind::Power.index()] = 3;
                game.boons[BoonKind::Tungsten.index()] = 2;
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
                // Last fork (补给 vs 精英) in the core chamber.  Pinned to the
                // elite pair so the bounty rows are on the card.
                game.start_run();
                game.route[1] = NodeKind::Risk;
                game.route_chosen[1] = true;
                game.route_options[5] = [NodeKind::Elite, NodeKind::Vault];
                game.route[5] = NodeKind::Elite;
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
                // The boss spawns at 66% of the room, so the still has to hold
                // the camera there or the finale is photographed empty.
                game.camera_x = SCREEN_W as f32 * 0.82;
                game.player.rect.x = 590.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                if let Some(boss) = game.enemies.iter_mut().find(|enemy| enemy.is_boss()) {
                    boss.spawn_fx = 0.0;
                    boss.boss_timer = 0.30;
                    boss.fire_timer = 1.2;
                    boss.phase = 4.0;
                }
            }
            "bossbreak" | "bossrage" => {
                // The two halves of the roar: the frame it goes off, and the
                // body afterwards, which keeps the warm multiply for good.
                let roaring = scene == "bossbreak";
                game.start_run();
                game.boss = BossKind::Wraith;
                game.boss_variant = (3 * 47 + 3) % BOSS_VARIANT_COUNT;
                game.route_chosen[NODE_COUNT - 1] = true;
                game.route[NODE_COUNT - 1] = NodeKind::Boss;
                game.coins = 64;
                game.kills = 48;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Aegis.index()] = 1;
                game.load_node(NODE_COUNT - 1);
                game.camera_x = SCREEN_W as f32 * 0.82;
                game.player.rect.x = 590.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                if let Some(boss) = game.enemies.iter_mut().find(|enemy| enemy.is_boss()) {
                    boss.spawn_fx = 0.0;
                    boss.hp = boss.max_hp / 2;
                    boss.boss_broken = true;
                    boss.phase = 4.0;
                    if roaring {
                        boss.boss_break = BOSS_BREAK_TIME * 0.82;
                        boss.boss_timer = boss.boss_break;
                        boss.fire_timer = 1.0;
                    } else {
                        boss.boss_break = 0.0;
                        boss.boss_timer = 0.0;
                        boss.boss_pose = BOSS_POSE_TIME;
                    }
                }
                if roaring {
                    game.toast = format!("{} · 二阶段", game.boss_title());
                    game.toast_timer = 1.8;
                } else {
                    game.toast.clear();
                    game.toast_timer = 0.0;
                }
            }
            "bossomen" => {
                // 群鸦: the gauge names the omen, and the floor shows what the
                // word means - bodies that arrive on their own clock while the
                // script is busy doing something else.
                game.start_run();
                game.boss = BossKind::Crown;
                game.boss_omen = BossOmen::Swarm;
                game.boss_variant = (7 * 47 + 11) % BOSS_VARIANT_COUNT;
                game.route_chosen[NODE_COUNT - 1] = true;
                game.route[NODE_COUNT - 1] = NodeKind::Boss;
                game.coins = 40;
                game.kills = 51;
                game.boons[BoonKind::Power.index()] = 2;
                game.load_node(NODE_COUNT - 1);
                game.camera_x = SCREEN_W as f32 * 0.82;
                game.player.rect.x = 760.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                if let Some(boss) = game.enemies.iter_mut().find(|enemy| enemy.is_boss()) {
                    boss.spawn_fx = 0.0;
                    boss.hp = boss.max_hp * 2 / 3;
                    boss.fire_timer = 1.4;
                }
                for (kind, x) in [(EnemyKind::Maw, 700.0), (EnemyKind::Drone, 980.0)] {
                    let floor = if kind.is_flying() { 318.0 } else { 424.0 };
                    let mut add = Enemy::new(kind, x, floor);
                    add.spawn_fx = 0.0;
                    add.fire_timer = 1.3;
                    add.phase = 0.6;
                    game.enemies.push(add);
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
                game.boons[BoonKind::SplitMatrix.index()] = 2;
                // 钉死节点类型：这条路线是抽的，截图不能靠运气。
                game.route[1] = NodeKind::Boon;
                game.load_node(1);
                // 三张卡各演一种族进度：跨门槛、差一点、刚起步。
                game.boon_choices = vec![
                    BoonKind::Overcharge,
                    BoonKind::SplitMatrix,
                    BoonKind::PierceProtocol,
                ];
                game.boon_cursor = 0;
                game.toast.clear();
                game.toast_timer = 0.0;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "weaponroom" => {
                game.start_run();
                // 先改节点类型再进门：调两次 load_node 会把三选一抽两遍，
                // 截图上就会出现三把一样的枪。
                game.route[1] = game::NodeKind::Weapon;
                game.load_node(1);
                game.toast.clear();
                game.toast_timer = 0.0;
            }
            "shop" => {
                game.start_run();
                game.rooms_cleared = 1;
                game.coins = 26;
                game.coins_earned = 41;
                game.boons[BoonKind::Power.index()] = 1;
                game.route[3] = NodeKind::Shop;
                game.load_node(3);
                game.shop_cursor = 2;
                game.player.hp = 4;
                game.toast.clear();
                game.toast_timer = 0.0;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "elite" => {
                // Climax node: three affixed elites plus a short escort.  Loads
                // a real elite slot rather than the boss, so the still shows the
                // arrival toast and the marks as a player first meets them.
                game.start_run();
                game.rooms_cleared = 2;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Split.index()] = 1;
                game.coins = 34;
                for i in 0..NODE_COUNT {
                    game.route[i] = game::NodeKind::Combat;
                }
                game.route[3] = game::NodeKind::Elite;
                game.load_node(3);
                game.player.hp = 4;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "affix" => {
                // One elite per affix, side by side, for checking the tells and
                // the HUD names without waiting for a lucky wave roll.
                game.start_run();
                game.enemies.clear();
                let kinds = [
                    EnemyKind::Cleaner,
                    EnemyKind::Orb,
                    EnemyKind::Mage,
                    EnemyKind::Maw,
                ];
                for (i, affix) in game::EliteAffix::ALL.iter().enumerate() {
                    let mut enemy = Enemy::new(kinds[i], 90.0 + i as f32 * 150.0, 424.0);
                    enemy.make_elite(*affix);
                    enemy.spawn_fx = 0.0;
                    enemy.fire_timer = 9.0;
                    game.enemies.push(enemy);
                }
                game.player.rect.x = 330.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.toast.clear();
                game.toast_timer = 0.0;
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
            "fx" => {
                game.start_run();
                game.particles.clear();
                game.particles.preview_all();
            }
            _ => game.start_run(),
        }
        game.player.invuln = 0.0;
        // Weather needs a moment to fill the frame.  Without this the stills
        // show a clear night even in the rain rooms.
        if game.scene == Scene::Combat {
            let player_rect = game.player.rect;
            let camera_x = game.camera_x;
            for _ in 0..40 {
                game.weather
                    .update(0.05, game.room_index, &player_rect, camera_x, &mut game.particles);
                game.particles.update(0.05, &game.platforms);
            }
        }
        unsafe {
            for _ in 0..4 {
                raylib_sys::BeginDrawing();
                if scene.starts_with("anim") {
                    let offset = scene
                        .split_once(':')
                        .and_then(|(_, value)| value.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    draw_anim_preview(offset);
                } else if scene == "guns" {
                    draw_gun_board();
                } else if scene == "fx" {
                    draw_fx_board(&game);
                } else {
                    draw_current(&game);
                }
                raylib_sys::EndDrawing();
            }
            let file = CString::new(path).unwrap();
            raylib_sys::TakeScreenshot(file.as_ptr());
            raylib_sys::CloseWindow();
            if let Some(assets) = ASSETS.get() {
                assets.ui.unload();
            assets.ui_hud.unload();
                assets.ui_hud.unload();
                assets.sprites.unload();
                assets.backgrounds.unload();
            }
        }
        return;
    }

    let mut input = Input::default();
    let started = Instant::now();
    let mut last = started;
    // 0 forces the first frame to apply whatever the save file asks for.
    let mut applied_fps = 0u32;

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

        if game.save.fps != applied_fps {
            applied_fps = game.save.fps;
            unsafe { raylib_sys::SetTargetFPS(applied_fps.clamp(30, 240) as i32) };
        }

        unsafe {
            raylib_sys::BeginDrawing();
            draw_current(&game);
            raylib_sys::EndDrawing();
        }
    }

    unsafe {
        raylib_sys::CloseWindow();
        if let Some(assets) = ASSETS.get() {
            assets.ui.unload();
            assets.ui_hud.unload();
            assets.sprites.unload();
            assets.backgrounds.unload();
        }
    }
}
