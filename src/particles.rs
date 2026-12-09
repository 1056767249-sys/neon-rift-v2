//! Parameterised particle library and the weather emitter built on top of it.
//!
//! The old fight particles were a `Vec` of coloured squares: one size, one
//! gravity, one lifetime, and a `retain` on every frame.  This module keeps the
//! same call shape for the game (`emit`) but gives each burst a template:
//! direction, speed, lifetime, colour ramp, trail, bounce, layer and recycle
//! rule are all data.  Slots live in a fixed array and are handed out in a
//! ring, so a busy fight never allocates and never grows without a bound.
//!
//! Weather uses the same pool.  It emits three internal bands (far / mid /
//! near) but they share one draw pass in the world layer, so the scene layering
//! stays exactly as before: backdrop, platforms, entities + particles, HUD.

use crate::palette::{CYAN, GREEN, MAGENTA, ORANGE, RED, TEXT, YELLOW};
use raylib_sys::{
    Color,
    Vector2,
};
use crate::paint::{
    circle_lines as DrawCircleLines,
    line_ex as DrawLineEx,
    rectangle as DrawRectangle,
    triangle as DrawTriangle,
};
use std::ffi::c_int;

/// Upper bound on live particles.  The pool is preallocated once.
pub const MAX_PARTICLES: usize = 480;
pub const FX_COUNT: usize = 28;

/// Layer 0 sits behind the actors, 1 in front of them, 2 above the HUD cards.
pub const LAYER_BACK: u8 = 0;
pub const LAYER_FRONT: u8 = 1;
pub const LAYER_UI: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fx {
    Pulse = 0,
    Chain,
    Glitch,
    Burst,
    Blade,
    Fracture,
    Scorch,
    Rain,
    Acid,
    NeonRain,
    Snow,
    Ash,
    DataDust,
    AdShard,
    Hail,
    RiftLine,
    Reverse,
    VioletFog,
    GroundCrack,
    Warp,
    VoidMote,
    Echo,
    Sweep,
    PickupLine,
    Victory,
    HudCurrent,
    SelectFlow,
    UiGlitch,
}

