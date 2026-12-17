mod actor_frames;
mod audio;
mod backgrounds;
mod boss_frames;
mod bullets;
mod dungeon;
mod elements;
mod game;
mod loadout;
mod paint;
mod palette;
mod pets;
mod particles;
mod platforms;
mod portals;
mod save;
mod screens;
mod sprites;
mod talents;
mod ui;
mod ui_atlas;
mod ui_hud_atlas;
mod vendor_frames;
mod view;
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
use loadout::{Rarity, Roll};
use platforms::Material;
use raylib_sys::{
    Color,
    Vector2 as Vec2,
};
use crate::paint::{
    ellipse as DrawEllipse,
};
use sprites::SpriteBank;
use std::ffi::{c_int, CString};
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
    /// 整屏的扫描线，开局烘一次。见 `bake_scanlines`。
    scanlines: raylib_sys::Texture2D,
}

// GPU handles are only touched from the main/raylib thread. Keeping the
// container Sync lets the asset bundle live in a OnceLock without static mut.
unsafe impl Send for Assets {}
unsafe impl Sync for Assets {}

static ASSETS: OnceLock<Assets> = OnceLock::new();

/// 关窗前统一释放。三个出口（正常退出、基准、截图）共用这一份——之前
/// 这几处各写一遍，其中两处把 `ui_hud` 释放了两次、`ui` 一次都没释放。
unsafe fn unload_assets() {
    if let Some(assets) = ASSETS.get() {
        assets.ui.unload();
        assets.ui_hud.unload();
        assets.sprites.unload();
        assets.backgrounds.unload();
        raylib_sys::UnloadTexture(assets.scanlines);
    }
}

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
    paint::rect_f(x, y, w, h, c);
}

pub(crate) unsafe fn outline_rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    paint::rectangle_lines(x as c_int, y as c_int, w as c_int, h as c_int, c);
}

pub(crate) unsafe fn fill_circle(x: f32, y: f32, radius: f32, c: Color) {
    paint::circle_f(x, y, radius, c);
}

pub(crate) unsafe fn line(x1: f32, y1: f32, x2: f32, y2: f32, c: Color) {
    paint::line_ex(
        Vec2 { x: x1, y: y1 },
        Vec2 { x: x2, y: y2 },
        1.0,
        c,
    );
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
    paint::rectangle_gradient_v(0, 0, SCREEN_W as c_int, 92, dark, clear);
    paint::rectangle_gradient_v(
        0,
        SCREEN_H as c_int - 92,
        SCREEN_W as c_int,
        92,
        clear,
        dark,
    );
    paint::rectangle_gradient_h(0, 0, 104, SCREEN_H as c_int, dark, clear);
    paint::rectangle_gradient_h(
        SCREEN_W as c_int - 104,
        0,
        104,
        SCREEN_H as c_int,
        clear,
        dark,
    );
}

