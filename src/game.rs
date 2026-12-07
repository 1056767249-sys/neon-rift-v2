use crate::save::SaveData;

pub const SCREEN_W: i32 = 640;
pub const SCREEN_H: i32 = 480;
pub const MAX_BULLETS: usize = 160;
pub const MAX_PARTICLES: usize = 260;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputState {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
    pub fire: bool,
    pub dash: bool,
    pub skill: bool,
    pub confirm: bool,
    pub pause: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    Station,
    Combat,
    Settlement,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnemyKind {
    Drone,
    Wraith,
    Elite,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub rect: Rect,
    pub hp: i32,
    pub fire_timer: f32,
    pub phase: f32,
    pub dir: f32,
}

impl Enemy {
    pub fn new(kind: EnemyKind, x: f32, y: f32) -> Self {
        let (w, h, hp) = match kind {
            EnemyKind::Drone => (28.0, 28.0, 3),
            EnemyKind::Wraith => (24.0, 36.0, 2),
            EnemyKind::Elite => (64.0, 64.0, 12),
        };
        Self {
            kind,
            rect: Rect::new(x, y, w, h),
            hp,
            fire_timer: 1.0,
            phase: 0.0,
            dir: -1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bullet {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub friendly: bool,
}

impl Default for Bullet {
    fn default() -> Self {
        Self {
            active: false,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            life: 0.0,
            friendly: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub color: u8,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub rect: Rect,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub shield: i32,
    pub on_ground: bool,
    pub facing: f32,
    pub aim_x: f32,
    pub aim_y: f32,
    pub invuln: f32,
    pub dash_cd: f32,
    pub dash_time: f32,
    pub skill_cd: f32,
    pub fire_cd: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            rect: Rect::new(64.0, 360.0, 20.0, 34.0),
            vx: 0.0,
            vy: 0.0,
            hp: 5,
            shield: 2,
            on_ground: false,
            facing: 1.0,
            aim_x: 1.0,
            aim_y: 0.0,
            invuln: 0.0,
            dash_cd: 0.0,
            dash_time: 0.0,
            skill_cd: 0.0,
            fire_cd: 0.0,
        }
    }
}

pub struct Game {
    pub scene: Scene,
    pub paused_from: Scene,
    pub cleared: bool,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub particles: Vec<Particle>,
    pub platforms: Vec<Rect>,
    pub time: f32,
    pub kills: u32,
    pub echoes_gained: u32,
    pub save: SaveData,
    rng: u64,
}

impl Game {
    pub fn new(save: SaveData) -> Self {
        Self {
            scene: Scene::Station,
            paused_from: Scene::Combat,
            cleared: false,
            player: Player::default(),
            enemies: Vec::new(),
            bullets: Vec::new(),
            particles: Vec::new(),
            platforms: vec![
                Rect::new(0.0, 424.0, 640.0, 56.0),
                Rect::new(168.0, 340.0, 150.0, 16.0),
                Rect::new(392.0, 300.0, 124.0, 16.0),
            ],
            time: 0.0,
            kills: 0,
            echoes_gained: 0,
            save,
            rng: 0x2545_F491_4F6C_DD1D,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / 65535.0
    }

    pub fn start_run(&mut self) {
        self.scene = Scene::Combat;
        self.cleared = false;
        self.player = Player::default();
        self.bullets.clear();
        self.particles.clear();
        self.kills = 0;
        self.echoes_gained = 0;
        self.enemies = vec![
            Enemy::new(EnemyKind::Drone, 210.0, 396.0),
            Enemy::new(EnemyKind::Wraith, 360.0, 304.0),
            Enemy::new(EnemyKind::Elite, 498.0, 344.0),
        ];
    }

    pub fn update(&mut self, dt: f32, input: InputState) {
        let dt = dt.clamp(0.0, 1.0 / 30.0);
        self.time += dt;

        if input.pause {
            match self.scene {
                Scene::Paused => self.scene = self.paused_from,
                Scene::Combat => {
                    self.paused_from = Scene::Combat;
                    self.scene = Scene::Paused;
                }
                _ => {}
            }
        }

        match self.scene {
            Scene::Station => {
                if input.confirm {
                    self.start_run();
                }
            }
            Scene::Settlement => {
                if input.confirm {
                    self.scene = Scene::Station;
                }
            }
            Scene::Paused => {}
            Scene::Combat => self.update_combat(dt, input),
        }

        self.update_particles(dt);
    }

    fn update_combat(&mut self, dt: f32, input: InputState) {
        let mut p = self.player.clone();

        p.invuln = (p.invuln - dt).max(0.0);
        p.dash_cd = (p.dash_cd - dt).max(0.0);
        p.dash_time = (p.dash_time - dt).max(0.0);
        p.skill_cd = (p.skill_cd - dt).max(0.0);
        p.fire_cd = (p.fire_cd - dt).max(0.0);

        if input.left {
            p.facing = -1.0;
        } else if input.right {
            p.facing = 1.0;
        }
        p.aim_x = if input.up || input.down { 0.0 } else { p.facing };
        p.aim_y = if input.up { -1.0 } else if input.down { 1.0 } else { 0.0 };

        if input.dash && p.dash_cd <= 0.0 {
            p.dash_time = 0.18;
            p.dash_cd = 0.9;
            p.invuln = p.invuln.max(0.18);
            p.vx = p.facing * 380.0;
            self.burst(p.rect.x + 10.0, p.rect.y + 17.0, 8, 2);
        }

        if p.dash_time <= 0.0 {
            let move_x = (input.right as i32 - input.left as i32) as f32;
            p.vx = move_x * 170.0;
        }

        if input.jump && p.on_ground && p.dash_time <= 0.0 {
            p.vy = -265.0;
            p.on_ground = false;
            self.burst(p.rect.x + 10.0, p.rect.y + p.rect.h, 5, 0);
        }

        p.vy = (p.vy + 680.0 * dt).min(520.0);
        let old_bottom = p.rect.y + p.rect.h;
        p.rect.x += p.vx * dt;
        p.rect.y += p.vy * dt;
        p.rect.x = p.rect.x.clamp(0.0, SCREEN_W as f32 - p.rect.w);
        p.on_ground = false;

        if p.vy >= 0.0 {
            for platform in self.platforms.clone() {
                let new_bottom = p.rect.y + p.rect.h;
                let horizontal = p.rect.x + p.rect.w > platform.x && p.rect.x < platform.x + platform.w;
                if horizontal && old_bottom <= platform.y + 2.0 && new_bottom >= platform.y {
                    p.rect.y = platform.y - p.rect.h;
                    p.vy = 0.0;
                    p.on_ground = true;
                    break;
                }
            }
        }

        if p.rect.y > SCREEN_H as f32 + 20.0 {
            self.player = p;
            self.finish_run(false);
            return;
        }

        if input.fire && p.fire_cd <= 0.0 {
            let muzzle_x = p.rect.x + 10.0 + p.aim_x * 14.0;
            let muzzle_y = p.rect.y + 16.0 + p.aim_y * 14.0;
            self.spawn_bullet(muzzle_x, muzzle_y, p.aim_x * 430.0, p.aim_y * 430.0, true);
            p.fire_cd = 0.16;
            self.burst(muzzle_x, muzzle_y, 2, 3);
        }

        if input.skill && p.skill_cd <= 0.0 {
            p.skill_cd = 12.0;
            let cx = p.rect.x + 10.0;
            let cy = p.rect.y + 17.0;
            for bullet in self.bullets.iter_mut() {
                if bullet.active && !bullet.friendly {
                    let dx = bullet.x - cx;
                    let dy = bullet.y - cy;
                    if dx * dx + dy * dy < 160.0 * 160.0 {
                        bullet.active = false;
                    }
                }
            }
            self.burst(cx, cy, 28, 0);
        }

        self.player = p;
        self.update_enemies(dt);
        self.update_bullets(dt);

        let player_rect = self.player.rect;
        let invulnerable = self.player.invuln > 0.0;
        let enemy_rects: Vec<Rect> = self.enemies.iter().map(|e| e.rect).collect();
        let contact = enemy_rects.iter().any(|rect| player_rect.overlaps(*rect));
        if contact && !invulnerable {
            self.damage_player(1);
        }

        if self.enemies.iter().all(|e| e.hp <= 0) {
            self.finish_run(true);
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let player = self.player.clone();
        let time = self.time;
        let mut spawns: Vec<(f32, f32, f32, f32)> = Vec::new();

        for enemy in &mut self.enemies {
            if enemy.hp <= 0 {
                continue;
            }
            match enemy.kind {
                EnemyKind::Drone => {
                    if enemy.rect.x < 130.0 || enemy.rect.x > 520.0 {
                        enemy.dir *= -1.0;
                    }
                    enemy.rect.x = (enemy.rect.x + enemy.dir * 38.0 * dt).clamp(130.0, 520.0);
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        let dx = player.rect.x - enemy.rect.x;
                        let dy = player.rect.y + 12.0 - (enemy.rect.y + 14.0);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        spawns.push((
                            enemy.rect.x + 14.0,
                            enemy.rect.y + 14.0,
                            dx / len * 190.0,
                            dy / len * 190.0,
                        ));
                        enemy.fire_timer = 1.5;
                    }
                }
                EnemyKind::Wraith => {
                    let dx = player.rect.x - enemy.rect.x;
                    let dy = player.rect.y - enemy.rect.y;
                    let len = (dx * dx + dy * dy).sqrt().max(1.0);
                    enemy.rect.x += dx / len * 58.0 * dt;
                    enemy.rect.y += dy / len * 58.0 * dt;
                    enemy.phase += dt * 4.0;
                }
                EnemyKind::Elite => {
                    enemy.phase += dt * 2.0;
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        for i in 0..8 {
                            let angle = i as f32 * std::f32::consts::TAU / 8.0 + time * 0.2;
                            spawns.push((
                                enemy.rect.x + 32.0,
                                enemy.rect.y + 32.0,
                                angle.cos() * 170.0,
                                angle.sin() * 170.0,
                            ));
                        }
                        enemy.fire_timer = 2.2;
                    }
                }
            }
        }

        for (x, y, vx, vy) in spawns {
            self.spawn_bullet(x, y, vx, vy, false);
        }
    }

    fn update_bullets(&mut self, dt: f32) {
        let player_rect = self.player.rect;
        let invulnerable = self.player.invuln > 0.0;
        let mut hits: Vec<usize> = Vec::new();
        let mut bursts: Vec<(f32, f32, usize, u8)> = Vec::new();
        let mut player_hit = false;

        for bullet in &mut self.bullets {
            if !bullet.active {
                continue;
            }
            bullet.x += bullet.vx * dt;
            bullet.y += bullet.vy * dt;
            bullet.life -= dt;
            if bullet.life <= 0.0 || bullet.x < -8.0 || bullet.x > SCREEN_W as f32 + 8.0
                || bullet.y < -8.0 || bullet.y > SCREEN_H as f32 + 8.0
            {
                bullet.active = false;
                continue;
            }
            let br = Rect::new(bullet.x - 3.0, bullet.y - 3.0, 6.0, 6.0);
            if bullet.friendly {
                if let Some(index) = self.enemies.iter().position(|e| e.hp > 0 && br.overlaps(e.rect)) {
                    bullet.active = false;
                    hits.push(index);
                    bursts.push((bullet.x, bullet.y, 4, 3));
                }
            } else if br.overlaps(player_rect) && !invulnerable {
                bullet.active = false;
                player_hit = true;
            }
        }

        for index in hits {
            let enemy = &mut self.enemies[index];
            if enemy.hp <= 0 {
                continue;
            }
            enemy.hp -= 1;
            if enemy.hp <= 0 {
                self.kills += 1;
                bursts.push((
                    enemy.rect.x + enemy.rect.w / 2.0,
                    enemy.rect.y + enemy.rect.h / 2.0,
                    14,
                    1,
                ));
            }
        }

        for (x, y, count, color) in bursts {
            self.burst(x, y, count, color);
        }

        if player_hit {
            self.damage_player(1);
        }
    }

    fn damage_player(&mut self, amount: i32) {
        if self.player.invuln > 0.0 {
            return;
        }
        if self.player.shield > 0 {
            self.player.shield = (self.player.shield - amount).max(0);
        } else {
            self.player.hp -= amount;
        }
        self.player.invuln = 0.75;
        self.player.vx = -self.player.facing * 120.0;
        self.player.vy = -140.0;
        self.burst(self.player.rect.x + 10.0, self.player.rect.y + 16.0, 10, 4);
        if self.player.hp <= 0 {
            self.finish_run(false);
        }
    }

    fn finish_run(&mut self, cleared: bool) {
        self.cleared = cleared;
        self.echoes_gained = self.kills * 3 + if cleared { 10 } else { 2 };
        self.save.echoes += self.echoes_gained;
        self.save.runs += 1;
        self.scene = Scene::Settlement;
    }

    fn spawn_bullet(&mut self, x: f32, y: f32, vx: f32, vy: f32, friendly: bool) {
        if let Some(slot) = self.bullets.iter_mut().find(|b| !b.active) {
            *slot = Bullet { active: true, x, y, vx, vy, life: 2.5, friendly };
            return;
        }
        if self.bullets.len() < MAX_BULLETS {
            self.bullets.push(Bullet { active: true, x, y, vx, vy, life: 2.5, friendly });
        }
    }

    fn burst(&mut self, x: f32, y: f32, count: usize, color: u8) {
        for _ in 0..count {
            if self.particles.len() >= MAX_PARTICLES {
                break;
            }
            let angle = self.next_rand() * std::f32::consts::TAU;
            let speed = 40.0 + self.next_rand() * 110.0;
            let life = 0.25 + self.next_rand() * 0.35;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                life,
                color,
            });
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for particle in &mut self.particles {
            particle.x += particle.vx * dt;
            particle.y += particle.vy * dt;
            particle.vy += 120.0 * dt;
            particle.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn station_confirm_starts_run() {
        let mut game = Game::new(SaveData::default());
        game.update(0.016, InputState { confirm: true, ..InputState::default() });
        assert_eq!(game.scene, Scene::Combat);
        assert_eq!(game.enemies.len(), 3);
    }

    #[test]
    fn player_stays_in_screen_bounds() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        for _ in 0..120 {
            game.update(1.0 / 60.0, InputState { left: true, ..InputState::default() });
        }
        assert!(game.player.rect.x >= 0.0);
    }

    #[test]
    fn bullets_are_pooled_within_budget() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        for _ in 0..400 {
            game.spawn_bullet(100.0, 100.0, 1.0, 0.0, true);
        }
        assert!(game.bullets.len() <= MAX_BULLETS);
    }

    #[test]
    fn killing_all_enemies_settles_run() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        for enemy in &mut game.enemies {
            enemy.hp = 0;
        }
        game.update(1.0 / 60.0, InputState::default());
        assert_eq!(game.scene, Scene::Settlement);
        assert!(game.echoes_gained >= 10);
    }

    #[test]
    fn rect_overlap_is_symmetric() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert!(a.overlaps(b) && b.overlaps(a));
    }
}