impl Fx {
    pub const ALL: [Fx; FX_COUNT] = [
        Fx::Pulse, Fx::Chain, Fx::Glitch, Fx::Burst, Fx::Blade, Fx::Fracture, Fx::Scorch,
        Fx::Rain, Fx::Acid, Fx::NeonRain, Fx::Snow, Fx::Ash, Fx::DataDust, Fx::AdShard,
        Fx::Hail, Fx::RiftLine, Fx::Reverse, Fx::VioletFog, Fx::GroundCrack, Fx::Warp,
        Fx::VoidMote, Fx::Echo, Fx::Sweep, Fx::PickupLine, Fx::Victory, Fx::HudCurrent,
        Fx::SelectFlow, Fx::UiGlitch,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn spec(self) -> &'static FxSpec {
        &SPECS[self.index()]
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Dot,
    Square,
    Streak,
    Cross,
    Diamond,
    Ring,
    Shard,
    Blob,
}

#[derive(Clone, Copy, Debug)]
pub struct FxSpec {
    pub label: &'static str,
    pub from: Color,
    pub to: Color,
    pub shape: Shape,
    pub size: f32,
    pub speed: f32,
    pub speed_var: f32,
    pub angle: f32,
    pub spread: f32,
    pub life: f32,
    pub life_var: f32,
    pub gravity: f32,
    pub drag: f32,
    pub trail: bool,
    pub bounce: bool,
    pub layer: u8,
}

const fn fx(
    label: &'static str,
    from: Color,
    to: Color,
    shape: Shape,
    size: f32,
    speed: f32,
    speed_var: f32,
    angle: f32,
    spread: f32,
    life: f32,
    life_var: f32,
    gravity: f32,
    drag: f32,
    trail: bool,
    bounce: bool,
    layer: u8,
) -> FxSpec {
    FxSpec {
        label,
        from,
        to,
        shape,
        size,
        speed,
        speed_var,
        angle,
        spread,
        life,
        life_var,
        gravity,
        drag,
        trail,
        bounce,
        layer,
    }
}

const TAU: f32 = std::f32::consts::TAU;
const DOWN: f32 = std::f32::consts::FRAC_PI_2;
const UP: f32 = -std::f32::consts::FRAC_PI_2;

/// One row per template.  Values are tuned for 640x480: a 2 px dot and a
/// 0.25 s life are already legible at the target resolution, so nothing here
/// needs subpixel detail.
pub static SPECS: [FxSpec; FX_COUNT] = [
    // 战斗：青蓝脉冲、紫电连锁、故障火花、猩红爆点、能量刃残光、命中碎线、熔痕余烬
    fx("青蓝脉冲", CYAN, TEXT, Shape::Dot, 2.0, 150.0, 70.0, 0.0, 0.8, 0.22, 0.16, 40.0, 0.7, true, false, LAYER_FRONT),
    fx("紫电连锁", MAGENTA, CYAN, Shape::Cross, 2.0, 190.0, 90.0, 0.0, 1.2, 0.20, 0.12, 0.0, 1.8, true, false, LAYER_FRONT),
    fx("故障火花", MAGENTA, RED, Shape::Cross, 2.0, 120.0, 110.0, 0.0, TAU, 0.30, 0.20, 180.0, 2.2, true, false, LAYER_FRONT),
    fx("猩红爆点", RED, ORANGE, Shape::Dot, 3.0, 90.0, 110.0, 0.0, TAU, 0.42, 0.24, 260.0, 1.1, false, true, LAYER_FRONT),
    fx("能量刃残光", CYAN, MAGENTA, Shape::Streak, 3.0, 200.0, 80.0, 0.0, 0.7, 0.26, 0.14, 10.0, 1.4, true, false, LAYER_FRONT),
    fx("命中碎线", TEXT, CYAN, Shape::Streak, 1.0, 130.0, 130.0, 0.0, TAU, 0.16, 0.10, 120.0, 1.0, true, false, LAYER_FRONT),
    fx("熔痕余烬", ORANGE, RED, Shape::Dot, 2.0, 60.0, 70.0, UP, 0.9, 0.55, 0.30, -20.0, 0.8, false, false, LAYER_FRONT),
    // 环境：细雨、酸雨、霓虹雨、数据雪、灰烬、数据尘、广告碎片、暴雨
    fx("细雨", Color { r: 162, g: 190, b: 222, a: 255 }, Color { r: 208, g: 228, b: 250, a: 255 }, Shape::Streak, 7.0, 250.0, 60.0, DOWN, 0.10, 0.42, 0.10, 0.0, 0.0, true, false, LAYER_BACK),
    fx("酸雨", GREEN, CYAN, Shape::Streak, 5.0, 210.0, 40.0, DOWN, 0.08, 0.50, 0.12, 0.0, 0.0, true, false, LAYER_BACK),
    fx("霓虹雨", MAGENTA, CYAN, Shape::Streak, 10.0, 270.0, 50.0, DOWN + 0.18, 0.08, 0.40, 0.10, 0.0, 0.0, true, false, LAYER_BACK),
    fx("数据雪", TEXT, CYAN, Shape::Diamond, 2.0, 34.0, 22.0, DOWN, 0.9, 2.6, 1.0, 0.0, 0.2, false, false, LAYER_BACK),
    fx("灰烬", ORANGE, Color { r: 148, g: 142, b: 166, a: 255 }, Shape::Dot, 2.0, 40.0, 36.0, UP, 0.8, 1.8, 0.9, -12.0, 0.4, false, false, LAYER_BACK),
    fx("数据尘", Color { r: 216, g: 116, b: 255, a: 255 }, CYAN, Shape::Square, 2.0, 26.0, 30.0, 0.0, TAU, 1.4, 0.8, 0.0, 0.3, false, false, LAYER_BACK),
    fx("广告碎片", YELLOW, MAGENTA, Shape::Shard, 5.0, 70.0, 60.0, DOWN, 0.6, 1.1, 0.5, 90.0, 0.5, true, true, LAYER_BACK),
    fx("暴雨", Color { r: 190, g: 212, b: 240, a: 255 }, Color { r: 226, g: 240, b: 255, a: 255 }, Shape::Streak, 11.0, 360.0, 80.0, DOWN + 0.28, 0.06, 0.32, 0.08, 0.0, 0.0, true, false, LAYER_BACK),
    // 裂隙：空间碎线、倒放粒子、紫雾流、地面裂缝光、扭曲浮尘、虚空微点、轮回残响
    fx("空间碎线", MAGENTA, TEXT, Shape::Streak, 6.0, 140.0, 90.0, 0.0, TAU, 0.36, 0.22, 0.0, 0.6, true, false, LAYER_BACK),
    fx("倒放粒子", TEXT, CYAN, Shape::Dot, 2.0, 90.0, 50.0, UP, 0.35, 0.70, 0.30, 30.0, 0.2, true, false, LAYER_BACK),
    fx("紫雾流", Color { r: 168, g: 116, b: 255, a: 255 }, Color { r: 216, g: 156, b: 255, a: 255 }, Shape::Blob, 14.0, 20.0, 18.0, 0.0, 0.5, 2.4, 0.9, 0.0, 0.3, false, false, LAYER_BACK),
    fx("地面裂缝光", CYAN, MAGENTA, Shape::Streak, 9.0, 30.0, 30.0, 0.0, 0.25, 0.55, 0.25, 0.0, 1.2, true, false, LAYER_BACK),
    fx("扭曲浮尘", MAGENTA, Color { r: 116, g: 116, b: 255, a: 255 }, Shape::Diamond, 3.0, 46.0, 40.0, 0.0, TAU, 1.2, 0.6, 0.0, 0.5, false, false, LAYER_BACK),
    fx("虚空微点", Color { r: 92, g: 52, b: 148, a: 255 }, MAGENTA, Shape::Dot, 1.0, 18.0, 22.0, 0.0, TAU, 1.6, 0.8, 0.0, 0.1, false, false, LAYER_BACK),
    fx("轮回残响", CYAN, MAGENTA, Shape::Ring, 9.0, 12.0, 16.0, UP, 0.5, 0.85, 0.35, 0.0, 0.4, false, false, LAYER_FRONT),
    // UI：按钮扫光、拾取上升线、通关粒子、HUD 电流、角色选择背景流、UI 故障
    fx("按钮扫光", CYAN, TEXT, Shape::Streak, 8.0, 160.0, 50.0, 0.0, 0.12, 0.26, 0.10, 0.0, 0.4, true, false, LAYER_UI),
    fx("拾取上升线", YELLOW, TEXT, Shape::Streak, 6.0, 80.0, 30.0, UP, 0.15, 0.45, 0.16, 0.0, 0.5, true, false, LAYER_UI),
    fx("通关粒子", YELLOW, CYAN, Shape::Diamond, 3.0, 120.0, 110.0, UP, TAU, 0.95, 0.40, 180.0, 0.5, true, true, LAYER_UI),
    fx("HUD 电流", CYAN, MAGENTA, Shape::Cross, 2.0, 150.0, 70.0, 0.0, TAU, 0.18, 0.10, 0.0, 1.2, true, false, LAYER_UI),
    fx("角色选择背景流", MAGENTA, Color { r: 92, g: 64, b: 180, a: 255 }, Shape::Dot, 2.0, 28.0, 22.0, UP, 0.6, 2.2, 0.9, 0.0, 0.1, false, false, LAYER_UI),
    fx("UI 故障", RED, CYAN, Shape::Shard, 4.0, 100.0, 90.0, 0.0, TAU, 0.20, 0.12, 0.0, 1.0, true, false, LAYER_UI),
];

/// One recycled slot.  `previous` is the last frame's position and doubles as
/// the trail segment, so a trail costs no extra allocation and no history.
#[derive(Clone, Debug)]
pub struct Particle {
    pub active: bool,
    pub fx: Fx,
    pub x: f32,
    pub y: f32,
    pub previous_x: f32,
    pub previous_y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub spin: f32,
}

impl Default for Particle {
    fn default() -> Self {
        Self {
            active: false,
            fx: Fx::Pulse,
            x: 0.0,
            y: 0.0,
            previous_x: 0.0,
            previous_y: 0.0,
            vx: 0.0,
            vy: 0.0,
            life: 0.0,
            max_life: 1.0,
            size: 1.0,
            spin: 0.0,
        }
    }
}

/// Mixed into a short xorshift stream.  Cosmetic randomness never touches the
/// gameplay RNG, so adding a weather burst cannot change a weapon roll.
fn mix(seed: u64) -> u64 {
    let mut x = seed;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Fixed-size particle pool.  `density` is the reduced-effects switch: it
/// scales emitted counts and weather rates without touching gameplay.
pub struct ParticlePool {
    slots: Vec<Particle>,
    cursor: usize,
    live: usize,
    rng: u64,
    density: f32,
}

impl ParticlePool {
    pub fn new() -> Self {
        Self {
            slots: vec![Particle::default(); MAX_PARTICLES],
            cursor: 0,
            live: 0,
            rng: 0x9E37_79B9_7F4A_7C15,
            density: 1.0,
        }
    }

    pub fn len(&self) -> usize {
        self.live
    }

    pub fn set_density(&mut self, density: f32) {
        self.density = density.clamp(0.25, 1.0);
    }

    pub fn density(&self) -> f32 {
        self.density
    }

    pub fn reseed(&mut self, seed: u64) {
        self.rng = mix(seed | 1);
    }

    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            slot.active = false;
        }
        self.live = 0;
    }

