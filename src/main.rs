mod game;
mod save;

use game::{
    gate_rect, Bullet, Enemy, EnemyKind, Game, InputState, Particle, Pickup, Player, Scene,
    StationChoice, WeaponKind, SCREEN_H, SCREEN_W, ROOM_COUNT,
};
use gizlet_device_input::{Button, Input};
use raylib_sys::Color;
use std::ffi::{c_float, c_int, CString};
use std::time::Instant;

const BG: Color = Color { r: 0x12, g: 0x0c, b: 0x1f, a: 255 };
const PANEL: Color = Color { r: 0x1d, g: 0x15, b: 0x30, a: 255 };
const GRID: Color = Color { r: 0x2c, g: 0x20, b: 0x48, a: 255 };
const CYAN: Color = Color { r: 0x28, g: 0xe0, b: 0xd0, a: 255 };
const MAGENTA: Color = Color { r: 0xd9, g: 0x3b, b: 0xff, a: 255 };
const ORANGE: Color = Color { r: 0xff, g: 0x9a, b: 0x3c, a: 255 };
const GREEN: Color = Color { r: 0xa8, g: 0xff, b: 0x3e, a: 255 };
const RED: Color = Color { r: 0xff, g: 0x3b, b: 0x5c, a: 255 };
const YELLOW: Color = Color { r: 0xff, g: 0xe6, b: 0x66, a: 255 };
const TEXT: Color = Color { r: 0xf2, g: 0xe9, b: 0xff, a: 255 };
const MUTED: Color = Color { r: 0x9c, g: 0x92, b: 0xb8, a: 255 };
const DARK: Color = Color { r: 0x08, g: 0x06, b: 0x12, a: 255 };
const GATE_GLOW: Color = Color { r: 0x28, g: 0xe0, b: 0xd0, a: 96 };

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
    let label = CString::new(value).unwrap_or_else(|_| CString::new("?").unwrap());
    raylib_sys::DrawText(label.as_ptr(), x, y, size, c);
}

unsafe fn draw_backdrop() {
    raylib_sys::ClearBackground(BG);
    for x in (0..SCREEN_W).step_by(32) {
        line(x as f32, 0.0, x as f32, SCREEN_H as f32, GRID);
    }
    for y in (0..SCREEN_H).step_by(32) {
        line(0.0, y as f32, SCREEN_W as f32, y as f32, GRID);
    }
    fill_rect(36.0, 72.0, 118.0, 210.0, PANEL);
    outline_rect(36.0, 72.0, 118.0, 210.0, GRID);
    fill_rect(486.0, 44.0, 118.0, 270.0, PANEL);
    outline_rect(486.0, 44.0, 118.0, 270.0, GRID);
    fill_rect(0.0, 0.0, SCREEN_W as f32, 8.0, MAGENTA);
}

unsafe fn draw_player(p: &Player) {
    if p.invuln > 0.0 && (p.invuln * 20.0) as i32 % 2 == 0 {
        return;
    }
    let x = p.rect.x;
    let y = p.rect.y;
    fill_rect(x + 3.0, y + 2.0, 14.0, 8.0, DARK);
    fill_rect(x + 4.0, y + 4.0, 12.0, 12.0, CYAN);
    fill_rect(x + 5.0, y + 5.0, 10.0, 4.0, DARK);
    fill_rect(x + 6.0, y + 6.0, 8.0, 2.0, CYAN);
    fill_rect(x + 4.0, y + 16.0, 12.0, 12.0, DARK);
    fill_rect(x + 3.0, y + 20.0, 6.0, 12.0, DARK);
    fill_rect(x + 11.0, y + 20.0, 6.0, 12.0, DARK);
    fill_rect(x + 4.0, y + 17.0, 12.0, 3.0, ORANGE);
    line(x + 10.0, y + 8.0, x + 10.0 + p.aim_x * 15.0, y + 8.0 + p.aim_y * 15.0, CYAN);
    fill_rect(x + 13.0, y + 9.0, 12.0, 4.0, MAGENTA);
}

