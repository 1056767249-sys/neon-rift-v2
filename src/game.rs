use crate::save::SaveData;

pub const SCREEN_W: i32 = 640;
pub const SCREEN_H: i32 = 480;
pub const MAX_BULLETS: usize = 160;
pub const MAX_PARTICLES: usize = 260;
pub const ROOM_COUNT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }
}

pub fn gate_rect() -> Rect {
    Rect::new(600.0, 352.0, 24.0, 72.0)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputState {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub up_pressed: bool,
    pub down_pressed: bool,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponKind {
    Pulse,
    Scatter,
    Rail,
}

impl WeaponKind {
    pub fn label(self) -> &'static str {
        match self {
            WeaponKind::Pulse => "PULSE PISTOL",
            WeaponKind::Scatter => "SCATTER ARRAY",
            WeaponKind::Rail => "RAIL LANCE",
        }
    }

    fn cooldown(self) -> f32 {
        match self {
            WeaponKind::Pulse => 0.16,
            WeaponKind::Scatter => 0.34,
            WeaponKind::Rail => 0.50,
        }
    }

    fn speed(self) -> f32 {
        match self {
            WeaponKind::Pulse => 430.0,
            WeaponKind::Scatter => 360.0,
            WeaponKind::Rail => 560.0,
        }
    }

    fn damage_bonus(self) -> i32 {
        match self {
            WeaponKind::Pulse | WeaponKind::Scatter => 0,
            WeaponKind::Rail => 1,
        }
    }

    fn offsets(self) -> &'static [f32] {
        match self {
            WeaponKind::Pulse => &[0.0],
            WeaponKind::Scatter => &[-0.20, 0.0, 0.20],
            WeaponKind::Rail => &[0.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationChoice {
    EnterRift,
    Vitality,
    Damage,
    Dash,
}

impl StationChoice {
    pub fn all() -> [StationChoice; 4] {
        [
            StationChoice::EnterRift,
            StationChoice::Vitality,
            StationChoice::Damage,
            StationChoice::Dash,
        ]
    }

    fn index(self) -> usize {
        match self {
            StationChoice::EnterRift => 0,
            StationChoice::Vitality => 1,
            StationChoice::Damage => 2,
            StationChoice::Dash => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StationChoice::EnterRift => "ENTER THE RIFT",
            StationChoice::Vitality => "VITALITY +1",
            StationChoice::Damage => "DAMAGE +1",
            StationChoice::Dash => "DASH COOLDOWN -0.08",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub max_hp: i32,
    pub fire_timer: f32,
    pub phase: f32,
    pub dir: f32,
    pub hit_flash: f32,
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
            max_hp: hp,
            fire_timer: 1.0,
            phase: 0.0,
            dir: -1.0,
            hit_flash: 0.0,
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
    pub damage: i32,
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
            damage: 1,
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
pub struct Pickup {
    pub active: bool,
    pub kind: WeaponKind,
    pub rect: Rect,
    pub phase: f32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub rect: Rect,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub shield: i32,
    pub on_ground: bool,
    pub facing: f32,
    pub aim_x: f32,
    pub aim_y: f32,
    pub invuln: f32,
    pub dash_cd: f32,
    pub dash_cd_max: f32,
    pub dash_time: f32,
    pub skill_cd: f32,
    pub fire_cd: f32,
    pub damage: i32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            rect: Rect::new(64.0, 360.0, 20.0, 34.0),
            vx: 0.0,
            vy: 0.0,
            hp: 5,
            max_hp: 5,
            shield: 2,
            on_ground: false,
            facing: 1.0,
            aim_x: 1.0,
            aim_y: 0.0,
            invuln: 0.0,
            dash_cd: 0.0,
            dash_cd_max: 0.9,
            dash_time: 0.0,
            skill_cd: 0.0,
            fire_cd: 0.0,
            damage: 1,
        }
    }
}

impl Player {
    fn from_save(save: &SaveData) -> Self {
        let mut p = Player::default();
        p.max_hp = 5 + save.vitality as i32;
        p.hp = p.max_hp;
        p.damage = 1 + save.damage as i32;
        p.dash_cd_max = (0.9 - 0.08 * save.dash as f32).max(0.5);
        p
    }
}

struct RoomDef {
    name: &'static str,
    platforms: Vec<Rect>,
    enemies: Vec<(EnemyKind, f32, f32)>,
    pickup: Option<(WeaponKind, f32, f32)>,
}

fn room_def(index: usize) -> RoomDef {
    match index {
        0 => RoomDef {
            name: "NEON STREET",
            platforms: vec![
                Rect::new(0.0, 424.0, 640.0, 56.0),
                Rect::new(160.0, 344.0, 150.0, 16.0),
                Rect::new(400.0, 300.0, 124.0, 16.0),
            ],
            enemies: vec![
                (EnemyKind::Drone, 210.0, 396.0),
                (EnemyKind::Drone, 470.0, 396.0),
                (EnemyKind::Wraith, 350.0, 304.0),
            ],
            pickup: Some((WeaponKind::Scatter, 414.0, 274.0)),
        },
        1 => RoomDef {
            name: "LATTICE",
            platforms: vec![
                Rect::new(0.0, 424.0, 640.0, 56.0),
                Rect::new(96.0, 348.0, 140.0, 16.0),
                Rect::new(300.0, 286.0, 140.0, 16.0),
                Rect::new(492.0, 344.0, 110.0, 16.0),
            ],
            enemies: vec![
                (EnemyKind::Drone, 180.0, 396.0),
                (EnemyKind::Wraith, 300.0, 236.0),
                (EnemyKind::Wraith, 500.0, 244.0),
                (EnemyKind::Drone, 430.0, 396.0),
            ],
            pickup: Some((WeaponKind::Rail, 350.0, 246.0)),
        },
        _ => RoomDef {
            name: "CORE CHAMBER",
            platforms: vec![
                Rect::new(0.0, 424.0, 640.0, 56.0),
                Rect::new(140.0, 340.0, 130.0, 16.0),
                Rect::new(360.0, 300.0, 140.0, 16.0),
            ],
            enemies: vec![
                (EnemyKind::Elite, 500.0, 336.0),
                (EnemyKind::Drone, 190.0, 396.0),
                (EnemyKind::Wraith, 290.0, 238.0),
            ],
            pickup: None,
        },
    }
}

pub struct Game {
    pub scene: Scene,
    pub paused_from: Scene,
    pub cleared: bool,
    pub room_index: usize,
    pub rooms_cleared: usize,
    pub room_cleared: bool,
    pub gate_open: bool,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub particles: Vec<Particle>,
    pub pickups: Vec<Pickup>,
    pub platforms: Vec<Rect>,
    pub weapon: WeaponKind,
    pub time: f32,
    pub kills: u32,
    pub echoes_gained: u32,
    pub station_choice: StationChoice,
    pub toast: String,
    pub toast_timer: f32,
    pub save_dirty: bool,
    pub save: SaveData,
    rng: u64,
}

impl Game {
    pub fn new(save: SaveData) -> Self {
        let mut game = Self {
            scene: Scene::Station,
            paused_from: Scene::Combat,
            cleared: false,
            room_index: 0,
            rooms_cleared: 0,
            room_cleared: false,
            gate_open: false,
            player: Player::from_save(&save),
            enemies: Vec::new(),
            bullets: Vec::new(),
            particles: Vec::new(),
            pickups: Vec::new(),
            platforms: Vec::new(),
            weapon: WeaponKind::Pulse,
            time: 0.0,
            kills: 0,
            echoes_gained: 0,
            station_choice: StationChoice::EnterRift,
            toast: String::new(),
            toast_timer: 0.0,
            save_dirty: false,
            save,
            rng: 0x2545_F491_4F6C_DD1D,
        };
        game.load_room(0);
        game
    }

    pub fn room_name(&self) -> &'static str {
        room_def(self.room_index.min(ROOM_COUNT - 1)).name
    }

    fn next_rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / 65535.0
    }

    fn load_room(&mut self, index: usize) {
        let def = room_def(index);
        self.room_index = index;
        self.platforms = def.platforms.to_vec();
        self.enemies = def
            .enemies
            .iter()
            .map(|(kind, x, y)| Enemy::new(*kind, *x, *y))
            .collect();
        self.pickups = def
            .pickup
            .into_iter()
            .map(|(kind, x, y)| Pickup {
                active: true,
                kind,
                rect: Rect::new(x, y, 18.0, 18.0),
                phase: 0.0,
            })
            .collect();
        self.bullets.clear();
        self.particles.clear();
        self.gate_open = false;
        self.room_cleared = false;
        self.player.rect.x = 64.0;
        self.player.rect.y = 360.0;
        self.player.vx = 0.0;
        self.player.vy = 0.0;
        self.player.on_ground = false;
        self.player.invuln = 0.5;
    }

    pub fn start_run(&mut self) {
        self.scene = Scene::Combat;
        self.cleared = false;
        self.player = Player::from_save(&self.save);
        self.weapon = WeaponKind::Pulse;
        self.kills = 0;
        self.echoes_gained = 0;
        self.rooms_cleared = 0;
        self.toast.clear();
        self.toast_timer = 0.0;
        self.load_room(0);
    }

    pub fn update(&mut self, dt: f32, input: InputState) {
        let dt = dt.clamp(0.0, 1.0 / 30.0);
        self.time += dt;
        self.toast_timer = (self.toast_timer - dt).max(0.0);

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
            Scene::Station => self.update_station(input),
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

    fn update_station(&mut self, input: InputState) {
        let choices = StationChoice::all();
        if input.up_pressed {
            let current = self.station_choice.index();
            self.station_choice = choices[(current + choices.len() - 1) % choices.len()];
        }
        if input.down_pressed {
            let current = self.station_choice.index();
            self.station_choice = choices[(current + 1) % choices.len()];
        }
        if input.confirm {
            let choice = self.station_choice;
            if choice == StationChoice::EnterRift {
                self.start_run();
                return;
            }
            let cost = self.station_cost(choice);
            if self.save.echoes >= cost {
                self.save.echoes -= cost;
                match choice {
                    StationChoice::Vitality => self.save.vitality += 1,
                    StationChoice::Damage => self.save.damage += 1,
                    StationChoice::Dash => self.save.dash += 1,
                    StationChoice::EnterRift => {}
                }
                self.save_dirty = true;
                self.toast = "UPGRADE INSTALLED".into();
            } else {
                self.toast = "NOT ENOUGH ECHOES".into();
            }
            self.toast_timer = 2.0;
        }
    }

    pub fn upgrade_level(&self, choice: StationChoice) -> u32 {
        match choice {
            StationChoice::EnterRift => 0,
            StationChoice::Vitality => self.save.vitality,
            StationChoice::Damage => self.save.damage,
            StationChoice::Dash => self.save.dash,
        }
    }

    pub fn station_cost(&self, choice: StationChoice) -> u32 {
        if choice == StationChoice::EnterRift {
            return 0;
        }
        let level = self.upgrade_level(choice);
        if level >= 5 {
            return u32::MAX;
        }
        match choice {
            StationChoice::Vitality => 15 + 10 * level,
            StationChoice::Damage => 25 + 15 * level,
            StationChoice::Dash => 20 + 10 * level,
            StationChoice::EnterRift => 0,
        }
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
            p.dash_cd = p.dash_cd_max;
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
                let horizontal =
                    p.rect.x + p.rect.w > platform.x && p.rect.x < platform.x + platform.w;
                if horizontal && old_bottom <= platform.y + 2.0 && new_bottom >= platform.y {
                    p.rect.y = platform.y - p.rect.h;
                    p.vy = 0.0;
                    p.on_ground = true;
                    break;
                }
            }
        }

        self.player = p;

        if self.gate_open && input.confirm && self.player.rect.overlaps(gate_rect()) {
            self.advance_room();
            return;
        }

        if self.player.rect.y > SCREEN_H as f32 + 20.0 {
            self.finish_run(false);
            return;
        }

        self.fire_weapon(input);
        self.use_skill(input);

        self.update_enemies(dt);
        self.update_bullets(dt);
        self.update_pickups(dt);

        let player_rect = self.player.rect;
        let invulnerable = self.player.invuln > 0.0;
        let contact = self
            .enemies
            .iter()
            .any(|enemy| enemy.hp > 0 && player_rect.overlaps(enemy.rect));
        if contact && !invulnerable {
            self.damage_player(1);
        }

        if self.scene == Scene::Combat
            && !self.room_cleared
            && self.enemies.iter().all(|enemy| enemy.hp <= 0)
        {
            self.room_cleared = true;
            self.gate_open = true;
            self.rooms_cleared += 1;
            let gate = gate_rect();
            self.burst(gate.x + gate.w / 2.0, gate.y + gate.h / 2.0, 22, 0);
            self.toast = "ROOM CLEARED".into();
            self.toast_timer = 2.0;
        }
    }

    fn fire_weapon(&mut self, input: InputState) {
        if !input.fire || self.player.fire_cd > 0.0 {
            return;
        }
        let p = self.player.clone();
        let weapon = self.weapon;
        let len = (p.aim_x * p.aim_x + p.aim_y * p.aim_y).sqrt().max(1.0);
        let bx = p.aim_x / len;
        let by = p.aim_y / len;
        let muzzle_x = p.rect.x + 10.0 + bx * 14.0;
        let muzzle_y = p.rect.y + 16.0 + by * 14.0;
        let damage = p.damage + weapon.damage_bonus();

        for offset in weapon.offsets() {
            let cos = offset.cos();
            let sin = offset.sin();
            let vx = (bx * cos - by * sin) * weapon.speed();
            let vy = (bx * sin + by * cos) * weapon.speed();
            self.spawn_bullet(muzzle_x, muzzle_y, vx, vy, true, damage);
        }
        self.player.fire_cd = weapon.cooldown();
        self.burst(muzzle_x, muzzle_y, 2, 3);
    }

    fn use_skill(&mut self, input: InputState) {
        if !input.skill || self.player.skill_cd > 0.0 {
            return;
        }
        self.player.skill_cd = 12.0;
        let cx = self.player.rect.x + 10.0;
        let cy = self.player.rect.y + 17.0;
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

    fn advance_room(&mut self) {
        if self.room_index + 1 < ROOM_COUNT {
            let next = self.room_index + 1;
            self.load_room(next);
            self.toast = format!("ROOM {} / {}", next + 1, self.room_name());
            self.toast_timer = 2.0;
        } else {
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
            enemy.hit_flash = (enemy.hit_flash - dt).max(0.0);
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
            self.spawn_bullet(x, y, vx, vy, false, 1);
        }
    }

    fn update_bullets(&mut self, dt: f32) {
        let player_rect = self.player.rect;
        let invulnerable = self.player.invuln > 0.0;
        let mut hits: Vec<(usize, i32)> = Vec::new();
        let mut bursts: Vec<(f32, f32, usize, u8)> = Vec::new();
        let mut player_hit = false;

        for bullet in &mut self.bullets {
            if !bullet.active {
                continue;
            }
            bullet.x += bullet.vx * dt;
            bullet.y += bullet.vy * dt;
            bullet.life -= dt;
            if bullet.life <= 0.0
                || bullet.x < -8.0
                || bullet.x > SCREEN_W as f32 + 8.0
                || bullet.y < -8.0
                || bullet.y > SCREEN_H as f32 + 8.0
            {
                bullet.active = false;
                continue;
            }
            let br = Rect::new(bullet.x - 3.0, bullet.y - 3.0, 6.0, 6.0);
            if bullet.friendly {
                if let Some(index) = self
                    .enemies
                    .iter()
                    .position(|enemy| enemy.hp > 0 && br.overlaps(enemy.rect))
                {
                    bullet.active = false;
                    hits.push((index, bullet.damage));
                    bursts.push((bullet.x, bullet.y, 4, 3));
                }
            } else if br.overlaps(player_rect) && !invulnerable {
                bullet.active = false;
                player_hit = true;
            }
        }

        for (index, damage) in hits {
            let enemy = &mut self.enemies[index];
            if enemy.hp <= 0 {
                continue;
            }
            enemy.hp -= damage;
            enemy.hit_flash = 0.08;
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

    fn update_pickups(&mut self, dt: f32) {
        let mut collected: Vec<(WeaponKind, f32, f32)> = Vec::new();
        for pickup in &mut self.pickups {
            if !pickup.active {
                continue;
            }
            pickup.phase += dt * 3.0;
            if !self.player.rect.overlaps(pickup.rect) {
                continue;
            }
            pickup.active = false;
            collected.push((
                pickup.kind,
                pickup.rect.x + 9.0,
                pickup.rect.y + 9.0,
            ));
        }
        for (kind, x, y) in collected {
            self.weapon = kind;
            self.toast = format!("WEAPON: {}", kind.label());
            self.toast_timer = 2.5;
            self.burst(x, y, 18, 0);
        }
    }

    fn damage_player(&mut self, amount: i32) {
        if self.scene != Scene::Combat || self.player.invuln > 0.0 {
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
        if self.scene == Scene::Settlement {
            return;
        }
        self.cleared = cleared;
        self.echoes_gained =
            self.kills * 3 + self.rooms_cleared as u32 * 5 + if cleared { 20 } else { 0 };
        self.save.echoes += self.echoes_gained;
        self.save.runs += 1;
        self.save.best_room = self.save.best_room.max(self.rooms_cleared as u32);
        self.scene = Scene::Settlement;
        self.save_dirty = true;
    }

    fn spawn_bullet(&mut self, x: f32, y: f32, vx: f32, vy: f32, friendly: bool, damage: i32) {
        if let Some(slot) = self.bullets.iter_mut().find(|bullet| !bullet.active) {
            *slot = Bullet {
                active: true,
                x,
                y,
                vx,
                vy,
                life: 2.5,
                friendly,
                damage,
            };
            return;
        }
        if self.bullets.len() < MAX_BULLETS {
            self.bullets.push(Bullet {
                active: true,
                x,
                y,
                vx,
                vy,
                life: 2.5,
                friendly,
                damage,
            });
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
        self.particles.retain(|particle| particle.life > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_room_and_use_gate(game: &mut Game) {
        for enemy in &mut game.enemies {
            enemy.hp = 0;
        }
        game.update(1.0 / 60.0, InputState::default());
        assert!(game.gate_open);
        game.player.rect.x = 590.0;
        game.player.rect.y = 352.0;
        game.update(1.0 / 60.0, InputState { confirm: true, ..InputState::default() });
    }

    #[test]
    fn station_confirm_starts_run() {
        let mut game = Game::new(SaveData::default());
        game.update(0.016, InputState { confirm: true, ..InputState::default() });
        assert_eq!(game.scene, Scene::Combat);
        assert_eq!(game.enemies.len(), 3);
        assert_eq!(game.weapon, WeaponKind::Pulse);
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
            game.spawn_bullet(100.0, 100.0, 1.0, 0.0, true, 1);
        }
        assert!(game.bullets.len() <= MAX_BULLETS);
    }

    #[test]
    fn clearing_all_rooms_settles_run() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        for _ in 0..ROOM_COUNT {
            clear_room_and_use_gate(&mut game);
        }
        assert_eq!(game.scene, Scene::Settlement);
        assert!(game.cleared);
        assert_eq!(game.rooms_cleared, ROOM_COUNT);
        assert!(game.echoes_gained >= 35);
    }

    #[test]
    fn purchasing_vitality_applies_next_run() {
        let mut save = SaveData::default();
        save.echoes = 100;
        let mut game = Game::new(save);
        game.station_choice = StationChoice::Vitality;
        game.update(1.0 / 60.0, InputState { confirm: true, ..InputState::default() });
        assert_eq!(game.save.vitality, 1);
        assert_eq!(game.save.echoes, 85);
        assert!(game.save_dirty);
        game.start_run();
        assert_eq!(game.player.max_hp, 6);
        assert_eq!(game.player.hp, 6);
    }

    #[test]
    fn pickup_changes_weapon() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let pickup = game.pickups[0].clone();
        game.player.rect = pickup.rect;
        game.update(1.0 / 60.0, InputState::default());
        assert_eq!(game.weapon, pickup.kind);
        assert!(!game.pickups[0].active);
    }

    #[test]
    fn rect_overlap_is_symmetric() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert!(a.overlaps(b) && b.overlaps(a));
    }
}