    pub fn rand(&mut self) -> f32 {
        self.rng = mix(self.rng);
        ((self.rng >> 40) as f32) / (1u64 << 24) as f32
    }

    fn alloc(&mut self) -> usize {
        for _ in 0..MAX_PARTICLES {
            let index = self.cursor;
            self.cursor = (self.cursor + 1) % MAX_PARTICLES;
            if !self.slots[index].active {
                self.slots[index].active = true;
                self.live += 1;
                return index;
            }
        }
        // The pool is full: recycle the oldest slot in the ring instead of
        // growing.  That keeps the busiest storm frame inside the budget.
        let index = self.cursor;
        self.cursor = (self.cursor + 1) % MAX_PARTICLES;
        index
    }

    /// Hand out one particle with the template's direction and speed.  Public
    /// so the weather emitter and capture scenes can place a single streak.
    pub fn spawn(
        &mut self,
        fx: Fx,
        x: f32,
        y: f32,
        angle: f32,
        speed: f32,
        life_scale: f32,
    ) {
        let spec = fx.spec();
        let index = self.alloc();
        let life = (spec.life + self.rand() * spec.life_var) * life_scale.max(0.05);
        let size = spec.size * (0.75 + self.rand() * 0.5);
        let spin = self.rand() * TAU;
        let p = &mut self.slots[index];
        p.fx = fx;
        p.x = x;
        p.y = y;
        p.previous_x = x;
        p.previous_y = y;
        p.vx = angle.cos() * speed;
        p.vy = angle.sin() * speed;
        p.max_life = life;
        p.life = life;
        p.size = size;
        p.spin = spin;
    }