unsafe fn draw_enemy(enemy: &Enemy) {
    let r = enemy.rect;
    match enemy.kind {
        EnemyKind::Drone => {
            fill_rect(r.x, r.y, r.w, r.h, Color { r: 0x2a, g: 0x4a, b: 0x7a, a: 255 });
            outline_rect(r.x, r.y, r.w, r.h, CYAN);
            fill_circle(r.x + 14.0, r.y + 14.0, 7.0, DARK);
            fill_circle(r.x + 14.0, r.y + 14.0, 3.0, RED);
            fill_rect(r.x - 4.0, r.y + 8.0, 5.0, 12.0, GRID);
            fill_rect(r.x + r.w - 1.0, r.y + 8.0, 5.0, 12.0, GRID);
        }
        EnemyKind::Wraith => {
            let bob = enemy.phase.sin() * 3.0;
            fill_circle(r.x + 12.0, r.y + 10.0 + bob, 10.0, CYAN);
            fill_rect(r.x + 2.0, r.y + 12.0 + bob, 20.0, 22.0, Color { r: 0x18, g: 0x7a, b: 0x88, a: 210 });
            fill_rect(r.x + 6.0, r.y + 14.0 + bob, 4.0, 4.0, DARK);
            fill_rect(r.x + 14.0, r.y + 14.0 + bob, 4.0, 4.0, DARK);
        }
        EnemyKind::Elite => {
            fill_circle(r.x + 32.0, r.y + 32.0, 31.0, DARK);
            fill_circle(r.x + 32.0, r.y + 32.0, 25.0, Color { r: 0x39, g: 0x39, b: 0x5a, a: 255 });
            fill_circle(r.x + 32.0, r.y + 32.0, 18.0, CYAN);
            fill_circle(r.x + 32.0, r.y + 32.0, 10.0, RED);
            fill_rect(r.x - 10.0, r.y + 20.0, 14.0, 24.0, PANEL);
            fill_rect(r.x + r.w - 4.0, r.y + 20.0, 14.0, 24.0, PANEL);
            fill_rect(r.x + 24.0, r.y - 8.0, 16.0, 10.0, GRID);
        }
    }
    if enemy.hit_flash > 0.0 {
        outline_rect(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0, TEXT);
    }
    if enemy.hp < enemy.max_hp {
        let bar_w = if enemy.kind == EnemyKind::Elite { 52.0 } else { 24.0 };
        let bar_x = r.x + r.w / 2.0 - bar_w / 2.0;
        let bar_y = r.y - 8.0;
        fill_rect(bar_x, bar_y, bar_w, 4.0, DARK);
        fill_rect(bar_x, bar_y, bar_w * enemy.hp.max(0) as f32 / enemy.max_hp as f32, 4.0, GREEN);
    }
}

unsafe fn draw_bullet(b: &Bullet) {
    if !b.active {
        return;
    }
    let c = if !b.friendly {
        MAGENTA
    } else if b.damage >= 2 {
        YELLOW
    } else {
        ORANGE
    };
    fill_rect(b.x - 3.0, b.y - 2.0, 6.0, 4.0, c);
}

unsafe fn draw_particle(p: &Particle) {
    let c = match p.color {
        0 => CYAN,
        1 => GREEN,
        2 => CYAN,
        3 => ORANGE,
        _ => RED,
    };
    fill_rect(p.x, p.y, 2.0, 2.0, c);
}

unsafe fn draw_pickup(pickup: &Pickup) {
    if !pickup.active {
        return;
    }
    let bob = pickup.phase.sin() * 3.0;
    let r = pickup.rect;
    let x = r.x;
    let y = r.y + bob;
    let c = match pickup.kind {
        WeaponKind::Pulse => CYAN,
        WeaponKind::Scatter => ORANGE,
        WeaponKind::Rail => YELLOW,
    };
    fill_rect(x, y, r.w, r.h, DARK);
    outline_rect(x, y, r.w, r.h, c);
    fill_rect(x + 4.0, y + 7.0, 10.0, 4.0, c);
    if pickup.kind == WeaponKind::Scatter {
        fill_rect(x + 4.0, y + 3.0, 10.0, 2.0, c);
        fill_rect(x + 4.0, y + 13.0, 10.0, 2.0, c);
    }
}

unsafe fn draw_gate(open: bool) {
    let g = gate_rect();
    if open {
        fill_rect(g.x, g.y, g.w, g.h, GATE_GLOW);
        outline_rect(g.x, g.y, g.w, g.h, CYAN);
        text("OPEN", 602, 430, 10, CYAN);
    } else {
        fill_rect(g.x, g.y, g.w, g.h, DARK);
        outline_rect(g.x, g.y, g.w, g.h, MAGENTA);
        text("LOCK", 602, 430, 10, MAGENTA);
    }
    line(g.x + 4.0, g.y + 8.0, g.x + g.w - 4.0, g.y + 8.0, if open { CYAN } else { GRID });
    line(g.x + 4.0, g.y + g.h - 8.0, g.x + g.w - 4.0, g.y + g.h - 8.0, if open { CYAN } else { GRID });
}