/// 扫描线是每 4 行一条的 1 px 黑线，整屏下来 120 条。以前每帧都画 120 个
/// 矩形——一帧两千次提交里它独占一百多次，而这一层从头到尾没变过。开局把
/// 它烘成一张 640×480 的贴图，整帧只剩一次贴图绘制，画面逐像素不变。
///
/// 四边那 4 个暗角矩形没有一起烘：它们压在扫描线之上，烘焙时无法重现
/// "先叠线再叠边框" 的两次混合，留着现画更忠实，反正只有 4 次。
unsafe fn bake_scanlines() -> raylib_sys::Texture2D {
    let blank = Color {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    let mut image = raylib_sys::GenImageColor(SCREEN_W, SCREEN_H, blank);
    for y in (0..SCREEN_H).step_by(4) {
        raylib_sys::ImageDrawRectangle(&mut image, 0, y, SCREEN_W, 1, SCANLINE);
    }
    let texture = raylib_sys::LoadTextureFromImage(image);
    raylib_sys::SetTextureFilter(
        texture,
        raylib_sys::TextureFilter::TEXTURE_FILTER_POINT as c_int,
    );
    raylib_sys::UnloadImage(image);
    texture
}

pub(crate) unsafe fn draw_screen_fx() {
    let scanlines = assets().scanlines;
    paint::texture_pro(
        scanlines,
        raylib_sys::Rectangle {
            x: 0.0,
            y: 0.0,
            width: SCREEN_W as f32,
            height: SCREEN_H as f32,
        },
        raylib_sys::Rectangle {
            x: 0.0,
            y: 0.0,
            width: SCREEN_W as f32,
            height: SCREEN_H as f32,
        },
        Vec2 { x: 0.0, y: 0.0 },
        0.0,
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    );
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
    let sw = 58.0;
    if south {
        draw_shaft(sx, 398.0, true, game.gate_open, accent, game.time);
    }
    if north {
        draw_shaft(sx, 210.0, false, game.gate_open, accent, game.time);
    }
    // 竖井的提示写在井口旁边，不走底部那条横幅：横幅压在井上，玩家反而
    // 看不见自己要走的路。没开、没走到、走到了，三种状态共用这一条。
    if south || north {
        let door = if south { crate::dungeon::DOOR_S } else { crate::dungeon::DOOR_N };
        let label = if !game.gate_open {
            "竖井 · 封锁"
        } else if game.door_near() == Some(door) {
            if south { "按 R1 下行" } else { "按 R1 上行" }
        } else if south {
            "竖井 · 向下"
        } else {
            "竖井 · 向上"
        };
        let color = if game.gate_open { YELLOW } else { tint(MUTED, 220) };
        let cx = sx + sw * 0.5;
        let y = if south { 356.0 } else { 236.0 };
        widgets::slab(cx - 52.0, y, 104.0, 20.0, tint(PANEL, 235));
        widgets::outline_slab(cx - 52.0, y, 104.0, 20.0, tint(accent, 190));
        text_centered(label, cx, (y + 4.0) as i32, 12, color);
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
    // 关着的井口也要读得出来：再暗下去，玩家会以为这一层没有竖井，
    // 而不是以为它锁着。
    let c = if open {
        accent
    } else {
        tint(accent, 165)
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
            tint(c, if open { (30 + k * 26) as u8 } else { (44 + k * 30) as u8 }),
        );
    }
    if !open {
        // 封锁：两道横闩压在井口上，一眼看得出"能走但还没开"。
        fill_rect(cx - w * 0.5 + 8.0, y - 6.0, w - 16.0, 2.0, c);
        fill_rect(cx - w * 0.5 + 12.0, y + 3.0, w - 24.0, 2.0, tint(c, 210));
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
        NodeKind::Weapon => Color { r: 0x9a, g: 0xe0, b: 0xff, a: 255 },
        NodeKind::Reward => YELLOW,
        NodeKind::Trial => Color { r: 0xff, g: 0x6a, b: 0xc8, a: 255 },
        NodeKind::Event => Color { r: 0xc8, g: 0xa8, b: 0xff, a: 255 },
        NodeKind::Curse => Color { r: 0xff, g: 0x50, b: 0x70, a: 255 },
        NodeKind::Vault => Color { r: 0xff, g: 0xd8, b: 0x80, a: 255 },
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

/// Companion strip: the left column under 增幅.  Eggs are shown as dim slots
/// waiting to hatch, pets as coloured cells with their remaining health.
/// Only drawn while something rides along, so an empty run keeps its clean HUD.
unsafe fn pet_strip(game: &Game) {
    if game.pets.is_empty() && game.eggs.is_empty() {
        return;
    }
    let (x, y, w, h) = (8.0, 78.0, HUD_W, 24.0);
    widgets::plate(x, y, w, h, YELLOW, 235);
    text("伙伴", (x + 9.0) as i32, (y + 5.0) as i32, HUD_TEXT, tint(MUTED, 235));
    fill_rect(x + 48.0, y + 5.0, 1.0, h - 10.0, tint(GRID, 220));
    let mut slot = x + 56.0;
    for pet in &game.pets {
        let (r, g, b) = pet.kind.color();
        let color = Color { r, g, b, a: 255 };
        fill_rect(slot, y + 5.0, 15.0, 14.0, tint(DARK, 245));
        // Health as a low bar, level as a bright top line.
        let frac = (pet.hp.max(0) as f32 / pet.max_hp.max(1) as f32).min(1.0);
        fill_rect(slot + 1.0, y + 18.0 - 9.0 * frac, 13.0, 9.0 * frac, tint(color, 225));
        let top_a = if pet.evolved() { 235 } else { 70 };
        fill_rect(slot + 1.0, y + 5.0, 13.0, 2.0, tint(color, top_a));
        outline_rect(slot, y + 5.0, 15.0, 14.0, tint(color, 130));
        slot += 18.0;
    }
    for egg in &game.eggs {
        let (r, g, b) = egg.kind.color();
        fill_rect(slot, y + 9.0, 9.0, 9.0, tint(DARK, 245));
        outline_rect(slot, y + 9.0, 9.0, 9.0, Color { r, g, b, a: 120 });
        // Progress toward the next hatch as a thin bottom line.
        let ready = crate::pets::Egg::hatch_chance(egg.misses);
        fill_rect(slot + 1.0, y + 17.0, 7.0 * ready, 1.0, Color { r, g, b, a: 200 });
        slot += 12.0;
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

    // 血条上的字是玩家唯一能确认"打的到底是哪一位"的地方：写区主名，
    // 不是身体代号——七层的身体可能重复，名字不会。
    let name = format!("区主 · {}", game.boss_title());
    text(&name, (x + 9.0) as i32, (y + 4.0) as i32, HUD_TEXT, phase);
    let name_w = text_width(&name, HUD_TEXT);
    let mut cursor = x + 13.0 + name_w;
    if enemy.boss_broken {
        text("二阶段", cursor as i32, (y + 4.0) as i32, HUD_TEXT, tint(ORANGE, 240));
        cursor += text_width("二阶段", HUD_TEXT) + 8.0;
    }
    // 区主的抗性就跟在名字后面：这一战该换哪把枪，进门那一刻就该知道，
    // 而不是打完一轮才发现伤害不对。
    let affinity = game.room_affinity();
    let weak = format!("弱{}", affinity.weak.label());
    let ward = format!("抗{}", affinity.ward.label());
    let (wr, wg, wb) = affinity.weak.color();
    text(
        &weak,
        cursor as i32,
        (y + 4.0) as i32,
        HUD_TEXT,
        Color { r: wr, g: wg, b: wb, a: 255 },
    );
    cursor += text_width(&weak, HUD_TEXT) + 6.0;
    let (rr, rg, rb) = affinity.ward.color();
    text(
        &ward,
        cursor as i32,
        (y + 4.0) as i32,
        HUD_TEXT,
        tint(Color { r: rr, g: rg, b: rb, a: 255 }, 200),
    );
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
            NodeKind::Boss => (
                // 名字和血条已经在同一屏上了，这里只报"这一房是什么"，
                // 省下来的宽度正好让这行不再贴边。
                if remaining == 0 {
                    "首领战 · 已清".to_string()
                } else {
                    format!("首领战 · 剩 {remaining}")
                },
                if remaining == 0 { GREEN } else { BOSS },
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
    let done = total - game.map.remaining().min(total);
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
    pet_strip(game);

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

    // 武器：名字按稀有度上色，地上那把枪的光环也是同一个颜色，两处一眼能
    // 对上；伤害右对齐。名字只写型号 + 稀有度，不写"过载·"前缀——14 像素的
    // HUD 字宽放不下 11 个字，硬塞会把伤害数挤出格子。
    let wx = hud_x(2) + 8.0;
    sprites::draw_item_icon(&assets().sprites, game.gun.kind, wx, 435.0, 16.0);
    let (ar, ag, ab) = game.gun.rarity_color();
    // 名字一次画完，不拼接两段：10 px 字宽下用 text_width 去接元素标签会
    // 低估中文宽度，两段叠在一起会读成"弧伤害"。装药换成"·灼热"写进名字
    // 里，稀有度继续由颜色交代；颜色本身另有一枚角标钉在图标上。
    let element = game.gun.element();
    let gun_name = match element {
        Some((element, _)) => format!("{}·{}", game.gun.kind.label(), element.label()),
        None => format!("{} {}", game.gun.kind.label(), game.gun.rarity.label()),
    };
    text(
        &gun_name,
        (wx + 26.0) as i32,
        437,
        HUD_TEXT,
        Color { r: ar, g: ag, b: ab, a: 255 },
    );
    if let Some((element, _)) = element {
        let (er, eg, eb) = element.color();
        fill_rect(
            wx + 12.0,
            447.0,
            5.0,
            5.0,
            Color { r: er, g: eg, b: eb, a: 255 },
        );
    }
    widgets::text_right(
        &format!("伤害 {}", game.shot_base()),
        wx + HUD_W - 14.0,
        437.0,
        HUD_TEXT,
        tint(TEXT, 235),
    );
    widgets::key_hint(wx, 456.0, "B", "射击", HUD_TEXT, tint(CYAN, 215));
    widgets::key_hint(wx + 60.0, 456.0, "A", "跳跃", HUD_TEXT, tint(CYAN, 215));
    // 拾取与进出门改成 R1 以后，键位得在 HUD 上写一次，否则没人猜得到。
    widgets::key_hint(wx + 118.0, 456.0, "R1", "拾取", HUD_TEXT, tint(CYAN, 215));

    if game.gate_open {
        let cell = game.map.at(game.cell);
        let widens = |door: u8| cell.map(|c| c.has(door)).unwrap_or(false);
        if let Some(door) = game.door_near() {
            // 上下门自己带提示，横幅只管左右两个口。
            if door != dungeon::DOOR_S && door != dungeon::DOOR_N {
                let label = if game.node_kind == NodeKind::Boss {
                    "按 R1 下行"
                } else {
                    "按 R1 进入下一间"
                };
                widgets::banner(320.0, 396.0, label, YELLOW);
            }
        } else {
            // 门开着但人还没走到：只指方向，不喊话。
            // 上下门已经在井口旁写着自己的状态，这里只指左右两边。
            let hint = if game.node_kind == NodeKind::Boss || widens(dungeon::DOOR_E) {
                "下一间在右侧 >"
            } else if widens(dungeon::DOOR_W) {
                "< 下一间在左侧"
            } else {
                ""
            };
            if !hint.is_empty() {
                widgets::banner(320.0, 396.0, hint, tint(CYAN, 220));
            }
        }
    } else if game.node_kind == NodeKind::Boss
        && !game.boss_line().is_empty()
        && game.boss_line_visible()
    {
        // 区主还没倒下，门还锁着：屏幕下沿挂一句它进门时说的话。台词
        // 全程在场，玩家打到一半抬头还能知道自己面对着谁。
        widgets::banner(320.0, 396.0, game.boss_line(), tint(BOSS, 235));
    }
    // A gun on the floor is taken with a press, so it needs the same prompt a
    // door gets.  The exit keeps the lower slot when both are in reach.
    let standing_on = game
        .near_pickup
        .and_then(|i| game.pickups.get(i))
        .map(|p| p.roll);
    if let Some(roll) = standing_on {
        let at_gate = game.door_near().is_some();
        if !at_gate {
            // The prompt wears the rarity colour, the same one the ring on the
            // floor uses, so the banner and the gun are obviously the same gun.
            let (r, g, b) = roll.rarity_color();
            widgets::banner(
                320.0,
                368.0,
                &format!("按 R1 拾取 · {}", roll.name()),
                Color { r, g, b, a: 255 },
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
            let mut enemy = Enemy::new(kind, x + slot as f32 * 64.0, foot, slot % crate::game::THEME_COUNT);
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
            element: elements::Element::None,
            potency: 0,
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
    paint::flush();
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
    // 宠物和蛋跟在玩家身后，画在玩家之后、子弹之前：挡弹时它们盖住来弹，
    // 读起来就是「伙伴替我挡了一下」。
    let (ppx, ppy) = (
        game.player.rect.x + game.player.rect.w * 0.5,
        game.player.rect.y + game.player.rect.h * 0.5,
    );
    for (i, egg) in game.eggs.iter().enumerate() {
        let r = crate::pets::egg_rect(egg, ppx, ppy, game.player.facing, i, game.time);
        sprites::draw_egg(&assets().sprites, egg, r);
    }
    for pet in &game.pets {
        let r = pet.follow_rect(ppx, ppy, game.player.facing, game.time);
        sprites::draw_pet(&assets().sprites, pet, r);
    }
    // 房间有 1280 px 宽，视口只有 640：一场打下来接近一半的子弹在镜头外。
    // 每颗子弹六七个图元，剔掉屏外的省的是实打实的提交次数。留 32 px 余量，
    // 正好盖住最长的拖尾（30 px）和命中抖动。
    let left = game.camera_x - 32.0;
    let right = game.camera_x + SCREEN_W as f32 + 32.0;
    for bullet in &game.bullets {
        if bullet.x < left || bullet.x > right {
            continue;
        }
        draw_bullet(bullet, game.time);
    }
    game.particles.draw_layer(LAYER_FRONT);
    paint::flush();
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
    // 每一层都有人守着，所以每一章都写「区主」：卡片上写下的字，玩家
    // 会当成承诺，最后一间房里站的就是这一个人。
    let keeper = format!("区主 · {}", chapter.keeper);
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
            paint::poly(c, 3, 11.0, 90.0, color);
            paint::poly(c, 3, 5.0, 90.0, tint(DARK, 210));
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
            paint::triangle(
                Vec2 { x: cx + 15.0, y: cy - 1.0 },
                Vec2 { x: cx + 5.0, y: cy - 7.0 },
                Vec2 { x: cx + 5.0, y: cy + 7.0 },
                color,
            );
            fill_rect(cx - 2.0, cy - 10.0, 2.0, 20.0, tint(color, 120));
        }
        BoonFamily::Crit => {
            paint::ring(c, 8.0, 10.0, 0.0, 360.0, 20, color);
            fill_rect(cx - 1.0, cy - 14.0, 2.0, 6.0, color);
            fill_rect(cx - 1.0, cy + 8.0, 2.0, 6.0, color);
            fill_rect(cx - 14.0, cy - 1.0, 6.0, 2.0, color);
            fill_rect(cx + 8.0, cy - 1.0, 6.0, 2.0, color);
            fill_circle(cx, cy, 2.0, color);
        }
        BoonFamily::Leech => {
            paint::ring(c, 7.0, 9.5, 30.0, 330.0, 22, color);
            paint::poly(
                Vec2 { x: cx, y: cy - 12.0 },
                3,
                5.0,
                90.0,
                color,
            );
            fill_circle(cx, cy, 2.0, color);
        }
        BoonFamily::Aegis => {
            paint::poly(c, 6, 11.0, 90.0, color);
            paint::poly(c, 6, 6.5, 90.0, tint(DARK, 210));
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
    widgets::masthead(px, 55.0, pw, "武器房", "三把改装枪，选一把替换手里的", CYAN);

    // 172 px 是三条"两字词缀 + 数值"还能一行放下的上限；再窄就得把
    // 词缀缩成缩写，那反而读不懂。
    let gap = 10.0;
    let cw = 170.0;
    let row_w = 3.0 * cw + 2.0 * gap;
    let first_x = 320.0 - row_w / 2.0;
    let card_y = 130.0;
    let card_h = 238.0;

    for (index, roll) in game.weapon_choices.iter().enumerate() {
        let selected = index == game.weapon_cursor;
        let x = first_x + index as f32 * (cw + gap);
        // 稀有度 owns the frame; the model keeps its own accent on the icon.
        // Same language as the ring on the floor, so a card and a pickup read
        // as one object.
        let (r, g, b) = roll.rarity_color();
        let color = Color { r, g, b, a: 255 };
        let (ir, ig, ib) = roll.accent();
        let icon_color = Color {
            r: ir,
            g: ig,
            b: ib,
            a: 255,
        };

        widgets::card(x, card_y, cw, card_h, color, selected);
        text(
            roll.rarity.label(),
            (x + 12.0) as i32,
            (card_y + 10.0) as i32,
            12,
            color,
        );
        // 右上角报装药，并在这一层用得上/用不上时直接写"克制/被抗"。
        // 卡上的绿灰比较只讲伤害，元素这一层讲的是"打不打得动"。
        if let Some((element, _)) = roll.element() {
            let (er, eg, eb) = element.color();
            let ecolor = Color { r: er, g: eg, b: eb, a: 255 };
            let tag = game.room_affinity().tag(element);
            if tag.is_empty() {
                widgets::text_right(element.label(), x + cw - 12.0, card_y + 10.0, 12, ecolor);
            } else {
                let tag_color = if tag == "克制" { GREEN } else { tint(MUTED, 210) };
                widgets::text_right(tag, x + cw - 12.0, card_y + 10.0, 12, tag_color);
                let tw = text_width(tag, 12);
                widgets::text_right(
                    element.label(),
                    x + cw - 12.0 - tw - 4.0,
                    card_y + 10.0,
                    12,
                    ecolor,
                );
            }
        }

        fill_circle(x + cw * 0.5, card_y + 52.0, 30.0, tint(icon_color, 30));
        sprites::draw_item_icon(
            &assets().sprites,
            roll.kind,
            x + cw * 0.5 - 22.0,
            card_y + 30.0,
            44.0,
        );
        text_centered(&roll.name(), x + cw * 0.5, (card_y + 86.0) as i32, 12, color);
        fill_rect(x + 18.0, card_y + 104.0, cw - 36.0, 1.0, tint(GRID, 200));

        // 两行参数直接和手里的枪比：比现在强就是绿的，弱就压暗。数字已经把
        // 词缀算进去了，所以"换不换"看的就是这一行。
        let dmg = game.roll_damage(roll);
        let rate = game.roll_rate(roll);
        let cur_dmg = game.shot_base();
        let cur_rate = game.roll_rate(&game.gun);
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

        // 词缀逐条列出来，最多三条；制式枪留一句"出厂没改"，免得那块空白
        // 被当成画错的留白。
        let mut wrote_any = false;
        for slot in 0..loadout::MAX_AFFIX {
            if let Some(affix) = roll.affix(slot) {
                // 空槽是 `EMPTY_AFFIX`（过载核心 / 0）：别把它当一条真的
                // 改装写在卡上。
                if affix.value == 0 {
                    continue;
                }
                wrote_any = true;
                text_centered(
                    &affix.kind.detail(affix.value),
                    x + cw * 0.5,
                    (card_y + 158.0 + slot as f32 * 16.0) as i32,
                    12,
                    tint(color, 225),
                );
            }
        }
        if !wrote_any {
            text_centered(
                "出厂未改装",
                x + cw * 0.5,
                (card_y + 158.0) as i32,
                12,
                tint(MUTED, 185),
            );
        }

        if selected {
            fill_rect(x + 18.0, card_y + 202.0, cw - 36.0, 1.0, tint(color, 80));
            text_centered("A 换装", x + cw * 0.5, (card_y + 212.0) as i32, 12, YELLOW);
        }
    }

    // 参照物：现在手里那把。卡片上的绿/灰就是相对它算的。
    let cur_dmg = game.shot_base();
    let cur_rate = game.roll_rate(&game.gun);
    text(
        &format!(
            "现用 {} · 伤害 {} · 射速 {}",
            game.gun.name(),
            cur_dmg,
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
            paint::poly(c, 6, 9.0, 90.0, color);
            paint::poly(c, 6, 5.0, 90.0, tint(DARK, 220));
        }
        game::ShopItem::Power => {
            fill_rect(cx - 1.5, cy - 8.0, 3.0, 13.0, color);
            paint::triangle(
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
        game::ShopItem::Reforge => {
            // 螺丝刀：粗柄、细杆、斜刃。28 px 里比扳手更好认，也不会和
            // 上方的六角护盾撞形。
            paint::line_ex(
                Vec2 { x: cx - 9.0, y: cy + 9.0 },
                Vec2 { x: cx - 5.0, y: cy + 5.0 },
                5.0,
                color,
            );
            paint::line_ex(
                Vec2 { x: cx - 5.0, y: cy + 5.0 },
                Vec2 { x: cx + 3.0, y: cy - 3.0 },
                2.5,
                color,
            );
            paint::triangle(
                Vec2 { x: cx + 7.0, y: cy - 7.0 },
                Vec2 { x: cx + 2.0, y: cy - 2.0 },
                Vec2 { x: cx + 2.0, y: cy - 6.0 },
                color,
            );
            paint::triangle(
                Vec2 { x: cx + 7.0, y: cy - 7.0 },
                Vec2 { x: cx + 2.0, y: cy - 2.0 },
                Vec2 { x: cx + 6.0, y: cy - 2.0 },
                color,
            );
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

    // Five rows now, so the shelf runs tighter than it used to: 42 px keeps
    // the exit button inside the plate.
    let row_h = 42.0;
    let row_gap = 5.0;
    let top = 130.0;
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
        fill_rect(left + 12.0, y + 7.0, 28.0, 28.0, tint(DARK, 205));
        outline_rect(left + 12.0, y + 7.0, 28.0, 28.0, tint(accent, 140));
        shop_icon(left + 26.0, y + 21.0, entry.item, accent);

        text(
            entry.item.label(),
            (left + 50.0) as i32,
            (y + 5.0) as i32,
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
            (y + 23.0) as i32,
            12,
            tint(MUTED, 200),
        );

        if entry.sold {
            widgets::text_right("已售出", left + rw - 14.0, y + 13.0, 12, tint(MUTED, 175));
        } else {
            let price = format!("{} 币", entry.item.price());
            widgets::text_right(
                &price,
                left + rw - 14.0,
                y + 14.0,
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

    text_centered("↑/↓ 选择    A 购买    B 离开", 320.0, 418, 12, tint(MUTED, 225));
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
            paint::poly(c, 4, 8.0, 45.0, color);
            paint::poly(c, 4, 4.0, 45.0, tint(DARK, 235));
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
            paint::poly(c, 4, 9.0, 0.0, color);
            paint::poly(c, 4, 4.0, 0.0, tint(DARK, 235));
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
    paint::poly(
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
    // 348 高、中心仍在 240：九行读数、八族格子、三行提示之间才各有 16 px
    // 的呼吸，336 高的时候最后两行是贴在一起的。
    let (px, py, pw, ph) = (148.0, 66.0, 344.0, 348.0);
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
        // 章节在这一局里是"我在哪"，比粒子档位更该占这行；深度接在后面，
        // 因为"第几章"和"下到多深"是同一句话。
        ("章节", format!("{} · {}", game.chapter_line(), game.depth_name())),
        (
            "房间",
            format!(
                "{}·{} · {}",
                game.room_name(),
                game.room_layout(),
                game.room_affix().label()
            ),
        ),
        (
            "波次",
            if game.node_kind.is_combat() {
                format!("{}/{}", game.wave, game.wave_total)
            } else {
                "—".to_string()
            },
        ),
        // 弹药：手里这把的装药 + 本层的弱点与抗性。 元素是这一轮唯一的
        // "换枪就能变强"的开关，暂停页得把它写清楚。
        (
            "弹药",
            format!(
                "{} · {}",
                game.gun
                    .element()
                    .map(|(element, _)| element.label())
                    .unwrap_or("无装药"),
                game.room_affinity().note()
            ),
        ),
        ("击杀", game.kills.to_string()),
        ("最高连击", format!("×{}", game.best_combo)),
        ("数据币", game.coins.to_string()),
    ];
    let lx = px + 22.0;
    let lw = pw - 44.0;
    for (i, (label, value)) in rows.iter().enumerate() {
        widgets::stat_row(lx, py + 74.0 + i as f32 * 18.0, lw, label, value, TEXT);
    }
    // Whose run this is, in that character's own colour.  The board is where a
    // run gets judged, so it should name the build behind it.
    let spec = game.hero_spec();
    let (hr, hg, hb) = spec.accent;
    let hero_color = Color { r: hr, g: hg, b: hb, a: 255 };
    widgets::stat_row(
        lx,
        py + 74.0 + rows.len() as f32 * 18.0,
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
    // 九行读数 + 八族格子 + 三行按键提示要在一个 344×336 的面板里排下：
    // 行距 18、格子 316、提示 344 是这套尺寸下的唯一解。
    let gy = py + 244.0;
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

    let hint_y = py + ph - 64.0;
    text_centered("按 ST 继续", 320.0, hint_y as i32, 12, YELLOW);
    text_centered("Y / F 切换粒子密度", 320.0, (hint_y + 18.0) as i32, 12, tint(CYAN, 220));
    text_centered("关闭窗口返回启动器", 320.0, (hint_y + 36.0) as i32, 12, tint(MUTED, 210));
}

fn read_input(input: &mut Input, time: f64) -> InputState {
    let frame = input.read(time, false);
    let held = |button: Button| frame.mapped.down(button);
    let pressed = |button: Button| frame.presses[button as usize];
    // 左摇杆已经出过死区，直接用；键盘和十字键那条路不受影响。
    let stick = frame.mapped.sticks[0];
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
        // 拾枪与进出门走 R1：A 已经拿去跳了，两个动作同键会在门口按一下
        // 就先起跳。键盘的 E 直接读一次按键，和 F 键同一个道理——桌面端
        // 拿不到手柄那套「按下」边沿，只有按住状态。
        interact: pressed(Button::R1)
            || unsafe { raylib_sys::IsKeyPressed(raylib_sys::KeyboardKey::KEY_E as i32) },
        stick,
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
        Scene::Ending => draw_ending(game),
        Scene::Epilogue => draw_epilogue(game),
        Scene::Settlement => draw_settlement(game),
        Scene::Paused => draw_paused(game),
    }
    draw_ui_fx(game);
    paint::flush();
}

/// A late-run loadout: high rate of fire plus every stacking boon maxed, so
/// the bench measures the busiest frame the game can actually produce.
fn arm_fight(game: &mut Game) {
    game.start_run();
    game.gun = Roll::stock(WeaponKind::Storm);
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
        let mut enemy = Enemy::new(kind, x, floor, live % crate::game::THEME_COUNT);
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
        // 掌机按显示器的原生尺寸开窗口：R36S 是 640×480，R36MAX2 是
        // 1024×768，同一个包靠 view 层把 640×480 的画布铺进去。不能写死
        // 640×480，否则大屏上只画左上角一块。
        // 桌面仍从 640×480 起步并允许拖动；截图和基准测试借此拿到可复现
        // 的原始像素，进入游戏后再由存档里的显示方式决定窗口尺寸。
        if view::HANDHELD {
            raylib_sys::InitWindow(0, 0, title.as_ptr());
        } else {
            raylib_sys::SetConfigFlags(
                raylib_sys::ConfigFlags::FLAG_WINDOW_RESIZABLE as std::ffi::c_uint,
            );
            raylib_sys::InitWindow(SCREEN_W, SCREEN_H, title.as_ptr());
            raylib_sys::SetWindowMinSize(320, 240);
        }
        raylib_sys::SetTargetFPS(60);
        let _ = ASSETS.set(Assets {
            ui: UiFont::load(),
            ui_hud: UiFont::load_hud(),
            sprites: SpriteBank::load(),
            backgrounds: backgrounds::BackgroundBank::load(),
            scanlines: bake_scanlines(),
        });
    }
    // 截图和基准测试要的是可复现的 640×480 原始像素，所以窗口尺寸只在
    // 真正进入游戏后由存档里的显示方式决定。
    let mut view = unsafe { view::View::new(false) };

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
    if args.first().map(String::as_str) == Some("--dump-audio") {
        let dir = args.get(1).map(String::as_str).unwrap_or("audio");
        audio::dump(dir);
        return;
    }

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
            unload_assets();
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
                // station [seconds] [greet] [stall]: 停在某一家柜台前，镜头
                // 停在对应位置；不带就是营地入口的地图摊。
                if let Some(stall) = args.get(5).and_then(|v| v.parse::<usize>().ok()) {
                    let i = stall.min(game::HUB_STATIONS.len() - 1);
                    game.hub_x = crate::game::hub_stall_spot(i);
                    game.hub_vx = 0.0;
                    game.hub_near = Some(i);
                    game.hub_focus = i;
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
                if scene == "hubtalents" {
                    // A board that has been walked a few layers, so the shop
                    // still reads as something in progress instead of a list
                    // of everything you cannot afford yet.
                    let mut picks = vec![255u8; talents::BRANCHES * talents::LAYERS];
                    for layer in 0..7 {
                        picks[layer] = 2;
                    }
                    for layer in 0..4 {
                        picks[talents::LAYERS + layer] = 0;
                    }
                    for layer in 0..2 {
                        picks[talents::LAYERS * 3 + layer] = 1;
                    }
                    game.save.talents = picks;
                    game.save.echoes = 412;
                    game.refresh_player();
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
                // 面板后面是站在那家柜台前的主角与滚到那一家的镜头。
                game.hub_x = crate::game::hub_stall_spot(game.hub_focus);
                game.hub_vx = 0.0;
                game.hub_near = Some(game.hub_focus);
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
                game.gun = Roll::stock(WeaponKind::Rail);
                game.toast = "房间已清空".into();
                game.toast_timer = 2.0;
            }
            "pets" => {
                // A full companion row plus a waiting egg, so the sprite art,
                // level pips, evolution rings and the HUD strip can be
                // checked in one frame.
                game.start_run();
                for enemy in &mut game.enemies {
                    enemy.hp = 0;
                }
                game.pets.clear();
                for (i, kind) in crate::pets::PetKind::ALL.iter().enumerate() {
                    let mut pet = crate::pets::Pet::new(*kind, i);
                    if i < 2 {
                        pet.set_level(3);
                    } else {
                        pet.set_level(2);
                    }
                    game.pets.push(pet);
                }
                game.pet_xp = 30;
                game.eggs.push(crate::pets::Egg::new(crate::pets::PetKind::Spark));
                game.player.rect.x = 320.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.facing = 1.0;
                game.toast = "宠物小队".into();
                game.toast_timer = 3.0;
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
                    element: elements::Element::None,
                    potency: 0,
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
                        element: elements::Element::None,
                        potency: 0,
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
                game.pickups.push(game::Pickup::new(
                    Roll::stock(WeaponKind::Pulse),
                    414.0,
                    398.0,
                ));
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
                // A 稀有 roll so the capture also proves the rarity ring and
                // the coloured prompt, not just the plain halo.
                let mut roll = Roll::stock(WeaponKind::Pulse);
                roll.rarity = Rarity::Rare;
                roll.count = 2;
                roll.affixes = [
                    loadout::AffixRoll { kind: loadout::Affix::Overcharge, value: 18 },
                    loadout::AffixRoll { kind: loadout::Affix::Servo, value: 9 },
                    loadout::EMPTY_AFFIX,
                ];
                game.pickups.push(game::Pickup::new(
                    roll,
                    cx + 18.0,
                    424.0 - 34.0,
                ));
                // The HUD shows a 原型 roll so the capture also proves the
                // longest name the weapon cell has to hold.
                let mut held = roll;
                held.rarity = Rarity::Prototype;
                held.count = 3;
                held.affixes[2] = loadout::AffixRoll {
                    kind: loadout::Affix::Optics,
                    value: 14,
                };
                game.gun = held;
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
            // A hero mid-stride, facing right.  `player_track` picks the run
            // band from `vx`, so a scene that never moves would only ever show
            // idle; this one pins the pose so the run frames can be reviewed
            // without a controller.  `herorun:<n>` picks the hero by index.
            other if other.starts_with("herorun") => {
                let hero = other
                    .split_once(':')
                    .and_then(|(_, value)| value.parse::<usize>().ok())
                    .unwrap_or(4)
                    .min(HERO_NAMES.len() - 1);
                game.save.hero = hero;
                game.start_run();
                game.player.rect.x = WORLD_W * 0.5;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.vx = 160.0;
                game.player.anim = 0.30;
                game.camera_x = (game.player.rect.x + game.player.rect.w * 0.5
                    - SCREEN_W as f32 * 0.5)
                    .clamp(0.0, WORLD_W - SCREEN_W as f32);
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
            "boss" | "boss1" | "boss2" | "boss3" | "boss4" | "boss5" | "boss6" | "boss7"
            | "boss8" => {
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
                // Unpaletted on purpose: the still has to show the sheet as it
                // was drawn, not through a run's recolour.
                game.boss_variant = 0;
                game.coins = 64;
                game.kills = 48;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Aegis.index()] = 1;
                game.load_floor(NODE_COUNT - 1, NodeKind::Boss);
                game.toast.clear();
                game.toast_timer = 0.0;
                // The still wants the boss, not the quote slab over its feet.
                game.boss_line_t = 0.0;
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
                game.coins = 64;
                game.kills = 48;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Aegis.index()] = 1;
                game.load_floor(NODE_COUNT - 1, NodeKind::Boss);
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
                game.coins = 40;
                game.kills = 51;
                game.boons[BoonKind::Power.index()] = 2;
                game.load_floor(NODE_COUNT - 1, NodeKind::Boss);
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
                    let mut add = Enemy::new(kind, x, floor, 0);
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
                    let mut boss = Enemy::new_boss(BossKind::Bell, 96.0 + i as f32 * 224.0, *variant, i);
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
                game.coins = 30;
                game.boons[BoonKind::Power.index()] = 1;
                game.load_floor(1, NodeKind::Risk);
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
                game.load_floor(1, NodeKind::Boon);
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
                game.load_floor(1, NodeKind::Weapon);
                game.toast.clear();
                game.toast_timer = 0.0;
                // 三张卡各装一种元素，好让截图同时验证：装药标签、"克制/
                // 被抗"、以及三条词缀叠在一起时卡面还装得下。
                let showcase = [
                    (
                        loadout::Affix::Thermal,
                        18,
                        loadout::Affix::Overcharge,
                        16,
                        loadout::Affix::Servo,
                        9,
                    ),
                    (
                        loadout::Affix::Shock,
                        22,
                        loadout::Affix::Chamber,
                        1,
                        loadout::Affix::Optics,
                        12,
                    ),
                    (
                        loadout::Affix::Cryo,
                        14,
                        loadout::Affix::Drill,
                        2,
                        loadout::Affix::Siphon,
                        6,
                    ),
                ];
                for (roll, (a, av, b, bv, c, cv)) in
                    game.weapon_choices.iter_mut().zip(showcase)
                {
                    roll.rarity = Rarity::Prototype;
                    roll.count = 3;
                    roll.affixes = [
                        loadout::AffixRoll { kind: a, value: av },
                        loadout::AffixRoll { kind: b, value: bv },
                        loadout::AffixRoll { kind: c, value: cv },
                    ];
                }
                // 手里那把也带装药，卡片的绿/灰比较才有参照。
                let mut held = Roll::stock(WeaponKind::Pulse);
                held.rarity = Rarity::Rare;
                held.count = 2;
                held.affixes[0] = loadout::AffixRoll {
                    kind: loadout::Affix::Cryo,
                    value: 14,
                };
                held.affixes[1] = loadout::AffixRoll {
                    kind: loadout::Affix::Overcharge,
                    value: 12,
                };
                game.gun = held;
            }
            "shop" => {
                game.start_run();
                game.rooms_cleared = 1;
                game.coins = 26;
                game.coins_earned = 41;
                game.boons[BoonKind::Power.index()] = 1;
                game.load_floor(3, NodeKind::Shop);
                game.shop_cursor = 2;
                game.player.hp = 4;
                game.toast.clear();
                game.toast_timer = 0.0;
                game.player.rect.x = 300.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
            }
            "elite" => {
                game.start_run();
                game.rooms_cleared = 2;
                game.boons[BoonKind::Power.index()] = 2;
                game.boons[BoonKind::Split.index()] = 1;
                game.coins = 34;
                game.load_floor(3, NodeKind::Elite);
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
                    let mut enemy = Enemy::new(kinds[i], 90.0 + i as f32 * 150.0, 424.0, i);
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
            "shaft" | "shaft_open" => {
                // 中段竖井：井口在世界正中，相机得跟着人过去才看得见。
                // 第一层的起点有时只连南北，正好验这一路。
                game.start_run();
                // 挑一层起点连了竖井的：某些层只往左右长，那种房间不该
                // 用来拍竖井。
                for floor in 0..NODE_COUNT {
                    game.start_floor(floor);
                    let has_shaft = game
                        .map
                        .at(game.cell)
                        .map(|cell| cell.has(dungeon::DOOR_S) || cell.has(dungeon::DOOR_N))
                        .unwrap_or(false);
                    if has_shaft {
                        break;
                    }
                }
                game.enemies.clear();
                game.bullets.clear();
                game.gate_open = scene == "shaft_open";
                game.room_cleared = scene == "shaft_open";
                if game.gate_open {
                    game.pickups.clear();
                }
                // 站到井口左边：竖井在房间正中，站上去就把自己要看的东西
                // 挡住了。
                game.player.rect.x = WORLD_W * 0.5 - 110.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.camera_x = WORLD_W * 0.5 - SCREEN_W as f32 * 0.5;
                game.toast.clear();
                game.toast_timer = 0.0;
            }
            "fx" => {
                game.start_run();
                game.particles.clear();
                game.particles.preview_all();
            }
            "elements" => {
                // 三种装药同屏：一具在烧、一具在减速、一具冻住，外加两发在飞
                // 的元素弹。房间落在主题 0（霓虹街巷，怕电抗冰），于是血条上
                // 的"弱弧光 抗冰结"和场上那具冻住的机体讲的是同一件事。
                game.start_run();
                game.room_index = 0;
                game.enemies.clear();
                game.bullets.clear();
                game.pickups.clear();
                game.drops.clear();
                game.player.rect.x = 96.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.facing = 1.0;
                game.player.aim_x = 1.0;
                game.player.aim_y = 0.0;
                // 手里一把弧光机枪，HUD 的武器格要同时容下稀有度与装药。
                let mut gun = Roll::stock(WeaponKind::Storm);
                gun.rarity = Rarity::Rare;
                gun.count = 2;
                gun.affixes = [
                    loadout::AffixRoll {
                        kind: loadout::Affix::Shock,
                        value: 22,
                    },
                    loadout::AffixRoll {
                        kind: loadout::Affix::Servo,
                        value: 11,
                    },
                    loadout::EMPTY_AFFIX,
                ];
                game.gun = gun;

                let bodies = [
                    (EnemyKind::Maw, 356.0, 0usize),
                    (EnemyKind::Drone, 468.0, 1),
                    (EnemyKind::Cleaner, 560.0, 2),
                ];
                for (kind, x, state) in bodies {
                    let floor = if kind.is_flying() { 318.0 } else { 424.0 };
                    let mut enemy = Enemy::new(kind, x, floor, 0);
                    enemy.spawn_fx = 0.0;
                    enemy.fire_timer = 1.6;
                    enemy.phase = 1.0 + state as f32;
                    enemy.hp = (enemy.max_hp * 3) / 4;
                    match state {
                        0 => {
                            enemy.status.burn_t = 2.2;
                            enemy.status.burn_dps = 3.0;
                        }
                        1 => enemy.status.chill = 0.95,
                        _ => enemy.status.freeze = 0.9,
                    }
                    game.enemies.push(enemy);
                }

                for (i, element) in [
                    elements::Element::Thermal,
                    elements::Element::Cryo,
                ]
                .iter()
                .enumerate()
                {
                    game.bullets.push(game::Bullet {
                        active: true,
                        x: 190.0 + i as f32 * 46.0,
                        y: 300.0 + i as f32 * 26.0,
                        vx: 300.0,
                        vy: 0.0,
                        life: 4.0,
                        friendly: true,
                        damage: 4,
                        style: WeaponKind::Storm.style(),
                        pierce: 0,
                        element: *element,
                        potency: 18,
                    });
                }
                // 静态截图不会跑 update，余烬得在这里补一把，不然"正在燃烧"
                // 只剩头顶一枚小标。
                for enemy in &game.enemies {
                    if enemy.status.burn_t > 0.0 {
                        let cx = enemy.rect.x + enemy.rect.w * 0.5;
                        let top = enemy.rect.y + enemy.rect.h * 0.25;
                        game.particles.emit(Fx::Scorch, cx, top, 14);
                    }
                }
                game.toast = "弧光弹头 · 本层弱点，伤害 +50%".into();
                game.toast_timer = 2.6;
                if let Some(enemy) = game.enemies.first_mut() {
                    enemy.status.burn_t = 2.2;
                    enemy.status.burn_dps = 3.0;
                }
            }
            "elementfight" => {
                // 真打一轮：燃烧弹打进怪堆，检查火焰、标记、弹头环和击杀
                // 都在一起工作，而不是只摆一排静态状态。
                game.start_run();
                // 霓虹街巷：深蓝底上电弧和余烬才看得出来，熔炉的橙色背景
                // 会把火焰吞掉。
                game.room_index = 0;
                game.enemies.clear();
                game.bullets.clear();
                game.pickups.clear();
                game.player.rect.x = 90.0;
                game.player.rect.y = 424.0 - game.player.rect.h;
                game.player.facing = 1.0;
                game.player.aim_x = 1.0;
                game.player.aim_y = -0.16;
                let mut gun = Roll::stock(WeaponKind::Storm);
                gun.rarity = Rarity::Rare;
                gun.count = 2;
                gun.affixes = [
                    loadout::AffixRoll {
                        kind: loadout::Affix::Shock,
                        value: 22,
                    },
                    loadout::AffixRoll {
                        kind: loadout::Affix::Chamber,
                        value: 1,
                    },
                    loadout::EMPTY_AFFIX,
                ];
                game.gun = gun;
                for (i, kind) in [
                    EnemyKind::Maw,
                    EnemyKind::Orb,
                    EnemyKind::Maw,
                    EnemyKind::Cleaner,
                ]
                .iter()
                .enumerate()
                {
                    let x = 250.0 + i as f32 * 78.0;
                    let floor = if kind.is_flying() { 318.0 } else { 424.0 };
                    let mut enemy = Enemy::new(*kind, x, floor, 0);
                    enemy.spawn_fx = 0.0;
                    enemy.fire_timer = 6.0;
                    enemy.hp = 58 + i as i32 * 10;
                    enemy.max_hp = enemy.hp;
                    enemy.phase = i as f32;
                    game.enemies.push(enemy);
                }
                for _ in 0..58 {
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            fire: true,
                            ..InputState::default()
                        },
                    );
                }
                // 章节卡占着上半屏，商店图要的是战场：收走它，再补两帧
                // 让弹丸正好在路上。
                game.chapter_t = 0.0;
                for _ in 0..2 {
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            fire: true,
                            ..InputState::default()
                        },
                    );
                }
                game.toast.clear();
                game.toast_timer = 0.0;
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
        // 天气预热会把粒子池整个推过一轮，静态图里的余烬必须在这之后补。
        if scene == "elements" {
            for enemy in &game.enemies {
                if enemy.status.burn_t > 0.0 {
                    let cx = enemy.rect.x + enemy.rect.w * 0.5;
                    game.particles.emit(Fx::Scorch, cx, enemy.rect.y + enemy.rect.h * 0.3, 16);
                    game.particles.emit(Fx::Scorch, cx, enemy.rect.y + enemy.rect.h * 0.6, 10);
                }
            }
        }
        unsafe {
            // 截图默认走 640×480 的原始像素，商店图要的是一倍图。把
            // NR_CAPTURE_SCALE 设成任意值就会按存档里的窗口逻辑放大后再截，
            // 拍的正是玩家看到的那个缩放路径，省得拿放大镜比像素。
            let scaled = std::env::var_os("NR_CAPTURE_SCALE").is_some();
            if scaled {
                view.apply(false);
            }
            for _ in 0..4 {
                raylib_sys::BeginDrawing();
                if scaled {
                    view.begin();
                }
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
                if scaled {
                    view.end();
                }
                raylib_sys::EndDrawing();
            }
            let file = CString::new(path).unwrap();
            raylib_sys::TakeScreenshot(file.as_ptr());
            raylib_sys::CloseWindow();
            unload_assets();
        }
        return;
    }

    // Audio after the window: the device is opened lazily and a machine
    // without a sound card simply runs silent.
    audio::init();
    audio::set_enabled(game.save.sound);
    let mut input = Input::default();
    let started = Instant::now();
    let mut last = started;
    // 0 forces the first frame to apply whatever the save file asks for.
    let mut applied_fps = 0u32;
    // 窗口尺寸也照这个规矩来：开机第一帧才照存档摆窗口，否则截图和基准
    // 测试就拿不到 640×480 的原始像素。
    let mut applied_window = u8::MAX;

    while !unsafe { raylib_sys::WindowShouldClose() } {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;
        let time = started.elapsed().as_secs_f64();
        let state = read_input(&mut input, time);
        game.update(dt, state);
        let boss = game.enemies.iter().any(|enemy| enemy.is_boss() && enemy.hp > 0);
        audio::set_mood(audio::mood_for(game.scene, boss));
        audio::set_floor(game.node_index);
        audio::update(dt);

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

        // F11 顺手切一次：设置面板离得远，想看大画面的人不该先翻两层菜单。
        if unsafe { raylib_sys::IsKeyPressed(raylib_sys::KeyboardKey::KEY_F11 as i32) } {
            game.cycle_window();
        }
        if game.save.window != applied_window {
            applied_window = game.save.window;
            unsafe { view.apply(applied_window == 1) };
        }

        unsafe {
            raylib_sys::BeginDrawing();
            view.begin();
            draw_current(&game);
            view.end();
            raylib_sys::EndDrawing();
        }
    }

    audio::shutdown();
    unsafe {
        view.unload();
        raylib_sys::CloseWindow();
        unload_assets();
    }
}