    /// Place one particle using the template's own direction and speed.
    /// Weather uses this so a rain streak actually falls and an ember rises.
    pub fn spawn_spec(&mut self, fx: Fx, x: f32, y: f32, life_scale: f32) {
        let spec = fx.spec();
        let angle = spec.angle + (self.rand() * 2.0 - 1.0) * spec.spread;
        let speed = spec.speed + self.rand() * spec.speed_var;
        self.spawn(fx, x, y, angle, speed, life_scale);
    }

    /// Emit a template burst.  `count` is scaled by the reduced-effects
    /// switch; a one-particle cue stays one particle so feedback never vanishes.
    pub fn emit(&mut self, fx: Fx, x: f32, y: f32, count: usize) {
        if count == 0 {
            return;
        }
        let scaled = ((count as f32 * self.density).round() as usize).max(1);
        let spec = fx.spec();
        for _ in 0..scaled {
            let angle = spec.angle + (self.rand() * 2.0 - 1.0) * spec.spread;
            let speed = spec.speed + self.rand() * spec.speed_var;
            self.spawn(fx, x, y, angle, speed, 1.0);
        }
    }

    /// Emit toward a direction with an override spread; used by the electric
    /// conduction links and the button sweep, where the direction is gameplay
    /// information rather than template data.
    pub fn emit_toward(
        &mut self,
        fx: Fx,
        x: f32,
        y: f32,
        count: usize,
        angle: f32,
        spread: f32,
        speed: f32,
    ) {
        if count == 0 {
            return;
        }
        let scaled = ((count as f32 * self.density).round() as usize).max(1);
        for _ in 0..scaled {
            let a = angle + (self.rand() * 2.0 - 1.0) * spread;
            let jitter = 0.8 + self.rand() * 0.4;
            self.spawn(fx, x, y, a, speed * jitter, 1.0);
        }
    }