unsafe fn draw_hud(game: &Game) {
    fill_rect(8.0, 8.0, 140.0, 42.0, PANEL);
    outline_rect(8.0, 8.0, 140.0, 42.0, GRID);
    text("VITALS", 14, 10, 10, MUTED);
    fill_rect(14.0, 24.0, 128.0, 8.0, DARK);
    let hp_ratio = game.player.hp.max(0) as f32 / game.player.max_hp.max(1) as f32;
    fill_rect(14.0, 24.0, 128.0 * hp_ratio, 8.0, GREEN);
    fill_rect(14.0, 36.0, 128.0, 6.0, DARK);
    fill_rect(14.0, 36.0, (game.player.shield.max(0) * 64) as f32, 6.0, CYAN);

    let room_label = format!("ROOM {}/{} {}", game.room_index + 1, ROOM_COUNT, game.room_name());
    text(&room_label, 340, 12, 12, TEXT);
    text(&format!("ECHO +{}", game.echoes_gained), 540, 12, 10, MUTED);
    text(&game.save.echoes.to_string(), 540, 28, 14, CYAN);

    fill_rect(8.0, 426.0, 150.0, 42.0, PANEL);
    outline_rect(8.0, 426.0, 150.0, 42.0, GRID);
    if game.player.skill_cd <= 0.0 {
        text("EMP READY  [X]", 14, 438, 12, CYAN);
    } else {
        text(&format!("EMP {:.1}s", game.player.skill_cd), 14, 438, 12, MUTED);
    }
    let dash_label = if game.player.dash_cd <= 0.0 {
        "DASH READY [DOWN+B]".to_string()
    } else {
        format!("DASH {:.1}s", game.player.dash_cd)
    };
    text(&dash_label, 14, 452, 10, MUTED);

    fill_rect(478.0, 426.0, 154.0, 42.0, PANEL);
    outline_rect(478.0, 426.0, 154.0, 42.0, GRID);
    text(game.weapon.label(), 486, 438, 12, MAGENTA);
    text("FIRE [B]  JUMP [A]", 486, 452, 10, MUTED);

    if game.gate_open {
        text("GATE OPEN - PRESS A AT DOOR", 188, 396, 12, CYAN);
    }
    if game.toast_timer > 0.0 {
        text(&game.toast, 190, 62, 14, YELLOW);
    }
}

unsafe fn draw_station(game: &Game) {
    draw_backdrop();
    fill_rect(250.0, 112.0, 240.0, 244.0, PANEL);
    outline_rect(250.0, 112.0, 240.0, 244.0, CYAN);
    text("ECHO STATION", 274, 128, 18, CYAN);
    text(&format!("ECHOES {}", game.save.echoes), 274, 154, 12, GREEN);
    text(&format!("RUNS {}", game.save.runs), 382, 154, 12, MUTED);
    text(&format!("BEST ROOM {}/{}", game.save.best_room, ROOM_COUNT), 274, 174, 10, MUTED);

    let choices = StationChoice::all();
    for (index, choice) in choices.iter().enumerate() {
        let y = 202 + index as i32 * 30;
        let selected = *choice == game.station_choice;
        let prefix = if selected { ">" } else { " " };
        let cost = game.station_cost(*choice);
        let suffix = if *choice == StationChoice::EnterRift {
            String::new()
        } else if cost == u32::MAX {
            "MAX".to_string()
        } else {
            format!("{}E", cost)
        };
        let label = format!("{} {}  {}", prefix, choice.label(), suffix);
        text(&label, 270, y, 12, if selected { YELLOW } else { TEXT });
        if *choice != StationChoice::EnterRift {
            text(&format!("LV {}", game.upgrade_level(*choice)), 452, y, 10, MUTED);
        }
    }
    text("UP/DOWN SELECT   A CONFIRM", 268, 336, 10, MUTED);
    if game.toast_timer > 0.0 {
        text(&game.toast, 250, 370, 12, YELLOW);
    }
    draw_player(&game.player);
}