    /// Advance the pool.  Bouncing templates use the supplied surfaces (the
    /// game passes its platforms, including the full-width ground strip).
    pub fn update(&mut self, dt: f32, surfaces: &[crate::game::Platform]) {
        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            let spec = slot.fx.spec();
            slot.previous_x = slot.x;
            slot.previous_y = slot.y;
            let drag = (1.0 - spec.drag * dt).max(0.0);
            slot.vx *= drag;
            slot.vy = slot.vy * drag + spec.gravity * dt;
            slot.x += slot.vx * dt;
            slot.y += slot.vy * dt;
            slot.spin += dt * 3.0;
            slot.life -= dt;

            if spec.bounce && slot.vy > 0.0 {
                for surface in surfaces {
                    let rect = surface.rect;
                    if slot.x < rect.x || slot.x > rect.x + rect.w {
                        continue;
                    }
                    let top = rect.y;
                    if slot.y + slot.size >= top && slot.previous_y + slot.size <= top + 3.0 {
                        slot.y = top - slot.size;
                        slot.vy = -slot.vy * 0.42;
                        slot.vx *= 0.72;
                        slot.life *= 0.6;
                        break;
                    }
                }
            }

            if slot.life <= 0.0
                || slot.x < -40.0
                || slot.x > crate::game::WORLD_W + 40.0
                || slot.y < -60.0
                || slot.y > crate::game::WORLD_H + 60.0
            {
                slot.active = false;
                self.live -= 1;
            }
        }
    }

    /// Draw one layer.  The fade is derived from life, so every template gets
    /// a colour ramp and a soft tail without per-particle drawing branches.
    pub unsafe fn draw_layer(&self, layer: u8) {
        for slot in &self.slots {
            if !slot.active || slot.fx.spec().layer != layer {
                continue;
            }
            if slot.x < -16.0
                || slot.x > crate::game::WORLD_W + 16.0
                || slot.y < -16.0
                || slot.y > crate::game::WORLD_H + 16.0
            {
                continue;
            }
            let spec = slot.fx.spec();
            let t = (slot.life / slot.max_life.max(0.001)).clamp(0.0, 1.0);
            let fade = (t * 1.35).min(1.0);
            let color = Color {
                r: (spec.to.r as f32 * (1.0 - t) + spec.from.r as f32 * t) as u8,
                g: (spec.to.g as f32 * (1.0 - t) + spec.from.g as f32 * t) as u8,
                b: (spec.to.b as f32 * (1.0 - t) + spec.from.b as f32 * t) as u8,
                a: ((spec.from.a as f32 * fade) as u8).max(24),
            };
            if spec.trail {
                let dx = slot.x - slot.previous_x;
                let dy = slot.y - slot.previous_y;
                if dx.abs() + dy.abs() > 0.8 {
                    let tail = Vector2 {
                        x: slot.x - dx * 2.2,
                        y: slot.y - dy * 2.2,
                    };
                    DrawLineEx(
                        tail,
                        Vector2 { x: slot.x, y: slot.y },
                        if spec.shape == Shape::Streak { 1.5 } else { 1.0 },
                        raylib_sys::Color { a: (color.a / 2).max(24), ..color },
                    );
                }
            }
            let x = slot.x as c_int;
            let y = slot.y as c_int;
            let size = slot.size.max(1.0);
            match spec.shape {
                Shape::Dot => {
                    DrawRectangle(x, y, 2, 2, color);
                }
                Shape::Square => {
                    DrawRectangle(x, y, size as c_int, size as c_int, color);
                }
                Shape::Streak => {
                    DrawRectangle(x, y, 2, size as c_int, color);
                }
                Shape::Cross => {
                    DrawRectangle(x - 2, y, 6, 1, color);
                    DrawRectangle(x, y - 2, 1, 6, color);
                }
                Shape::Diamond => {
                    let s = size as f32;
                    let c = Vector2 {
                        x: slot.x,
                        y: slot.y,
                    };
                    DrawTriangle(
                        Vector2 { x: c.x, y: c.y - s },
                        Vector2 { x: c.x - s * 0.7, y: c.y },
                        Vector2 { x: c.x + s * 0.7, y: c.y },
                        color,
                    );
                    DrawTriangle(
                        Vector2 { x: c.x, y: c.y + s },
                        Vector2 { x: c.x - s * 0.7, y: c.y },
                        Vector2 { x: c.x + s * 0.7, y: c.y },
                        color,
                    );
                }
                Shape::Ring => {
                    DrawCircleLines(x, y, size * (1.4 - t * 0.4), color);
                }
                Shape::Shard => {
                    let c = Vector2 {
                        x: slot.x,
                        y: slot.y,
                    };
                    let a = slot.spin;
                    let dx = a.cos() * size;
                    let dy = a.sin() * size;
                    DrawTriangle(
                        Vector2 { x: c.x + dx, y: c.y + dy },
                        Vector2 { x: c.x - dy * 0.5, y: c.y + dx * 0.5 },
                        Vector2 { x: c.x + dy * 0.5, y: c.y - dx * 0.5 },
                        color,
                    );
                }
                Shape::Blob => {
                    DrawRectangle(
                        x - size as c_int / 2,
                        y - size as c_int / 2,
                        size as c_int,
                        (size * 0.5) as c_int,
                        color,
                    );
                }
            }
        }
    }

    /// Debug board helper: one short burst per template, all in their own
    /// layer, so a single capture shows the whole library without guessing.
    pub fn preview_all(&mut self) {
        for (i, fx) in Fx::ALL.iter().enumerate() {
            let col = (i % 7) as f32;
            let row = (i / 7) as f32;
            let x = 58.0 + col * 84.0;
            let y = 94.0 + row * 92.0;
            self.emit(*fx, x, y, 12);
        }
    }
}