unsafe fn draw_combat(game: &Game) {
    draw_backdrop();
    for platform in &game.platforms {
        fill_rect(platform.x, platform.y, platform.w, platform.h, PANEL);
        fill_rect(platform.x, platform.y, platform.w, 3.0, MAGENTA);
        outline_rect(platform.x, platform.y, platform.w, platform.h, GRID);
    }
    draw_gate(game.gate_open);
    for particle in &game.particles {
        draw_particle(particle);
    }
    for pickup in &game.pickups {
        draw_pickup(pickup);
    }
    for enemy in &game.enemies {
        if enemy.hp > 0 {
            draw_enemy(enemy);
        }
    }
    draw_player(&game.player);
    for bullet in &game.bullets {
        draw_bullet(bullet);
    }
    draw_hud(game);
}

unsafe fn draw_settlement(game: &Game) {
    draw_combat(game);
    fill_rect(112.0, 110.0, 416.0, 260.0, DARK);
    outline_rect(112.0, 110.0, 416.0, 260.0, if game.cleared { CYAN } else { MAGENTA });
    if game.cleared {
        text("RIFT CLEARED", 186, 138, 24, CYAN);
    } else {
        text("SIGNAL LOST", 186, 138, 24, MAGENTA);
    }
    text(&format!("ROOMS {}/{}", game.rooms_cleared, ROOM_COUNT), 176, 190, 16, TEXT);
    text(&format!("KILLS {}", game.kills), 176, 218, 16, TEXT);
    text(&format!("ECHOES +{}", game.echoes_gained), 176, 246, 18, GREEN);
    text(&format!("BANKED {}", game.save.echoes), 176, 276, 14, MUTED);
    text("PRESS A TO RETURN", 176, 326, 14, ORANGE);
}

unsafe fn draw_paused(game: &Game) {
    draw_combat(game);
    fill_rect(160.0, 160.0, 320.0, 160.0, DARK);
    outline_rect(160.0, 160.0, 320.0, 160.0, CYAN);
    text("PAUSED", 280, 196, 24, CYAN);
    text("P RESUMES", 250, 244, 14, TEXT);
    text("RETURN TO LAUNCHER: CLOSE WINDOW", 188, 276, 12, MUTED);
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
        jump: pressed(Button::A),
        fire: held(Button::B),
        dash: held(Button::Down) && pressed(Button::B),
        skill: pressed(Button::X),
        confirm: pressed(Button::A),
        pause: pressed(Button::Start),
    }
}

fn main() {
    let title = CString::new("Neon Rift V2").unwrap();
    unsafe {
        raylib_sys::InitWindow(SCREEN_W, SCREEN_H, title.as_ptr());
        raylib_sys::SetTargetFPS(60);
    }

    let mut game = Game::new(save::load());
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--capture") {
        let scene = args.get(1).map(String::as_str).unwrap_or("combat");
        let path = args.get(2).cloned().unwrap_or_else(|| "capture.png".to_string());
        match scene {
            "station" => {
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
                game.player.rect.y = 352.0;
                game.weapon = WeaponKind::Rail;
                game.toast = "ROOM CLEARED".into();
                game.toast_timer = 2.0;
            }
            "settlement" => {
                game.start_run();
                game.scene = Scene::Settlement;
                game.cleared = true;
                game.kills = 11;
                game.rooms_cleared = ROOM_COUNT;
                game.echoes_gained = 58;
                game.save.echoes = 132;
                game.save.runs = 7;
                game.save.best_room = ROOM_COUNT as u32;
            }
            _ => game.start_run(),
        }
        game.player.invuln = 0.0;
        unsafe {
            for _ in 0..4 {
                raylib_sys::BeginDrawing();
                match game.scene {
                    Scene::Station => draw_station(&game),
                    Scene::Combat => draw_combat(&game),
                    Scene::Settlement => draw_settlement(&game),
                    Scene::Paused => draw_paused(&game),
                }
                raylib_sys::EndDrawing();
            }
            let file = CString::new(path).unwrap();
            raylib_sys::TakeScreenshot(file.as_ptr());
            raylib_sys::CloseWindow();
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
                Scene::Settlement => draw_settlement(&game),
                Scene::Paused => draw_paused(&game),
            }
            raylib_sys::EndDrawing();
        }
    }

    unsafe { raylib_sys::CloseWindow() };
}