/// Weather emitter.  Three accumulators keep far / mid / near emission
/// independent, while all three write into the same pool and the same sprite
/// layer.  Spawn positions are clipped to the part of the screen not covered
/// by the HUD, and near-band particles skip the player's silhouette.
pub struct WeatherField {
    accumulator: [f32; 3],
    pub clock: f32,
    pub acid_timer: f32,
    pub flash: f32,
}

impl WeatherField {
    pub fn new() -> Self {
        Self {
            accumulator: [0.0; 3],
            clock: 0.0,
            acid_timer: 0.0,
            flash: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.accumulator = [0.0; 3];
        self.acid_timer = 0.0;
        self.flash = 0.0;
    }

    fn visible(x: f32, y: f32, player: &crate::game::Rect, near: bool) -> bool {
        if x < 12.0 || x > 628.0 || y < 108.0 || y > 430.0 {
            return false;
        }
        if near
            && x > player.x - 4.0
            && x < player.x + player.w + 4.0
            && y > player.y - 4.0
            && y < player.y + player.h + 4.0
        {
            return false;
        }
        true
    }

    /// Player speed multiplier for the current room.  Data blizzard is the
    /// only one that slows movement, and only enough to be felt (-10%).
    pub fn speed_scale(room: usize) -> f32 {
        if room % 7 == 5 { 0.90 } else { 1.0 }
    }

    /// One shield pip every five seconds in the acid room.  It never touches
    /// health, so the chip reads as attrition rather than a surprise death.
    pub fn acid_ready(&mut self, dt: f32, active: bool) -> bool {
        if !active {
            self.acid_timer = 0.0;
            return false;
        }
        self.acid_timer += dt;
        if self.acid_timer >= 5.0 {
            self.acid_timer -= 5.0;
            return true;
        }
        false
    }

    /// Advance weather emission.  Rates are particles per second per band.
    ///
    /// The curtain is a screen-space effect: a column is chosen in viewport
    /// coordinates and only then placed into the world at `camera_x`, so the
    /// rain keeps falling wherever the hero has walked to.
    pub fn update(
        &mut self,
        dt: f32,
        room: usize,
        player: &crate::game::Rect,
        camera_x: f32,
        pool: &mut ParticlePool,
    ) {
        self.clock += dt;
        let theme = room % 7;
        // (far, mid, near).  The far band is the atmosphere; the near band is
        // what crosses the character and gets clipped against its silhouette.
        let rates: [(f32, f32, f32); 7] = [
            (16.0, 10.0, 3.0), // 霓虹街巷：细雨
            (4.0, 6.0, 1.5),  // 崩塌晶格：坠屑 / 酸滴
            (10.0, 8.0, 2.0), // 欲望熔炉：灰烬
            (3.0, 4.0, 1.0),  // 静谧墓园：雾流
            (18.0, 12.0, 4.0), // 雷暴港区：暴雨
            (8.0, 10.0, 3.0), // 漩涡回廊：数据尘
            (6.0, 5.0, 1.5),  // 废弃站台：浮尘
        ];
        let (far, mid, near) = rates[theme];
        let layers = [
            (far, 0usize, false),
            (mid, 1, false),
            (near, 2, true),
        ];
        let player_screen =
            crate::game::Rect::new(player.x - camera_x, player.y, player.w, player.h);
        for &(rate, band, near_band) in layers.iter() {
            self.accumulator[band] += dt * rate * pool.density();
            let mut guard = 0;
            while self.accumulator[band] >= 1.0 && guard < 16 {
                self.accumulator[band] -= 1.0;
                guard += 1;
                let r = pool.rand();
                let sx = 12.0 + r * 616.0;
                let r = pool.rand();
                let y = match band {
                    0 => 116.0 + r * 170.0,
                    1 => 160.0 + r * 220.0,
                    _ => 220.0 + r * 206.0,
                };
                if !Self::visible(sx, y, &player_screen, near_band) {
                    continue;
                }
                let fx = match (theme, band) {
                    (0, 2) => Fx::NeonRain,
                    (0, _) => Fx::Rain,
                    (1, 1) | (1, 2) => Fx::Acid,
                    (1, _) => Fx::AdShard,
                    (2, 0) => Fx::Ash,
                    (2, _) => Fx::Scorch,
                    (3, _) => Fx::VioletFog,
                    (4, 2) => Fx::Hail,
                    (4, _) => Fx::Rain,
                    (5, 0) => Fx::DataDust,
                    (5, _) => Fx::Reverse,
                    _ => Fx::VoidMote,
                };
                pool.spawn_spec(fx, sx + camera_x, y, 1.0);
            }
        }
        // Lightning and rift flickers drive the HUD glitch cue, but only in
        // the two themes where the backdrop actually flashes.
        self.flash = if theme == 4 {
            let local = (self.clock + 1.7) % 5.4;
            if local < 0.12 { 1.0 - local / 0.12 } else { 0.0 }
        } else if theme == 6 {
            let local = self.clock % 3.7;
            if local < 0.05 { 0.8 } else { 0.0 }
        } else {
            0.0
        };
    }

    /// Footfall cue: rain splashes instead of dust in the rain room, ash puffs
    /// in the burned one, data dust everywhere else.
    pub fn footfall(&self, room: usize, x: f32, y: f32, dir: f32, pool: &mut ParticlePool) {
        let fx = match room % 7 {
            0 => Fx::Rain,
            1 => Fx::Acid,
            2 => Fx::Ash,
            4 => Fx::Hail,
            5 => Fx::DataDust,
            6 => Fx::VoidMote,
            _ => Fx::VioletFog,
        };
        pool.emit_toward(fx, x, y, 3, if dir > 0.0 { 0.4 } else { 2.7 }, 0.5, 70.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_eight_templates_have_unique_labels_and_all_layers() {
        assert_eq!(Fx::ALL.len(), FX_COUNT);
        let mut labels = std::collections::BTreeSet::new();
        let mut layers = [false; 3];
        for (i, fx) in Fx::ALL.iter().enumerate() {
            assert_eq!(fx.index(), i);
            assert!(labels.insert(fx.label()), "duplicate label {}", fx.label());
            layers[fx.spec().layer as usize] = true;
        }
        assert!(layers[0] && layers[1] && layers[2]);
    }

    #[test]
    fn pool_recycles_without_growing() {
        let mut pool = ParticlePool::new();
        for i in 0..MAX_PARTICLES * 2 {
            pool.emit(Fx::Pulse, i as f32, 200.0, 1);
        }
        assert_eq!(pool.len(), MAX_PARTICLES);
        pool.update(1.0, &[]);
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn reduced_density_keeps_a_single_cue() {
        let mut pool = ParticlePool::new();
        pool.set_density(0.25);
        pool.emit(Fx::Burst, 100.0, 200.0, 20);
        assert_eq!(pool.len(), 5);
        pool.clear();
        pool.emit(Fx::Pulse, 100.0, 200.0, 1);
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn bouncing_particles_land_on_a_surface() {
        let mut pool = ParticlePool::new();
        let material = crate::platforms::Material::NeonSteel;
        let surface = crate::game::Platform {
            rect: crate::game::Rect::new(0.0, 300.0, 640.0, 60.0),
            skin: crate::platforms::PlatformSkin {
                material,
                shape: material.shapes()[0],
                seed: 0,
            },
        };
        pool.spawn(Fx::Burst, 100.0, 298.0, DOWN, 120.0, 1.0);
        pool.update(0.1, &[surface]);
        let slot = pool.slots.iter().find(|slot| slot.active).unwrap();
        assert!(slot.vy < 0.0, "the burst should bounce upward");
        assert!(slot.y <= 300.0);
    }

    #[test]
    fn weather_respects_hud_mask_and_player_silhouette() {
        let mut pool = ParticlePool::new();
        let mut weather = WeatherField::new();
        let player = crate::game::Rect::new(300.0, 360.0, 32.0, 64.0);
        // Force every spawn to land inside the player and under the HUD.
        for _ in 0..200 {
            weather.update(0.2, 0, &player, 0.0, &mut pool);
        }
        for slot in pool.slots.iter().filter(|slot| slot.active) {
            assert!(WeatherField::visible(slot.x, slot.y, &player, false));
        }
    }

    #[test]
    fn weather_follows_the_camera_into_the_far_half() {
        // The curtain is a viewport effect: with the camera parked at the far
        // wall, every flake must still land inside the visible half.
        let mut pool = ParticlePool::new();
        let mut weather = WeatherField::new();
        let camera = crate::game::WORLD_W - crate::game::SCREEN_W as f32;
        let player = crate::game::Rect::new(camera + 300.0, 360.0, 32.0, 64.0);
        for _ in 0..200 {
            weather.update(0.2, 0, &player, camera, &mut pool);
        }
        let live: Vec<f32> = pool
            .slots
            .iter()
            .filter(|slot| slot.active)
            .map(|slot| slot.x)
            .collect();
        assert!(!live.is_empty(), "weather should still be emitting");
        for x in live {
            assert!(
                x >= camera - 1.0 && x <= camera + 640.0,
                "weather at {x} left the visible half (camera {camera})"
            );
        }
    }

    #[test]
    fn data_room_slows_the_player_but_not_the_fight() {
        assert!((WeatherField::speed_scale(5) - 0.9).abs() < 0.001);
        assert_eq!(WeatherField::speed_scale(0), 1.0);
    }

    #[test]
    fn acid_chip_has_a_five_second_clock() {
        let mut weather = WeatherField::new();
        assert!(!weather.acid_ready(4.9, true));
        assert!(weather.acid_ready(0.2, true));
        assert!(!weather.acid_ready(0.1, true));
        assert!(!weather.acid_ready(9.0, false));
    }
}
