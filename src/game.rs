use crate::actor_frames::{ACTOR_SCALE, HERO_COUNT, HERO_NAMES};
use crate::boss_frames::{BossSheet, BOSS_COUNT, BOSS_SHEETS};
use crate::elements::{Affinity, Element, Status, CHAIN_RADIUS, CHAIN_SHARE, CHAIN_TARGETS};
use crate::loadout::{Rarity, Roll};
use crate::particles::{Fx, ParticlePool, WeatherField};
use crate::platforms::{Material, PlatformSkin};
use crate::audio::Sfx;
use crate::save::SaveData;
use crate::talents;

pub const SCREEN_W: i32 = 640;
pub const SCREEN_H: i32 = 480;
/// The fight takes place on a world twice as wide as the viewport.  Keeping
/// the viewport at 640x480 preserves the pixel-art scale and the HUD layout;
/// the camera only reveals a different slice of the room.
pub const WORLD_W: f32 = SCREEN_W as f32 * 2.0;
pub const WORLD_H: f32 = SCREEN_H as f32;
pub const MAX_BULLETS: usize = 260;
/// 888 间普通战斗房：八个主题 × 一百一十一套变体。
///
/// 策划案的生成公式是「主题 × 骨架 × 词缀 × 难度」。这里把三个乘数压进
/// 变体号：`variant % 9` 选骨架，`variant / 9 % 4` 选房间词缀，
/// `variant / 36` 选深度。888 不是随便挑的——它正好是八主题各一百一十一
/// 套，也就是九骨架 × 四词缀 × 三深度（108）再加三间只出现在最深的
/// 骨架 0-2 上的「核层」房。
pub const ROOM_COUNT: usize = 888;
/// 特别房：六类 × 二十一套变体，外加两间只在后半程抽得到的隐藏房。
pub const SPECIAL_ROOM_COUNT: usize = 128;
/// 八个主题，与 `backgrounds::BG_COUNT` 同数。
pub const THEME_COUNT: usize = 8;
/// 每个主题的变体数。
pub const VARIANTS_PER_THEME: usize = ROOM_COUNT / THEME_COUNT;
/// How many combat rooms a single run can clear at most: three fixed
/// fights, three gamble slots and the boss.  This is what the station's
/// "best" readout counts, so it is separate from the room count.
pub const MAX_ROOMS_PER_RUN: u32 = 6;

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
    Rect::new(WORLD_W - 44.0, 346.0, 34.0, 78.0)
}

/// One platform: where it sits and what it is built from.  The material
/// follows the room; the shape is rolled when the room loads, so the same
/// room never plays the same way twice.
#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub rect: Rect,
    pub skin: PlatformSkin,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputState {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub up_pressed: bool,
    pub down_pressed: bool,
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub jump: bool,
    pub fire: bool,
    pub dash: bool,
    pub skill: bool,
    pub confirm: bool,
    /// 拾取与传送门。 A 已经在跳，同一个键既跳又开门会让贴着门时一按就
    /// 起跳；这一条走 R1，菜单里的「确认」仍然是 A。
    pub interact: bool,
    /// 左摇杆，右正下正，出死区后 -1..1。 十字键给的是开关量，两条路都
    /// 汇进 `move_x`，摇杆推一半就走一半。
    pub stick: (f32, f32),
    pub pause: bool,
    /// Y on the pad / F on the keyboard toggles the reduced-effects mode.
    pub fx_toggle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// Handheld boot sequence: signal handshake, rift, wordmark.  Skippable.
    Boot,
    /// Home screen: 开始游戏 / 存档 / 设置.
    Title,
    /// 灾民临时聚集地, the shelter hub.  Its terminals open `Panel`s.
    Station,
    Combat,
    /// Three-card build choice, drawn over the room.
    Boon,
    /// Three guns on offer, using the same card overlay as 增幅.
    Weapon,
    /// Data-coin shop, drawn over the room.
    Shop,
    /// 事件房: one of four encounters, each asking a price before it pays.
    Event,
    /// 终章之后: the core asks its question and three answers are on the table.
    Ending,
    /// The answer, written out, before the settlement pays.
    Epilogue,
    Settlement,
    Paused,
}

/// A terminal in the shelter.  Panels are overlays on top of the hub (or on
/// top of the title screen for 存档 / 设置), so opening one never changes the
/// scene underneath and closing it just returns to whatever was there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    None,
    /// 二段地图：the seven-slot route, forks and the current supplies.
    Map,
    Roster,
    Talents,
    Market,
    Save,
    Options,
}

impl Panel {
    pub fn title(self) -> &'static str {
        match self {
            Panel::None => "",
            Panel::Map => "裂隙地图",
            Panel::Roster => "幸存者档案",
            Panel::Talents => "残响天赋",
            Panel::Market => "补给摊位",
            Panel::Save => "记忆档案",
            Panel::Options => "终端设置",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Panel::None => "",
            Panel::Map => "二段路线 · 七格 · 三次分叉",
            Panel::Roster => "七人七套被动与技能",
            Panel::Talents => "残响换来的永久强化",
            Panel::Market => "只对下一轮生效",
            Panel::Save => "七章档案 · 八盏灯牌 · 三个结局",
            Panel::Options => "只影响这台机器",
        }
    }
}

/// One shelter terminal: the sign over the stall, the panel behind it, and a
/// one-word tag drawn under the sign.
pub const HUB_STATIONS: [(&str, Panel, &str); 6] = [
    ("地图", Panel::Map, "路线"),
    ("角色", Panel::Roster, "档案"),
    ("天赋", Panel::Talents, "永久"),
    ("商店", Panel::Market, "补给"),
    ("档案", Panel::Save, "记忆"),
    ("设置", Panel::Options, "调校"),
];

/// How long a keeper bows when the hero walks up to the stall.  Matches the
/// four-frame `greet` track at 5 fps, so the bow lands exactly once and the
/// keeper settles back into their idle loop afterwards.
pub const HUB_GREET_LEN: f32 = 0.8;

/// 聚集地是一整条能自由走动的营地，不是一屏六格的菜单。营地宽两屏，
/// 六个摊位像霓虹深渊的据点那样挨着排成一排，镜头跟着角色滚；走到
/// 摊位跟前才会招呼你。
pub const HUB_WORLD_W: f32 = 1280.0;
/// 营地地板线：脚底就落在这条线上。
pub const HUB_FLOOR_Y: f32 = 424.0;
/// 第一个摊位（地图）的中心，其余每隔 `HUB_STALL_GAP` 一个。摊位背板
/// 宽 80 px，148 px 的中心距只留下 68 px 的过道，六家挨着才像一条营地
/// 街，而不是散在三屏空地上。
pub const HUB_STALL_X0: f32 = 112.0;
pub const HUB_STALL_GAP: f32 = 148.0;
/// 站在摊位中心左侧多远处说话：柜台正中是招牌与摊主，主角站在柜台左
/// 半边，两个人才不会叠在一起。
pub const HUB_TALK_SPOT: f32 = 24.0;
/// 站在说话点两侧多近才算「到了柜台前」。
pub const HUB_REACH: f32 = 30.0;
/// 营地里散步的速度；不冲刺、不战斗，就是随便走走。
pub const HUB_WALK_SPEED: f32 = 185.0;
/// 营地两端留出的边距，角色不会走出木台。
pub const HUB_MARGIN: f32 = 30.0;
/// 营地右端的休息帐篷与左端的篝火：摊位排紧之后，装饰挪到两头，中间
/// 的过道留给自由走动。
pub const HUB_TENT_X: f32 = 1070.0;
pub const HUB_FIRE_X: f32 = 36.0;

pub fn hub_stall_x(index: usize) -> f32 {
    HUB_STALL_X0 + index as f32 * HUB_STALL_GAP
}

/// 这一家柜台前主角站的位置（摊位中心往左半步）。
pub fn hub_stall_spot(index: usize) -> f32 {
    hub_stall_x(index) - HUB_TALK_SPOT
}

/// 营地的横向镜头：角色大致居中，走到两端时停住，不露出营地外的空白。
pub fn hub_camera(hero_x: f32) -> f32 {
    (hero_x - 320.0).clamp(0.0, HUB_WORLD_W - 640.0)
}

/// How long the boot animation runs before the title fades in.
pub const BOOT_LEN: f32 = 3.4;

/// Three shelter supplies, bought with echoes and consumed by the next run.
pub const KIT_COUNT: usize = 3;
pub const KIT_STOCK_MAX: u32 = 3;

pub fn kit_name(index: usize) -> &'static str {
    match index {
        0 => "护盾电池",
        1 => "备用弹匣",
        _ => "应急口粮",
    }
}

pub fn kit_effect(index: usize) -> &'static str {
    match index {
        0 => "出发时护盾 +1",
        1 => "出发时数据币 +15",
        _ => "出发时生命上限 +1",
    }
}

pub fn kit_cost(index: usize) -> u32 {
    match index {
        0 => 30,
        1 => 18,
        _ => 24,
    }
}

/// 设置面板里那一行显示方式的值。存的是一个 u8，读出来的是玩家看得懂
/// 的两个字；写死成两档是因为再多一档就要解释"为什么窗口比屏幕小"。
pub fn window_label(mode: u8) -> &'static str {
    if mode == 1 {
        "全屏"
    } else {
        "窗口"
    }
}

/// 设置面板要不要「显示方式」那一行。
///
/// 掌机的屏固定 640×480，窗口和全屏是同一件事，摆一个按下去没有反应的
/// 开关只会让人以为是坏了。桌面构建里这行照旧存在。
pub const HAS_DISPLAY_TOGGLE: bool = !cfg!(feature = "gizlet-os");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WeaponKind {
    Pulse = 0,
    Scatter = 1,
    Rail = 2,
    Triple = 3,
    Storm = 4,
    Siege = 5,
    Edge = 6,
    Ring = 7,
    Orb = 8,
    Beacon = 9,
    Trigger = 10,
    TwinPulse = 11,
    Nail = 12,
    Buzz = 13,
    Grit = 14,
    Shard = 15,
    Lance = 16,
    Slug = 17,
    Dart = 18,
    Meteor = 19,
    Grenade = 20,
    Frost = 21,
    Arc = 22,
    Bead = 23,
    Coil = 24,
    Prism = 25,
    Tendril = 26,
    TwinBlade = 27,
    Plasma = 28,
    Singularity = 29,
    Flare = 30,
    Neutron = 31,
    Shardlet = 32,
    Lens = 33,
    Ray = 34,
    Crystal = 35,
}

/// One row of the weapon table.  Everything that differs between guns lives
/// here, so adding a weapon never means touching the firing code.
pub struct WeaponSpec {
    pub label: &'static str,
    pub cooldown: f32,
    pub speed: f32,
    pub damage: i32,
    /// Fan angles, in radians, one bullet per entry.
    pub offsets: &'static [f32],
    /// How the projectile is drawn - see `src/bullets.rs`.
    pub style: u8,
    /// Which weapon sprite the pickup and the HUD show.  Ten sprites are
    /// available, so guns of the same family share one.
    pub icon: u8,
    /// The colour this gun is marked with.  Thirty-six guns share ten icons,
    /// so the colour is what tells two pickups apart on the floor.
    pub accent: (u8, u8, u8),
}

impl WeaponKind {
    pub const ALL: [WeaponKind; 36] = [
        WeaponKind::Pulse,
        WeaponKind::Scatter,
        WeaponKind::Rail,
        WeaponKind::Triple,
        WeaponKind::Storm,
        WeaponKind::Siege,
        WeaponKind::Edge,
        WeaponKind::Ring,
        WeaponKind::Orb,
        WeaponKind::Beacon,
        WeaponKind::Trigger,
        WeaponKind::TwinPulse,
        WeaponKind::Nail,
        WeaponKind::Buzz,
        WeaponKind::Grit,
        WeaponKind::Shard,
        WeaponKind::Lance,
        WeaponKind::Slug,
        WeaponKind::Dart,
        WeaponKind::Meteor,
        WeaponKind::Grenade,
        WeaponKind::Frost,
        WeaponKind::Arc,
        WeaponKind::Bead,
        WeaponKind::Coil,
        WeaponKind::Prism,
        WeaponKind::Tendril,
        WeaponKind::TwinBlade,
        WeaponKind::Plasma,
        WeaponKind::Singularity,
        WeaponKind::Flare,
        WeaponKind::Neutron,
        WeaponKind::Shardlet,
        WeaponKind::Lens,
        WeaponKind::Ray,
        WeaponKind::Crystal,
    ];

    /// The weapon's place in the table.  The enum carries the number itself,
    /// so the index can never drift away from the discriminant.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn spec(self) -> &'static WeaponSpec {
        &WEAPONS[self.index()]
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }

    pub fn style(self) -> u8 {
        self.spec().style
    }

    /// The weapon sprite this gun shows in the world and in the HUD.
    pub fn icon(self) -> u8 {
        self.spec().icon
    }

    /// The colour this gun is marked with.
    pub fn accent(self) -> (u8, u8, u8) {
        self.spec().accent
    }

    fn cooldown(self) -> f32 {
        self.spec().cooldown
    }

    fn speed(self) -> f32 {
        self.spec().speed
    }

    pub fn damage_bonus(self) -> i32 {
        self.spec().damage
    }

    fn offsets(self) -> &'static [f32] {
        self.spec().offsets
    }
}

/// Style tag for hostile projectiles; out of range on purpose so it never
/// collides with a weapon style.
pub const ENEMY_STYLE: u8 = 255;

/// Indexed by `WeaponKind::index`, so keep the order in sync with the enum.
pub static WEAPONS: [WeaponSpec; 36] = [
    WeaponSpec {
        label: "脉冲手枪",
        cooldown: 0.16,
        speed: 430.0,
        damage: 0,
        offsets: &[0.0],
        style: 0,
        icon: 0,
        accent: (40, 224, 208),
    },
    WeaponSpec {
        label: "霓虹霰弹",
        cooldown: 0.36,
        speed: 350.0,
        damage: 0,
        offsets: &[-0.22, -0.07, 0.07, 0.22],
        style: 1,
        icon: 1,
        accent: (168, 255, 62),
    },
    WeaponSpec {
        label: "穿甲长枪",
        cooldown: 0.5,
        speed: 620.0,
        damage: 1,
        offsets: &[0.0],
        style: 2,
        icon: 2,
        accent: (255, 230, 102),
    },
    WeaponSpec {
        label: "三联重炮",
        cooldown: 0.46,
        speed: 330.0,
        damage: 1,
        offsets: &[-0.10, 0.0, 0.10],
        style: 3,
        icon: 5,
        accent: (255, 154, 60),
    },
    WeaponSpec {
        label: "紫电风暴",
        cooldown: 0.09,
        speed: 470.0,
        damage: 0,
        offsets: &[0.0],
        style: 4,
        icon: 4,
        accent: (217, 59, 255),
    },
    WeaponSpec {
        label: "裂地重炮",
        cooldown: 0.64,
        speed: 290.0,
        damage: 2,
        offsets: &[-0.07, 0.07],
        style: 5,
        icon: 3,
        accent: (255, 59, 92),
    },
    WeaponSpec {
        label: "幻光刃",
        cooldown: 0.26,
        speed: 400.0,
        damage: 1,
        offsets: &[0.0],
        style: 6,
        icon: 6,
        accent: (224, 122, 255),
    },
    WeaponSpec {
        label: "回旋环刃",
        cooldown: 0.4,
        speed: 380.0,
        damage: 1,
        offsets: &[0.0],
        style: 7,
        icon: 6,
        accent: (96, 216, 255),
    },
    WeaponSpec {
        label: "磁轨球",
        cooldown: 0.55,
        speed: 310.0,
        damage: 1,
        offsets: &[0.0],
        style: 8,
        icon: 7,
        accent: (200, 96, 255),
    },
    WeaponSpec {
        label: "相位光塔",
        cooldown: 0.3,
        speed: 470.0,
        damage: 0,
        offsets: &[0.0],
        style: 9,
        icon: 9,
        accent: (122, 255, 208),
    },
    WeaponSpec {
        label: "铆钉连射",
        cooldown: 0.13,
        speed: 500.0,
        damage: 0,
        offsets: &[0.0],
        style: 10,
        icon: 0,
        accent: (255, 192, 64),
    },
    WeaponSpec {
        label: "双持脉冲",
        cooldown: 0.21,
        speed: 460.0,
        damage: 0,
        offsets: &[-0.06, 0.06],
        style: 11,
        icon: 0,
        accent: (80, 255, 160),
    },
    WeaponSpec {
        label: "钉刺弹",
        cooldown: 0.23,
        speed: 540.0,
        damage: 1,
        offsets: &[0.0],
        style: 12,
        icon: 0,
        accent: (255, 138, 48),
    },
    WeaponSpec {
        label: "蜂鸣飞弹",
        cooldown: 0.19,
        speed: 500.0,
        damage: 0,
        offsets: &[0.0],
        style: 13,
        icon: 0,
        accent: (192, 255, 80),
    },
    WeaponSpec {
        label: "铁砂倾泻",
        cooldown: 0.44,
        speed: 320.0,
        damage: 0,
        offsets: &[-0.34, -0.17, 0.0, 0.17, 0.34],
        style: 14,
        icon: 1,
        accent: (216, 80, 64),
    },
    WeaponSpec {
        label: "破片霰铳",
        cooldown: 0.38,
        speed: 380.0,
        damage: 1,
        offsets: &[-0.20, -0.07, 0.07, 0.20],
        style: 15,
        icon: 1,
        accent: (138, 255, 138),
    },
    WeaponSpec {
        label: "光矛透甲",
        cooldown: 0.58,
        speed: 700.0,
        damage: 1,
        offsets: &[0.0],
        style: 16,
        icon: 2,
        accent: (255, 216, 32),
    },
    WeaponSpec {
        label: "铬合金弹头",
        cooldown: 0.5,
        speed: 600.0,
        damage: 2,
        offsets: &[0.0],
        style: 17,
        icon: 2,
        accent: (144, 192, 224),
    },
    WeaponSpec {
        label: "曲速飞镖",
        cooldown: 0.32,
        speed: 660.0,
        damage: 1,
        offsets: &[0.0],
        style: 18,
        icon: 2,
        accent: (255, 96, 208),
    },
    WeaponSpec {
        label: "陨石核",
        cooldown: 0.74,
        speed: 250.0,
        damage: 3,
        offsets: &[0.0],
        style: 19,
        icon: 3,
        accent: (255, 112, 40),
    },
    WeaponSpec {
        label: "裂地榴炮",
        cooldown: 0.66,
        speed: 280.0,
        damage: 2,
        offsets: &[-0.10, 0.10],
        style: 20,
        icon: 3,
        accent: (224, 64, 32),
    },
    WeaponSpec {
        label: "液氮弹丸",
        cooldown: 0.44,
        speed: 350.0,
        damage: 1,
        offsets: &[0.0],
        style: 21,
        icon: 5,
        accent: (176, 240, 255),
    },
    WeaponSpec {
        label: "电弧穿刺",
        cooldown: 0.11,
        speed: 530.0,
        damage: 0,
        offsets: &[0.0],
        style: 22,
        icon: 4,
        accent: (64, 255, 240),
    },
    WeaponSpec {
        label: "离子串珠",
        cooldown: 0.14,
        speed: 510.0,
        damage: 0,
        offsets: &[0.0],
        style: 23,
        icon: 4,
        accent: (255, 80, 160),
    },
    WeaponSpec {
        label: "磁暴线圈",
        cooldown: 0.28,
        speed: 450.0,
        damage: 1,
        offsets: &[0.0],
        style: 24,
        icon: 4,
        accent: (112, 255, 112),
    },
    WeaponSpec {
        label: "闪耀棱镜",
        cooldown: 0.24,
        speed: 440.0,
        damage: 1,
        offsets: &[0.0],
        style: 25,
        icon: 6,
        accent: (176, 128, 255),
    },
    WeaponSpec {
        label: "虚空触须",
        cooldown: 0.3,
        speed: 390.0,
        damage: 1,
        offsets: &[0.0],
        style: 26,
        icon: 6,
        accent: (96, 48, 160),
    },
    WeaponSpec {
        label: "双生刃",
        cooldown: 0.22,
        speed: 430.0,
        damage: 1,
        offsets: &[-0.12, 0.12],
        style: 27,
        icon: 8,
        accent: (96, 255, 208),
    },
    WeaponSpec {
        label: "电浆球",
        cooldown: 0.52,
        speed: 330.0,
        damage: 1,
        offsets: &[0.0],
        style: 28,
        icon: 7,
        accent: (80, 208, 255),
    },
    WeaponSpec {
        label: "黑洞核",
        cooldown: 0.62,
        speed: 290.0,
        damage: 2,
        offsets: &[0.0],
        style: 29,
        icon: 7,
        accent: (160, 64, 255),
    },
    WeaponSpec {
        label: "太阳耀斑",
        cooldown: 0.48,
        speed: 350.0,
        damage: 2,
        offsets: &[0.0],
        style: 30,
        icon: 7,
        accent: (255, 208, 64),
    },
    WeaponSpec {
        label: "中子脉冲",
        cooldown: 0.4,
        speed: 370.0,
        damage: 1,
        offsets: &[0.0],
        style: 31,
        icon: 7,
        accent: (160, 255, 96),
    },
    WeaponSpec {
        label: "虚空裂片",
        cooldown: 0.36,
        speed: 360.0,
        damage: 1,
        offsets: &[0.0],
        style: 32,
        icon: 8,
        accent: (208, 64, 144),
    },
    WeaponSpec {
        label: "光棱透镜",
        cooldown: 0.2,
        speed: 580.0,
        damage: 0,
        offsets: &[0.0],
        style: 33,
        icon: 9,
        accent: (128, 255, 255),
    },
    WeaponSpec {
        label: "持续射线",
        cooldown: 0.17,
        speed: 640.0,
        damage: 0,
        offsets: &[0.0],
        style: 34,
        icon: 9,
        accent: (96, 255, 128),
    },
    WeaponSpec {
        label: "棱晶穿透",
        cooldown: 0.27,
        speed: 560.0,
        damage: 1,
        offsets: &[0.0],
        style: 35,
        icon: 9,
        accent: (255, 160, 224),
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum StationChoice {
    EnterRift,
    Vitality,
    Damage,
    Dash,
}

impl StationChoice {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            StationChoice::EnterRift => "进入裂隙",
            StationChoice::Vitality => "生命上限 +1",
            StationChoice::Damage => "伤害 +1",
            StationChoice::Dash => "闪避冷却 -8%",
        }
    }
}

/// Seven floor drops.  Each one is a small, single-purpose reward: none of them
/// changes the weapon, so picking loot up never hides the gun you are holding.
/// The egg is the exception in spirit — it does not pay immediately, it rides
/// behind you until a cleared room hatches it into a combat pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    /// Blue pad: skill and dash come back instantly.
    Pad,
    /// Violet shard: straight echoes.
    Shard,
    /// Datacard: permanent +1 damage for this run.
    Card,
    /// Medkit: restores health.
    Medkit,
    /// Shield cell: refills the shield layer.
    Cell,
    /// Meltdown disc: a room-wide shock that damages everything on screen.
    Meltdown,
    /// Pet egg: hatches on a cleared room into one of six combat pets.
    Egg,
}

impl DropKind {
    #[allow(dead_code)]
    pub const ALL: [DropKind; 7] = [
        DropKind::Pad,
        DropKind::Shard,
        DropKind::Card,
        DropKind::Medkit,
        DropKind::Cell,
        DropKind::Meltdown,
        DropKind::Egg,
    ];

    pub fn index(self) -> usize {
        match self {
            DropKind::Pad => 0,
            DropKind::Shard => 1,
            DropKind::Card => 2,
            DropKind::Medkit => 3,
            DropKind::Cell => 4,
            DropKind::Meltdown => 5,
            DropKind::Egg => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DropKind::Pad => "能量垫",
            DropKind::Shard => "晶核",
            DropKind::Card => "数据卡",
            DropKind::Medkit => "急救包",
            DropKind::Cell => "护盾电池",
            DropKind::Meltdown => "熔核",
            DropKind::Egg => "宠物蛋",
        }
    }

    /// Halo colour, so the six drops read apart at 21 px on a dark floor.
    pub fn glow(self) -> (u8, u8, u8) {
        match self {
            DropKind::Pad => (32, 224, 236),
            DropKind::Shard => (168, 108, 255),
            DropKind::Card => (150, 210, 255),
            DropKind::Medkit => (255, 92, 110),
            DropKind::Cell => (56, 168, 255),
            DropKind::Meltdown => (255, 156, 56),
            DropKind::Egg => (255, 232, 148),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Drop {
    pub active: bool,
    pub kind: DropKind,
    pub rect: Rect,
    pub phase: f32,
}

impl Drop {
    pub fn new(kind: DropKind, x: f32, y: f32) -> Self {
        Self {
            active: true,
            kind,
            rect: Rect::new(x, y, 26.0, 26.0),
            phase: 0.0,
        }
    }
}

/// A run walks a seven-slot route with three forks.  Two forks are rests, one
/// is a gamble, and the last slot is always the boss: the shape of a run is
/// decided while playing instead of being a fixed table.
pub const NODE_COUNT: usize = 7;
/// How long the chapter card stays up on entering a room.
pub const CHAPTER_CARD_TIME: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// Timed waves of trash plus two elites on the last wave.
    Combat,
    /// Three-way build choice.
    Boon,
    /// Spend data coins.
    Shop,
    /// Short, mean waves paid at double, with the shield stripped on entry.
    Risk,
    /// Three elites and a small escort, as the run's climax.
    Elite,
    /// One boss, one gauge, and the run's last door.
    Boss,
    /// Pick one of three guns and swap it for the current one.
    Weapon,
    /// Immediate payout: coins, health and shield.
    Reward,
    /// A combat room with a rule: no damage, no skill, or a timer.
    Trial,
    /// A quiet encounter with a choice and a consequence.
    Event,
    /// A stronger boon that also takes something away.
    Curse,
    /// A vault of drops, guarded by a short wave.
    Vault,
}

impl NodeKind {
    pub fn is_combat(self) -> bool {
        matches!(
            self,
            NodeKind::Combat
                | NodeKind::Risk
                | NodeKind::Elite
                | NodeKind::Boss
                | NodeKind::Trial
                | NodeKind::Vault
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            NodeKind::Combat => "战斗节点",
            NodeKind::Boon => "增幅节点",
            NodeKind::Shop => "补给站",
            NodeKind::Risk => "风险节点",
            NodeKind::Elite => "精英节点",
            NodeKind::Boss => "首领节点",
            NodeKind::Weapon => "武器房",
            NodeKind::Reward => "奖励房",
            NodeKind::Trial => "试炼房",
            NodeKind::Event => "事件房",
            NodeKind::Curse => "诅咒房",
            NodeKind::Vault => "藏宝房",
        }
    }

    /// Special rooms share the existing three overlays instead of each
    /// owning a scene of its own.  Kept for route tooling and tests.
    #[allow(dead_code)]
    pub fn overlay(self) -> &'static str {
        match self {
            NodeKind::Boon | NodeKind::Curse | NodeKind::Weapon => "cards",
            NodeKind::Shop | NodeKind::Event => "shop",
            _ => "combat",
        }
    }
}

/// In-run build pieces.  Every one is read at the point of use (firing,
/// movement, damage), so stacking never needs a resolve pass.  Sixty cards
/// are grouped into eight effect families; a card contributes its potency
/// per level to its family total, and gameplay reads the total.
pub const BOON_COUNT: usize = 60;

/// The eight things a boon can actually change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoonFamily {
    Power,
    Rapid,
    Split,
    Pierce,
    Crit,
    Leech,
    Aegis,
    Sprint,
}

/// A threshold inside a family.  Points come from the cards themselves, so a
/// player who keeps picking the same family arrives here without spending
/// anything extra — which is the point: a build should have a destination.
#[derive(Clone, Copy, Debug)]
pub struct Milestone {
    /// Family points needed.
    pub need: u32,
    pub label: &'static str,
    pub detail: &'static str,
}

/// Tier I at three points, tier II at seven.  A run hands out five to eight
/// cards, so tier I is reachable by leaning on one family and tier II means
/// committing to it outright.
pub const FAMILY_STEPS: [u32; 2] = [3, 7];

impl BoonFamily {
    pub const ALL: [BoonFamily; 8] = [
        BoonFamily::Power,
        BoonFamily::Rapid,
        BoonFamily::Split,
        BoonFamily::Pierce,
        BoonFamily::Crit,
        BoonFamily::Leech,
        BoonFamily::Aegis,
        BoonFamily::Sprint,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            BoonFamily::Power => "火力",
            BoonFamily::Rapid => "射速",
            BoonFamily::Split => "分裂",
            BoonFamily::Pierce => "穿透",
            BoonFamily::Crit => "暴击",
            BoonFamily::Leech => "吸血",
            BoonFamily::Aegis => "护盾",
            BoonFamily::Sprint => "机动",
        }
    }

    /// One hue per family, shared by the tier pips and the card footer so the
    /// strip and the cards name the same thing in the same colour.
    pub fn color(self) -> (u8, u8, u8) {
        match self {
            BoonFamily::Power => (255, 122, 92),
            BoonFamily::Rapid => (255, 206, 92),
            BoonFamily::Split => (150, 255, 140),
            BoonFamily::Pierce => (122, 220, 255),
            BoonFamily::Crit => (255, 122, 214),
            BoonFamily::Leech => (214, 92, 255),
            BoonFamily::Aegis => (122, 255, 206),
            BoonFamily::Sprint => (255, 240, 122),
        }
    }

    pub fn milestones(self) -> &'static [Milestone; 2] {
        &MILESTONES[self.index()]
    }
}

static MILESTONES: [[Milestone; 2]; 8] = [
    [
        Milestone { need: FAMILY_STEPS[0], label: "淬火弹芯", detail: "伤害 +15%" },
        Milestone { need: FAMILY_STEPS[1], label: "震爆弹头", detail: "命中把敌人推开" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "过载线圈", detail: "冷却 -12%" },
        Milestone { need: FAMILY_STEPS[1], label: "循环中断", detail: "12% 的射击不冷却" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "多膛并联", detail: "每次射击 +1 发" },
        Milestone { need: FAMILY_STEPS[1], label: "聚束膛线", detail: "散布收窄 30%" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "穿甲芯", detail: "穿透 +1" },
        Milestone { need: FAMILY_STEPS[1], label: "贯穿弹道", detail: "命中体积 +50%" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "鹰眼校准", detail: "暴击率 +8%" },
        Milestone { need: FAMILY_STEPS[1], label: "致命收割", detail: "暴击伤害 2.5 倍" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "回收回路", detail: "回血间隔 -4 杀" },
        Milestone { need: FAMILY_STEPS[1], label: "吞噬协议", detail: "击杀精英回 3 血" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "应激立场", detail: "破盾清空近身弹" },
        Milestone { need: FAMILY_STEPS[1], label: "自愈镀层", detail: "每 9 秒回 1 护盾" },
    ],
    [
        Milestone { need: FAMILY_STEPS[0], label: "轻量骨架", detail: "冲刺冷却 -25%" },
        Milestone { need: FAMILY_STEPS[1], label: "破风", detail: "冲刺推开近身敌人" },
    ],
];


impl BoonFamily {
}

/// One upgrade card: what it says, what it does, and how far it stacks.
#[derive(Clone, Copy, Debug)]
pub struct BoonSpec {
    pub label: &'static str,
    pub detail: &'static str,
    pub flavour: &'static str,
    pub family: BoonFamily,
    /// Family points contributed by one level of this card.
    pub potency: f32,
    pub max: u32,
    pub color: (u8, u8, u8),
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoonKind {
    Overcharge,
    Tungsten,
    Shaped,
    Overpressure,
    Thermonuclear,
    MassDriver,
    Fragment,
    Annihilation,
    RapidCoil,
    MicroMag,
    Overclock,
    PulseBuffer,
    TimeStep,
    DoubleCycle,
    IdleEngine,
    SingularityClock,
    SplitMatrix,
    ScatterPrism,
    TripleBolt,
    FanDistributor,
    MultiBarrel,
    PrismSplit,
    SpreadMod,
    Kaleidoscope,
    PierceProtocol,
    HardenedTip,
    KineticPierce,
    PhaseRound,
    ThroughRail,
    PenetrationField,
    RiftMaker,
    IgnoreBarrier,
    Weakpoint,
    LethalAim,
    Marked,
    CritScan,
    ExecuteAlg,
    PrecisionTiming,
    CritCircuit,
    AbsoluteZero,
    LeechCircuit,
    CrimsonFlow,
    LifeSiphon,
    WoundLoop,
    CombatStim,
    RegenFactor,
    ImmortalProtocol,
    ShieldMatrix,
    AlloyShell,
    ForceField,
    RefractArmor,
    EnergyBarrier,
    SelfHealCoat,
    AbsoluteGuard,
    SprintFrame,
    LightJoints,
    ThrusterPack,
    MagBoots,
    SlideEngine,
    Overdrive,
}

pub static BOONS: [BoonSpec; BOON_COUNT] = [
    BoonSpec {
        label: "弹芯超载",
        detail: "伤害 +1",
        flavour: "弹芯越过阈值",
        family: BoonFamily::Power,
        potency: 1.0,
        max: 5,
        color: (255, 122, 92),
    },
    BoonSpec {
        label: "钨钢弹芯",
        detail: "伤害 +0.5",
        flavour: "密度就是暴力",
        family: BoonFamily::Power,
        potency: 0.5,
        max: 5,
        color: (255, 148, 104),
    },
    BoonSpec {
        label: "聚能装药",
        detail: "伤害 +2",
        flavour: "一点炸开整面墙",
        family: BoonFamily::Power,
        potency: 2.0,
        max: 2,
        color: (255, 92, 72),
    },
    BoonSpec {
        label: "超压膛线",
        detail: "伤害 +0.5",
        flavour: "膛线在尖叫",
        family: BoonFamily::Power,
        potency: 0.5,
        max: 5,
        color: (255, 178, 112),
    },
    BoonSpec {
        label: "热核弹头",
        detail: "伤害 +1.5",
        flavour: "弹头里关着一颗星",
        family: BoonFamily::Power,
        potency: 1.5,
        max: 3,
        color: (255, 108, 64),
    },
    BoonSpec {
        label: "质量加速",
        detail: "伤害 +1",
        flavour: "把重量换成速度",
        family: BoonFamily::Power,
        potency: 1.0,
        max: 4,
        color: (255, 140, 84),
    },
    BoonSpec {
        label: "破片装药",
        detail: "伤害 +0.5",
        flavour: "弹体碎成火雨",
        family: BoonFamily::Power,
        potency: 0.5,
        max: 5,
        color: (255, 164, 124),
    },
    BoonSpec {
        label: "湮灭核心",
        detail: "伤害 +2.5",
        flavour: "命中即归零",
        family: BoonFamily::Power,
        potency: 2.5,
        max: 2,
        color: (255, 80, 96),
    },
    BoonSpec {
        label: "急速线圈",
        detail: "射速 ×0.86/层",
        flavour: "线圈烧成赤红",
        family: BoonFamily::Rapid,
        potency: 1.0,
        max: 5,
        color: (255, 214, 92),
    },
    BoonSpec {
        label: "微型弹仓",
        detail: "射速 ×0.93/层",
        flavour: "换弹比眨眼还快",
        family: BoonFamily::Rapid,
        potency: 0.5,
        max: 5,
        color: (255, 228, 128),
    },
    BoonSpec {
        label: "超频扳机",
        detail: "射速 ×0.80/层",
        flavour: "扳机忘了停下",
        family: BoonFamily::Rapid,
        potency: 1.5,
        max: 3,
        color: (255, 196, 68),
    },
    BoonSpec {
        label: "脉冲缓冲",
        detail: "射速 ×0.93/层",
        flavour: "每一发都踩在节拍上",
        family: BoonFamily::Rapid,
        potency: 0.5,
        max: 5,
        color: (255, 236, 156),
    },
    BoonSpec {
        label: "时序加速",
        detail: "射速 ×0.86/层",
        flavour: "时间被折了一道",
        family: BoonFamily::Rapid,
        potency: 1.0,
        max: 4,
        color: (255, 206, 80),
    },
    BoonSpec {
        label: "双循环",
        detail: "射速 ×0.80/层",
        flavour: "两套机构同时开火",
        family: BoonFamily::Rapid,
        potency: 1.5,
        max: 3,
        color: (255, 184, 56),
    },
    BoonSpec {
        label: "空转引擎",
        detail: "射速 ×0.93/层",
        flavour: "引擎从不停机",
        family: BoonFamily::Rapid,
        potency: 0.5,
        max: 5,
        color: (255, 240, 172),
    },
    BoonSpec {
        label: "奇点时钟",
        detail: "射速 ×0.74/层",
        flavour: "秒针掉进了黑洞",
        family: BoonFamily::Rapid,
        potency: 2.0,
        max: 2,
        color: (255, 170, 48),
    },
    BoonSpec {
        label: "分裂矩阵",
        detail: "每发多 1 颗",
        flavour: "一枪裂成三束",
        family: BoonFamily::Split,
        potency: 1.0,
        max: 3,
        color: (108, 220, 255),
    },
    BoonSpec {
        label: "散射棱镜",
        detail: "每发多 0.5 颗",
        flavour: "光在枪口分成几路",
        family: BoonFamily::Split,
        potency: 0.5,
        max: 4,
        color: (130, 230, 255),
    },
    BoonSpec {
        label: "三重枪机",
        detail: "每发多 1 颗",
        flavour: "三根击针同时落下",
        family: BoonFamily::Split,
        potency: 1.0,
        max: 2,
        color: (88, 200, 255),
    },
    BoonSpec {
        label: "扇形分配",
        detail: "每发多 0.5 颗",
        flavour: "弹道被摊成一把扇子",
        family: BoonFamily::Split,
        potency: 0.5,
        max: 5,
        color: (150, 238, 255),
    },
    BoonSpec {
        label: "多重枪管",
        detail: "每发多 1 颗",
        flavour: "枪管比手臂还多",
        family: BoonFamily::Split,
        potency: 1.0,
        max: 3,
        color: (96, 210, 255),
    },
    BoonSpec {
        label: "棱镜分光",
        detail: "每发多 0.5 颗",
        flavour: "每道光都有自己的路",
        family: BoonFamily::Split,
        potency: 0.5,
        max: 4,
        color: (164, 244, 255),
    },
    BoonSpec {
        label: "散弹改造",
        detail: "每发多 1 颗",
        flavour: "把单发拧成一片",
        family: BoonFamily::Split,
        potency: 1.0,
        max: 2,
        color: (72, 190, 255),
    },
    BoonSpec {
        label: "万花筒",
        detail: "每发多 1.5 颗",
        flavour: "弹道看花眼",
        family: BoonFamily::Split,
        potency: 1.5,
        max: 2,
        color: (60, 170, 255),
    },
    BoonSpec {
        label: "穿甲协议",
        detail: "多穿 1 人",
        flavour: "子弹不认身体",
        family: BoonFamily::Pierce,
        potency: 1.0,
        max: 3,
        color: (180, 200, 255),
    },
    BoonSpec {
        label: "硬化弹尖",
        detail: "多穿 0.5 人",
        flavour: "尖端比骨头更硬",
        family: BoonFamily::Pierce,
        potency: 0.5,
        max: 4,
        color: (196, 212, 255),
    },
    BoonSpec {
        label: "动能穿透",
        detail: "多穿 1 人",
        flavour: "速度就是凿子",
        family: BoonFamily::Pierce,
        potency: 1.0,
        max: 3,
        color: (160, 188, 255),
    },
    BoonSpec {
        label: "相位弹头",
        detail: "多穿 0.5 人",
        flavour: "弹头穿过缝隙",
        family: BoonFamily::Pierce,
        potency: 0.5,
        max: 5,
        color: (210, 224, 255),
    },
    BoonSpec {
        label: "贯穿轨道",
        detail: "多穿 1 人",
        flavour: "一条线穿到底",
        family: BoonFamily::Pierce,
        potency: 1.0,
        max: 2,
        color: (144, 176, 255),
    },
    BoonSpec {
        label: "穿透场",
        detail: "多穿 0.5 人",
        flavour: "周围的空间让开",
        family: BoonFamily::Pierce,
        potency: 0.5,
        max: 4,
        color: (224, 232, 255),
    },
    BoonSpec {
        label: "裂缝制造",
        detail: "多穿 1 人",
        flavour: "每次命中都留一道口",
        family: BoonFamily::Pierce,
        potency: 1.0,
        max: 2,
        color: (128, 164, 255),
    },
    BoonSpec {
        label: "无视屏障",
        detail: "多穿 1.5 人",
        flavour: "墙只是建议",
        family: BoonFamily::Pierce,
        potency: 1.5,
        max: 2,
        color: (112, 148, 255),
    },
    BoonSpec {
        label: "弱点解析",
        detail: "暴击率 +12%",
        flavour: "弱点无处可躲",
        family: BoonFamily::Crit,
        potency: 1.0,
        max: 5,
        color: (255, 92, 168),
    },
    BoonSpec {
        label: "致命瞄准",
        detail: "暴击率 +6%",
        flavour: "准星自己会找人",
        family: BoonFamily::Crit,
        potency: 0.5,
        max: 5,
        color: (255, 124, 188),
    },
    BoonSpec {
        label: "要害标记",
        detail: "暴击率 +18%",
        flavour: "标记亮起就该倒下",
        family: BoonFamily::Crit,
        potency: 1.5,
        max: 3,
        color: (255, 72, 148),
    },
    BoonSpec {
        label: "弱点扫描",
        detail: "暴击率 +6%",
        flavour: "骨骼在眼前透视",
        family: BoonFamily::Crit,
        potency: 0.5,
        max: 5,
        color: (255, 148, 204),
    },
    BoonSpec {
        label: "处决算法",
        detail: "暴击率 +12%",
        flavour: "只剩一条最优路线",
        family: BoonFamily::Crit,
        potency: 1.0,
        max: 4,
        color: (255, 84, 156),
    },
    BoonSpec {
        label: "精准授时",
        detail: "暴击率 +6%",
        flavour: "扣扳机的那一瞬",
        family: BoonFamily::Crit,
        potency: 0.5,
        max: 5,
        color: (255, 164, 216),
    },
    BoonSpec {
        label: "暴击回路",
        detail: "暴击率 +18%",
        flavour: "回路把运气变成定律",
        family: BoonFamily::Crit,
        potency: 1.5,
        max: 3,
        color: (255, 60, 136),
    },
    BoonSpec {
        label: "绝对零度",
        detail: "暴击率 +24%",
        flavour: "冷到敌人自己裂开",
        family: BoonFamily::Crit,
        potency: 2.0,
        max: 2,
        color: (255, 44, 124),
    },
    BoonSpec {
        label: "汲取回路",
        detail: "击杀更快回血",
        flavour: "伤口接上回路",
        family: BoonFamily::Leech,
        potency: 1.0,
        max: 4,
        color: (120, 240, 140),
    },
    BoonSpec {
        label: "血色回流",
        detail: "击杀略快回血",
        flavour: "血沿着枪管爬回来",
        family: BoonFamily::Leech,
        potency: 0.5,
        max: 5,
        color: (144, 248, 156),
    },
    BoonSpec {
        label: "生命虹吸",
        detail: "击杀大幅回血",
        flavour: "把对面的命拿过来",
        family: BoonFamily::Leech,
        potency: 1.5,
        max: 3,
        color: (96, 228, 124),
    },
    BoonSpec {
        label: "伤口回路",
        detail: "击杀略快回血",
        flavour: "伤口自己合上",
        family: BoonFamily::Leech,
        potency: 0.5,
        max: 5,
        color: (168, 252, 176),
    },
    BoonSpec {
        label: "战斗兴奋剂",
        detail: "击杀更快回血",
        flavour: "痛觉被关在外面",
        family: BoonFamily::Leech,
        potency: 1.0,
        max: 4,
        color: (108, 236, 132),
    },
    BoonSpec {
        label: "再生因子",
        detail: "击杀略快回血",
        flavour: "细胞记得怎么长回来",
        family: BoonFamily::Leech,
        potency: 0.5,
        max: 5,
        color: (184, 255, 192),
    },
    BoonSpec {
        label: "不朽协议",
        detail: "击杀大幅回血",
        flavour: "死亡被推迟了一秒",
        family: BoonFamily::Leech,
        potency: 1.5,
        max: 3,
        color: (84, 216, 112),
    },
    BoonSpec {
        label: "护盾矩阵",
        detail: "护盾 +2",
        flavour: "护盾自己生长",
        family: BoonFamily::Aegis,
        potency: 1.0,
        max: 4,
        color: (86, 176, 255),
    },
    BoonSpec {
        label: "合金外壳",
        detail: "护盾 +1",
        flavour: "外面再套一层壳",
        family: BoonFamily::Aegis,
        potency: 0.5,
        max: 5,
        color: (112, 196, 255),
    },
    BoonSpec {
        label: "力场发生器",
        detail: "护盾 +3",
        flavour: "看不见的墙推开了子弹",
        family: BoonFamily::Aegis,
        potency: 1.5,
        max: 3,
        color: (64, 152, 255),
    },
    BoonSpec {
        label: "折射装甲",
        detail: "护盾 +1",
        flavour: "打过来的光被折走",
        family: BoonFamily::Aegis,
        potency: 0.5,
        max: 5,
        color: (138, 210, 255),
    },
    BoonSpec {
        label: "能量屏障",
        detail: "护盾 +2",
        flavour: "能量在身前站成一排",
        family: BoonFamily::Aegis,
        potency: 1.0,
        max: 4,
        color: (76, 166, 255),
    },
    BoonSpec {
        label: "自愈涂层",
        detail: "护盾 +1",
        flavour: "涂层会自己爬回去",
        family: BoonFamily::Aegis,
        potency: 0.5,
        max: 5,
        color: (160, 220, 255),
    },
    BoonSpec {
        label: "绝对防御",
        detail: "护盾 +3",
        flavour: "这一层不会破",
        family: BoonFamily::Aegis,
        potency: 1.5,
        max: 3,
        color: (52, 138, 255),
    },
    BoonSpec {
        label: "疾行骨架",
        detail: "移速 +15%",
        flavour: "骨头换成轨道",
        family: BoonFamily::Sprint,
        potency: 1.0,
        max: 4,
        color: (170, 130, 255),
    },
    BoonSpec {
        label: "轻量关节",
        detail: "移速 +7.5%",
        flavour: "关节里灌满了风",
        family: BoonFamily::Sprint,
        potency: 0.5,
        max: 5,
        color: (190, 158, 255),
    },
    BoonSpec {
        label: "推进背包",
        detail: "移速 +22.5%",
        flavour: "背后烧着一团火",
        family: BoonFamily::Sprint,
        potency: 1.5,
        max: 3,
        color: (148, 104, 255),
    },
    BoonSpec {
        label: "磁悬靴",
        detail: "移速 +7.5%",
        flavour: "脚离地半寸",
        family: BoonFamily::Sprint,
        potency: 0.5,
        max: 5,
        color: (204, 178, 255),
    },
    BoonSpec {
        label: "滑铲引擎",
        detail: "移速 +15%",
        flavour: "地面变成了传送带",
        family: BoonFamily::Sprint,
        potency: 1.0,
        max: 4,
        color: (160, 118, 255),
    },
    BoonSpec {
        label: "超速引擎",
        detail: "移速 +22.5%",
        flavour: "引擎盖已经飞了",
        family: BoonFamily::Sprint,
        potency: 1.5,
        max: 3,
        color: (132, 88, 255),
    },
];

impl BoonKind {
    /// The original eight cards live on as the first card of each family.
    /// Old call sites and saved loadouts can keep using the familiar names.
    #[allow(non_upper_case_globals)]
    pub const Power: BoonKind = BoonKind::Overcharge;
    #[allow(non_upper_case_globals)]
    pub const Rapid: BoonKind = BoonKind::RapidCoil;
    #[allow(non_upper_case_globals)]
    pub const Split: BoonKind = BoonKind::SplitMatrix;
    #[allow(non_upper_case_globals)]
    pub const Pierce: BoonKind = BoonKind::PierceProtocol;
    #[allow(non_upper_case_globals, dead_code)]
    pub const Crit: BoonKind = BoonKind::Weakpoint;
    #[allow(non_upper_case_globals, dead_code)]
    pub const Leech: BoonKind = BoonKind::LeechCircuit;
    #[allow(non_upper_case_globals)]
    pub const Aegis: BoonKind = BoonKind::ShieldMatrix;
    #[allow(non_upper_case_globals, dead_code)]
    pub const Sprint: BoonKind = BoonKind::SprintFrame;

    pub const ALL: [BoonKind; BOON_COUNT] = [
        BoonKind::Overcharge,
        BoonKind::Tungsten,
        BoonKind::Shaped,
        BoonKind::Overpressure,
        BoonKind::Thermonuclear,
        BoonKind::MassDriver,
        BoonKind::Fragment,
        BoonKind::Annihilation,
        BoonKind::RapidCoil,
        BoonKind::MicroMag,
        BoonKind::Overclock,
        BoonKind::PulseBuffer,
        BoonKind::TimeStep,
        BoonKind::DoubleCycle,
        BoonKind::IdleEngine,
        BoonKind::SingularityClock,
        BoonKind::SplitMatrix,
        BoonKind::ScatterPrism,
        BoonKind::TripleBolt,
        BoonKind::FanDistributor,
        BoonKind::MultiBarrel,
        BoonKind::PrismSplit,
        BoonKind::SpreadMod,
        BoonKind::Kaleidoscope,
        BoonKind::PierceProtocol,
        BoonKind::HardenedTip,
        BoonKind::KineticPierce,
        BoonKind::PhaseRound,
        BoonKind::ThroughRail,
        BoonKind::PenetrationField,
        BoonKind::RiftMaker,
        BoonKind::IgnoreBarrier,
        BoonKind::Weakpoint,
        BoonKind::LethalAim,
        BoonKind::Marked,
        BoonKind::CritScan,
        BoonKind::ExecuteAlg,
        BoonKind::PrecisionTiming,
        BoonKind::CritCircuit,
        BoonKind::AbsoluteZero,
        BoonKind::LeechCircuit,
        BoonKind::CrimsonFlow,
        BoonKind::LifeSiphon,
        BoonKind::WoundLoop,
        BoonKind::CombatStim,
        BoonKind::RegenFactor,
        BoonKind::ImmortalProtocol,
        BoonKind::ShieldMatrix,
        BoonKind::AlloyShell,
        BoonKind::ForceField,
        BoonKind::RefractArmor,
        BoonKind::EnergyBarrier,
        BoonKind::SelfHealCoat,
        BoonKind::AbsoluteGuard,
        BoonKind::SprintFrame,
        BoonKind::LightJoints,
        BoonKind::ThrusterPack,
        BoonKind::MagBoots,
        BoonKind::SlideEngine,
        BoonKind::Overdrive,
    ];

    /// The card's place in the table.  The enum carries the number itself,
    /// so the index can never drift away from the discriminant.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn spec(self) -> &'static BoonSpec {
        &BOONS[self.index()]
    }

    pub fn label(self) -> &'static str { self.spec().label }
    pub fn detail(self) -> &'static str { self.spec().detail }
    pub fn flavour(self) -> &'static str { self.spec().flavour }
    pub fn family(self) -> BoonFamily { self.spec().family }
    pub fn potency(self) -> f32 { self.spec().potency }
    pub fn max(self) -> u32 { self.spec().max }
    pub fn color(self) -> (u8, u8, u8) { self.spec().color }
}

/// Shop stock.  Four rows, each buyable once per visit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopItem {
    Heal,
    Shield,
    Power,
    Boon,
    /// 改装台: reroll the gun in hand.  A 制式 gun walks out 调校, so the row
    /// is never a dead purchase.
    Reforge,
}

impl ShopItem {
    pub fn label(self) -> &'static str {
        match self {
            ShopItem::Heal => "急救包",
            ShopItem::Shield => "护盾电池",
            ShopItem::Power => "弹道校准",
            ShopItem::Boon => "增幅芯片",
            ShopItem::Reforge => "改装台",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            ShopItem::Heal => "回复 2 生命",
            ShopItem::Shield => "护盾补满",
            ShopItem::Power => "本局伤害 +1",
            ShopItem::Boon => "随机增幅 +1",
            ShopItem::Reforge => "重掷手中枪的词缀",
        }
    }

    /// Priced so a normal combat node (~70 coins) buys two rows and a short
    /// one buys one: the stop is a decision, not a vending machine.
    pub fn price(self) -> u32 {
        match self {
            ShopItem::Heal => 18,
            ShopItem::Shield => 14,
            ShopItem::Power => 36,
            ShopItem::Boon => 48,
            // Priced above a chip: a second good roll on a gun you already
            // chose is worth more than one more card in the build.
            ShopItem::Reforge => 34,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ShopEntry {
    pub item: ShopItem,
    pub sold: bool,
}

/// 事件房的两张报价。每张都是一笔交易：先付，再拿。
pub const EVENT_OFFERS: usize = 2;

/// What an option hands over when it is taken.  A list rather than one value,
/// because two of the four trades pay in two currencies at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventGain {
    Coins(u32),
    Damage(i32),
    MaxHp(i32),
    /// 残响碎片, paid out at settlement like a wave bonus.
    Echoes(u32),
    /// One level of a random boon.
    Boon,
    /// The same, twice: the altar's rate for two points of life.
    StrongBoon,
    /// Swap in a gun from the room's own pool.
    Weapon,
}

/// How an option is paid for.  Checked before it is taken and printed on the
/// row, so the price and the payout can never disagree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventPrice {
    Nothing,
    Coins(u32),
    Hp(i32),
    MaxHp(i32),
    ShieldCap(i32),
}

impl EventPrice {
    /// Short tag for the right edge of an offer row.
    pub fn tag(self) -> String {
        match self {
            EventPrice::Nothing => "免费".to_string(),
            EventPrice::Coins(n) => format!("{} 币", n),
            EventPrice::Hp(n) => format!("生命 -{}", n),
            EventPrice::MaxHp(n) => format!("上限 -{}", n),
            EventPrice::ShieldCap(n) => format!("护盾 -{}", n),
        }
    }

    /// Why a row is greyed out, for the toast when the player tries it anyway.
    pub fn refusal(self) -> &'static str {
        match self {
            EventPrice::Nothing => "",
            EventPrice::Coins(_) => "数据币不足",
            EventPrice::Hp(_) => "生命不够付这笔",
            EventPrice::MaxHp(_) => "生命上限不够",
            EventPrice::ShieldCap(_) => "护盾上限不够",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EventOption {
    pub label: &'static str,
    pub detail: &'static str,
    pub price: EventPrice,
    pub gains: &'static [EventGain],
}

/// 事件房的四张面孔.  The plan names four (商人 / 迷路探员 / 裂隙祭坛 /
/// 记忆终端) and nothing else, so the whole design went into the trade: every
/// row asks for something first.  That keeps the room from being a free chest
/// with a different picture on the lid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Merchant,
    Agent,
    Altar,
    Terminal,
}

static MERCHANT_OFFERS: [EventOption; EVENT_OFFERS] = [
    EventOption {
        label: "一支旧枪",
        detail: "从她的箱子里挑一把，换掉手上的",
        price: EventPrice::Hp(2),
        gains: &[EventGain::Weapon],
    },
    EventOption {
        label: "一枚增幅",
        detail: "随机增幅 +1",
        price: EventPrice::Coins(35),
        gains: &[EventGain::Boon],
    },
];

static AGENT_OFFERS: [EventOption; EVENT_OFFERS] = [
    EventOption {
        label: "分他一份补给",
        detail: "最大生命 +2",
        price: EventPrice::Coins(30),
        gains: &[EventGain::MaxHp(2)],
    },
    EventOption {
        label: "取走他的终端",
        detail: "数据币 +60",
        price: EventPrice::Hp(2),
        gains: &[EventGain::Coins(60)],
    },
];

static ALTAR_OFFERS: [EventOption; EVENT_OFFERS] = [
    EventOption {
        label: "献上生命",
        detail: "两件随机增幅",
        price: EventPrice::MaxHp(2),
        gains: &[EventGain::StrongBoon],
    },
    EventOption {
        label: "献上护盾",
        detail: "数据币 +50，本局伤害 +1",
        price: EventPrice::ShieldCap(2),
        gains: &[EventGain::Coins(50), EventGain::Damage(1)],
    },
];

static TERMINAL_OFFERS: [EventOption; EVENT_OFFERS] = [
    EventOption {
        label: "读取这段记忆",
        detail: "最大生命 +1，残响 +20",
        price: EventPrice::Nothing,
        gains: &[EventGain::MaxHp(1), EventGain::Echoes(20)],
    },
    EventOption {
        label: "覆写自己的记录",
        detail: "本局伤害 +1，最大生命 -1",
        price: EventPrice::Nothing,
        gains: &[EventGain::Damage(1), EventGain::MaxHp(-1)],
    },
];

impl EventKind {
    pub const ALL: [EventKind; 4] = [
        EventKind::Merchant,
        EventKind::Agent,
        EventKind::Altar,
        EventKind::Terminal,
    ];

    pub fn title(self) -> &'static str {
        match self {
            EventKind::Merchant => "漂泊商人",
            EventKind::Agent => "迷路探员",
            EventKind::Altar => "裂隙祭坛",
            EventKind::Terminal => "记忆终端",
        }
    }

    /// Who or what is standing in the room, printed under the title.
    pub fn who(self) -> &'static str {
        match self {
            EventKind::Merchant => "路灯下摊开的行李箱",
            EventKind::Agent => "还在报自己编号的人",
            EventKind::Altar => "凹槽的形状像一只手",
            EventKind::Terminal => "屏幕跑着别人的下午",
        }
    }

    /// One line of staging, then the prose that sets the price.
    pub fn line(self) -> &'static str {
        match self {
            EventKind::Merchant => "她把枪摊在箱盖上，价签还没来得及写。",
            EventKind::Agent => "他靠着墙，每隔几秒重复一次同一个编号。",
            EventKind::Altar => "石台中央的凹槽被磨得发亮。",
            EventKind::Terminal => "一块还亮着的屏幕，画面循环了很久。",
        }
    }

    pub fn body(self) -> &'static str {
        match self {
            EventKind::Merchant => {
                "「货币在这儿会锈。」她敲了敲自己的义眼，「所以我只收两种：能花的，和能流的。」"
            }
            EventKind::Agent => {
                "「R-07，回话。」胸口的终端还亮着，人已经不在了，或者说人还在，只是不知道自己在哪一年。"
            }
            EventKind::Altar => {
                "站上去的时候，你听见自己的心跳从石头里传回来。它不要供奉，它要你现在还剩下的东西。"
            }
            EventKind::Terminal => {
                "你可以读完它，也可以把自己的那一段写进去。接口只有一个，插进去的都得留下点什么。"
            }
        }
    }

    pub fn accent(self) -> (u8, u8, u8) {
        match self {
            EventKind::Merchant => (255, 176, 74),
            EventKind::Agent => (110, 226, 240),
            EventKind::Altar => (232, 106, 220),
            EventKind::Terminal => (150, 240, 160),
        }
    }

    pub fn offers(self) -> &'static [EventOption; EVENT_OFFERS] {
        match self {
            EventKind::Merchant => &MERCHANT_OFFERS,
            EventKind::Agent => &AGENT_OFFERS,
            EventKind::Altar => &ALTAR_OFFERS,
            EventKind::Terminal => &TERMINAL_OFFERS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    Drone,
    Cleaner,
    Orb,
    Mage,
    Cloud,
    Maw,
}

impl EnemyKind {
    #[allow(dead_code)]
    pub const ALL: [EnemyKind; 6] = [
        EnemyKind::Drone,
        EnemyKind::Cleaner,
        EnemyKind::Orb,
        EnemyKind::Mage,
        EnemyKind::Cloud,
        EnemyKind::Maw,
    ];

    pub fn index(self) -> usize {
        match self {
            EnemyKind::Drone => 0,
            EnemyKind::Cleaner => 1,
            EnemyKind::Orb => 2,
            EnemyKind::Mage => 3,
            EnemyKind::Cloud => 4,
            EnemyKind::Maw => 5,
        }
    }

    pub fn label(self) -> &'static str {
        crate::actor_frames::ENEMY_NAMES[self.index()]
    }

    /// Body box in game pixels, already at the 60% actor scale.  Slightly
    /// tighter than the drawn silhouette so a clipped wing is not a hit.
    fn stats(self) -> (f32, f32, i32) {
        // Hit boxes are 25% up from the sizes that matched the hero, keeping
        // the same inset against the art so contact still feels fair.
        match self {
            EnemyKind::Drone => (39.0, 26.0, 2),
            EnemyKind::Cleaner => (20.0, 39.0, 3),
            EnemyKind::Orb => (34.0, 34.0, 2),
            EnemyKind::Mage => (18.0, 39.0, 3),
            EnemyKind::Cloud => (28.0, 31.0, 2),
            EnemyKind::Maw => (35.0, 34.0, 3),
        }
    }

    pub fn is_flying(self) -> bool {
        matches!(
            self,
            EnemyKind::Drone | EnemyKind::Mage | EnemyKind::Cloud
        )
    }

    /// How far the body hangs above its floor line.  The sprite frame and the
    /// hit box both use it, so a flyer never stands on an invisible pedestal.
    fn float_lift(self) -> f32 {
        if self.is_flying() {
            20.0 * ACTOR_SCALE
        } else {
            0.0
        }
    }

    fn contact_damage(self) -> i32 {
        match self {
            EnemyKind::Cleaner | EnemyKind::Maw => 2,
            _ => 1,
        }
    }
}

/// The five supplied boss sheets.  One is drawn per run, recoloured into one
/// of `BOSS_VARIANT_COUNT` palettes, so the finale never looks identical twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossKind {
    /// Winged bell with an eye in the bell mouth.
    Bell,
    /// CRT monitor on crab legs, eye on the tube.
    Monitor,
    /// Hooded swordsman with a light blade.
    Wraith,
    /// Bone priest under a crown of skulls.
    Crown,
    /// Cloaked figure in permanent rain.
    Veil,
    /// Quadruped whose jaws are a rail gun: two rails, teeth, one eye behind.
    Rail,
    /// Floating hive: a panelled hex shell, one round eye, a mouth below.
    Hive,
    /// Two machines welded down the middle, one clean, one rusted.
    Stitch,
}

impl BossKind {
    pub const ALL: [BossKind; BOSS_COUNT] = [
        BossKind::Bell,
        BossKind::Monitor,
        BossKind::Wraith,
        BossKind::Crown,
        BossKind::Veil,
        BossKind::Rail,
        BossKind::Hive,
        BossKind::Stitch,
    ];

    pub fn index(self) -> usize {
        match self {
            BossKind::Bell => 0,
            BossKind::Monitor => 1,
            BossKind::Wraith => 2,
            BossKind::Crown => 3,
            BossKind::Veil => 4,
            BossKind::Rail => 5,
            BossKind::Hive => 6,
            BossKind::Stitch => 7,
        }
    }

    pub fn label(self) -> &'static str {
        crate::boss_frames::BOSS_NOUNS[self.index()]
    }

    pub fn sheet(self) -> &'static BossSheet {
        BOSS_SHEETS[self.index()]
    }

    /// Body silhouette used for anything that reads `Enemy::kind`.  Bosses
    /// never draw it, but keeping it plausible means a missed branch degrades
    /// into a normal monster instead of a missing sprite.
    fn body(self) -> EnemyKind {
        match self {
            BossKind::Bell => EnemyKind::Cloud,
            BossKind::Monitor => EnemyKind::Drone,
            BossKind::Wraith => EnemyKind::Mage,
            BossKind::Crown => EnemyKind::Maw,
            BossKind::Veil => EnemyKind::Mage,
            BossKind::Rail => EnemyKind::Maw,
            BossKind::Hive => EnemyKind::Cloud,
            BossKind::Stitch => EnemyKind::Cleaner,
        }
    }

    /// Hit box (game pixels) and health.  The box follows the sliced idle
    /// silhouette at ~66% width / 90% height, so a swung weapon is never a hit
    /// target and the body always matches what the player sees.
    fn stats(self) -> (f32, f32, i32) {
        let sheet = self.sheet();
        let w = sheet.body_w * 0.66;
        let h = sheet.body_h * 0.90;
        let hp = match self {
            BossKind::Bell => 360,
            BossKind::Monitor => 340,
            BossKind::Wraith => 300,
            BossKind::Crown => 390,
            BossKind::Veil => 350,
            BossKind::Rail => 380,
            BossKind::Hive => 330,
            BossKind::Stitch => 370,
        };
        (w, h, hp)
    }
}

/// Four elite modifiers, one per elite in a pack.
///
/// Elites used to differ from trash only in health, so the two that close every
/// room were a damage check rather than a fight.  An affix changes what the
/// player has to *do*: break the guard before anything lands, kill the body
/// twice, cut the summons, or step back before the last hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EliteAffix {
    /// 护壁: cells that eat whole hits and grow back if you stop firing.
    Aegis,
    /// 分裂: dies into two smaller copies of itself.
    Split,
    /// 号令: calls a monster of its own kind into the room.
    Caller,
    /// 爆裂: leaves a ring of shots where it fell.
    Burst,
}

impl EliteAffix {
    pub const ALL: [EliteAffix; 4] = [
        EliteAffix::Aegis,
        EliteAffix::Split,
        EliteAffix::Caller,
        EliteAffix::Burst,
    ];

    pub fn index(self) -> usize {
        match self {
            EliteAffix::Aegis => 0,
            EliteAffix::Split => 1,
            EliteAffix::Caller => 2,
            EliteAffix::Burst => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EliteAffix::Aegis => "护壁",
            EliteAffix::Split => "分裂",
            EliteAffix::Caller => "号令",
            EliteAffix::Burst => "爆裂",
        }
    }

    /// Colour of this affix's tell above the body.
    pub fn color(self) -> (u8, u8, u8) {
        match self {
            EliteAffix::Aegis => (96, 226, 255),
            EliteAffix::Split => (255, 108, 208),
            EliteAffix::Caller => (226, 206, 255),
            EliteAffix::Burst => (255, 158, 72),
        }
    }

    /// What this affix asks of the player, short enough for a route card row.
    /// The label names the modifier; this line says which habit it punishes.
    pub fn note(self) -> &'static str {
        match self {
            EliteAffix::Aegis => "三层盾，先打破",
            EliteAffix::Split => "倒下裂成两个",
            EliteAffix::Caller => "定时召来援兵",
            EliteAffix::Burst => "倒下炸一圈弹",
        }
    }
}

/// The affixes still standing, joined for a toast or a HUD line: two Aegises
/// are one word, so the readout stays short enough for the 640 px bar.
pub fn squad_marks(enemies: &[Enemy]) -> String {
    let mut seen = [false; EliteAffix::ALL.len()];
    for enemy in enemies.iter().filter(|enemy| enemy.hp > 0) {
        if let Some(affix) = enemy.affix {
            seen[affix.index()] = true;
        }
    }
    EliteAffix::ALL
        .iter()
        .filter(|affix| seen[affix.index()])
        .map(|affix| affix.label())
        .collect::<Vec<_>>()
        .join("/")
}

/// Four omens, one per run, hung on the finale.
///
/// The boss already had five scripts and 233 palettes, but those are the same
/// fight every time: the run's last door was the one door with nothing to
/// prepare for.  An omen is the run's weather - dealt with the plan, written
/// on the shelter board and the route footer, and it changes what the last
/// fight asks of the player rather than how fat its health bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossOmen {
    /// 疾行: the script comes around sooner.
    Swift,
    /// 回响: every pattern lands twice, a beat apart.
    Echo,
    /// 群鸦: a body walks in on its own timer.
    Swarm,
    /// 游走: the boss stops holding its patch and follows the player.
    Roam,
}

impl BossOmen {
    pub const ALL: [BossOmen; 4] = [
        BossOmen::Swift,
        BossOmen::Echo,
        BossOmen::Swarm,
        BossOmen::Roam,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BossOmen::Swift => "疾行",
            BossOmen::Echo => "回响",
            BossOmen::Swarm => "群鸦",
            BossOmen::Roam => "游走",
        }
    }

    /// What the omen changes, short enough for the arrival toast.  Like the
    /// elite notes, it says the habit being punished instead of repeating the
    /// label.
    pub fn note(self) -> &'static str {
        match self {
            BossOmen::Swift => "弹幕来得更快",
            BossOmen::Echo => "每套弹幕来两次",
            BossOmen::Swarm => "每八秒走进一个随从",
            BossOmen::Roam => "不再守原位，会跟过来",
        }
    }

    /// Colour of this omen's chip.  The finale's panel is near black, so every
    /// one of these has to carry its own light.
    pub fn color(self) -> (u8, u8, u8) {
        match self {
            BossOmen::Swift => (255, 206, 88),
            BossOmen::Echo => (112, 214, 255),
            BossOmen::Swarm => (198, 152, 255),
            BossOmen::Roam => (120, 236, 190),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    /// Set for the five boss sheets.  A boss keeps its own art, gauge and
    /// attack script; `kind` then only supplies a fallback body silhouette.
    pub boss: Option<BossKind>,
    /// Which of the 233 recolour variants this boss was rolled with.
    pub boss_variant: u32,
    /// Boss wind-up timer: while it runs the boss plays its cast pose and the
    /// incoming pattern is already decided.
    pub boss_timer: f32,
    /// Countdown on the firing pose, started when a pattern is released.
    pub boss_pose: f32,
    /// Time left on the death pose, so a boss does not vanish on the frame its
    /// last hit lands.
    pub death_t: f32,
    /// Seconds left in the boss's one-time half-health roar.  While it runs the
    /// boss holds its cast pose and does not fire; the room reacts around it.
    pub boss_break: f32,
    /// Whether that roar has already happened, so it never repeats.
    pub boss_broken: bool,
    /// Countdown to a 群鸦 summon, and how many bodies it has called so far
    /// (the count decides which side and which kind comes next).
    pub omen_clock: f32,
    pub omen_spawns: u32,
    /// True while a 回响 second volley is still owed, so the delay is spent
    /// once per pattern rather than looping.
    pub echo_wait: bool,
    pub rect: Rect,
    pub hp: i32,
    pub max_hp: i32,
    pub fire_timer: f32,
    pub phase: f32,
    pub dir: f32,
    pub hit_flash: f32,
    /// Violet elite variant: tinted, larger, far more health.
    pub elite: bool,
    /// Which modifier this elite was dealt, if it is one.
    pub affix: Option<EliteAffix>,
    /// Guard cells still standing on an Aegis elite.
    pub affix_guard: i32,
    /// Seconds since the last hit, for the Aegis recharge.
    pub affix_regen: f32,
    /// Countdown to a Caller's next summon.
    pub affix_timer: f32,
    pub float_lift: f32,
    /// The floor / hover line this enemy was spawned against.
    pub floor_y: f32,
    /// Drift anchor: a boss sways around this x instead of chasing the player.
    pub home_x: f32,
    /// Materialisation timer: a freshly spawned monster is visible but cannot
    /// hurt the player until it has fully arrived.
    pub spawn_fx: f32,
    /// Which painted room's production line built this machine.  The body is
    /// one of six behaviour slots; the paint job is the room's.
    pub theme: usize,
    /// 灼热 / 弧光 / 冰结 currently on this body.  Cleared on death with the
    /// rest of the body, so a split child never inherits its parent's burn.
    pub status: Status,
}

impl Enemy {
    pub fn new(kind: EnemyKind, x: f32, floor_y: f32, theme: usize) -> Self {
        let (w, h, hp) = kind.stats();
        let lift = kind.float_lift();
        Self {
            kind,
            boss: None,
            boss_variant: 0,
            boss_timer: 0.0,
            boss_pose: 0.0,
            death_t: 0.0,
            boss_break: 0.0,
            boss_broken: false,
            omen_clock: OMEN_SWARM_FIRST,
            omen_spawns: 0,
            echo_wait: false,
            rect: Rect::new(x, floor_y - h - lift, w, h),
            hp,
            max_hp: hp,
            fire_timer: 1.0,
            phase: 0.0,
            dir: -1.0,
            hit_flash: 0.0,
            elite: false,
            affix: None,
            affix_guard: 0,
            affix_regen: 0.0,
            affix_timer: AFFIX_CALL_INTERVAL,
            float_lift: lift,
            floor_y,
            home_x: x,
            spawn_fx: 0.0,
            theme,
            status: Status::default(),
        }
    }

    /// What this body's production line is weak to and warded against.  Read
    /// off the theme, never stored, so a recoloured body can never carry a
    /// resistance that disagrees with the room it is standing in.
    pub fn affinity(&self) -> Affinity {
        Affinity::of_theme(self.theme)
    }

    /// Boss spawn: the box comes from the sliced idle silhouette, so the hit
    /// box and the art agree even though every sheet has its own aspect.
    pub fn new_boss(kind: BossKind, x: f32, variant: u32, theme: usize) -> Self {
        let (w, h, hp) = kind.stats();
        let mut enemy = Self::new(kind.body(), x, FLOOR_Y, theme);
        enemy.boss = Some(kind);
        enemy.boss_variant = variant;
        enemy.rect = Rect::new(x - w / 2.0, FLOOR_Y - h, w, h);
        enemy.hp = hp;
        enemy.max_hp = hp;
        enemy.fire_timer = 1.2;
        enemy.phase = 0.0;
        enemy
    }

    pub fn make_elite(&mut self, affix: EliteAffix) {
        self.elite = true;
        // 3x, not 4x: an elite is a wall to break, not a health bar to sit on.
        self.hp *= 3;
        self.max_hp = self.hp;
        self.affix = Some(affix);
        if affix == EliteAffix::Aegis {
            self.affix_guard = AFFIX_GUARD_CELLS;
        }
        self.affix_timer = AFFIX_CALL_INTERVAL;
    }

    /// One incoming hit, after the affix's own rules.
    ///
    /// The guard eats whole hits rather than soaking damage, so an Aegis elite
    /// is a pressure check: a slow, accurate trickle never gets through, and
    /// only sustained fire carries the tail of a magazine past the cells.
    pub fn take_hit(&mut self, damage: i32) {
        if self.affix == Some(EliteAffix::Aegis) && self.affix_guard > 0 {
            self.affix_guard -= 1;
            self.affix_regen = 0.0;
            self.hit_flash = 0.12;
            return;
        }
        self.hp -= damage;
    }

    pub fn is_boss(&self) -> bool {
        self.boss.is_some()
    }

    /// Contact damage.  A boss body hurts more than any monster, and the call
    /// site does not have to know whether it is looking at a boss.
    pub fn contact_damage(&self) -> i32 {
        match self.boss {
            Some(_) => BOSS_CONTACT_DAMAGE,
            None => self.kind.contact_damage(),
        }
    }
}

/// Walking pace for a chaser: quick while it is crossing a long gap, a slow,
/// readable amble once it is close.  The ramp is continuous on purpose — the
/// old three-branch speed table (150 far, 58 near) snapped from a sprint to a
/// standstill at one threshold, and every body on screen looked like it was
/// stuttering rather than walking.
fn walk_speed(gap: f32, far: f32, near: f32) -> f32 {
    let t = (gap / 320.0).clamp(0.0, 1.0);
    near + (far - near) * t
}

/// Aim assist: a player shot leans toward the nearest body ahead of it, at a
/// fixed turning rate and only within reach.  Enough to redeem a near miss on
/// a walking target; not enough to steer the shot for the player, and it never
/// swings around to chase something behind the muzzle.
fn bend_toward(bullet: &mut Bullet, targets: &[(f32, f32)], dt: f32) {
    use std::f32::consts::{PI, TAU};
    const REACH: f32 = 200.0;
    /// Radians per second.  1.8 is about a 170 px turning radius at 300 px/s:
    /// it forgives a near miss on a walker, but a shot fired into open air
    /// still flies where the player pointed it.
    const TURN: f32 = 1.8;
    let speed = (bullet.vx * bullet.vx + bullet.vy * bullet.vy).sqrt();
    if speed < 1.0 {
        return;
    }
    let mut best: Option<(f32, f32, f32)> = None;
    for &(tx, ty) in targets {
        let dx = tx - bullet.x;
        let dy = ty - bullet.y;
        // Only bodies the shot is already heading toward.
        if dx * bullet.vx + dy * bullet.vy <= 0.0 {
            continue;
        }
        let d2 = dx * dx + dy * dy;
        if d2 > REACH * REACH {
            continue;
        }
        if best.map_or(true, |(best_d2, _, _)| d2 < best_d2) {
            best = Some((d2, dx, dy));
        }
    }
    let Some((_, dx, dy)) = best else {
        return;
    };
    let current = bullet.vy.atan2(bullet.vx);
    let wanted = dy.atan2(dx);
    let mut diff = wanted - current;
    while diff > PI {
        diff -= TAU;
    }
    while diff < -PI {
        diff += TAU;
    }
    // Ease into the turn instead of snapping the heading in one frame.
    let turned = current + diff.clamp(-TURN * dt, TURN * dt);
    bullet.vx = turned.cos() * speed;
    bullet.vy = turned.sin() * speed;
}

/// Boss brain, one step.  Kept free of `&mut Game` so it can run inside the
/// enemy loop: projectiles and summons are collected and applied afterwards,
/// which is the same pattern the monsters use.
fn boss_step(
    enemy: &mut Enemy,
    boss: BossKind,
    player: &Player,
    dt: f32,
    omen: BossOmen,
    spawns: &mut Vec<(f32, f32, f32, f32)>,
    summons: &mut Vec<(EnemyKind, f32)>,
) {
    enemy.phase += dt;
    enemy.boss_pose = (enemy.boss_pose - dt).max(0.0);
    let px = player.rect.x + player.rect.w / 2.0;
    let py = player.rect.y + player.rect.h / 2.0;
    let cx = enemy.rect.x + enemy.rect.w / 2.0;
    enemy.dir = if px < cx { -1.0 } else { 1.0 };

    // Materialising: visible, harmless, and not yet attacking.
    if enemy.spawn_fx > 0.0 {
        return;
    }

    // 群鸦: the floor half of the omen.  It ticks down whatever the script is
    // doing, so the pressure is "there is always another body" rather than
    // another bullet to thread.
    if omen == BossOmen::Swarm {
        enemy.omen_clock -= dt;
        if enemy.omen_clock <= 0.0 {
            enemy.omen_clock = if enemy.boss_broken {
                OMEN_SWARM_PERIOD - 1.5
            } else {
                OMEN_SWARM_PERIOD
            };
            let left = enemy.omen_spawns % 2 == 0;
            let kind = if left { EnemyKind::Maw } else { EnemyKind::Drone };
            enemy.omen_spawns += 1;
            let cx = enemy.rect.x + enemy.rect.w / 2.0;
            let x = (cx + if left { -96.0 } else { 96.0 }).clamp(30.0, WORLD_W - 30.0);
            summons.push((kind, x));
        }
    }

    // A boss owns its patch of floor.  It sways around the anchor instead of
    // walking at the player, so the arena keeps a readable silhouette.
    // 游走 is the omen that takes the anchor away: the body walks the floor
    // after the player, so the second half cannot be fought from one corner.
    let base_drift = match boss {
        BossKind::Bell => 30.0,
        BossKind::Monitor => 24.0,
        BossKind::Wraith => 56.0,
        BossKind::Crown => 26.0,
        BossKind::Veil => 42.0,
        BossKind::Rail => 34.0,
        BossKind::Hive => 18.0,
        BossKind::Stitch => 30.0,
    };
    let (drift, pace) = if omen == BossOmen::Roam {
        // Keep a standoff rather than climbing into the player: the omen is
        // "you cannot pick a corner", not "the body becomes a hazard".
        let side = if enemy.home_x < px { -1.0 } else { 1.0 };
        let want = (px + side * 150.0).clamp(120.0, WORLD_W - 120.0);
        enemy.home_x += (want - enemy.home_x) * (dt * 0.8).min(1.0);
        // A slower, wider weave reads as walking; the arena's own sway would
        // be lost on a body that is already moving.
        (base_drift * 0.45, 0.55)
    } else {
        (base_drift, 0.9)
    };
    let sway = (enemy.phase * pace).sin();
    let centre = enemy.home_x + sway * drift;
    enemy.rect.x = (centre - enemy.rect.w / 2.0).clamp(8.0, WORLD_W - enemy.rect.w - 8.0);

    // Below half health the boss stops waiting between patterns.
    let rage = enemy.hp * 2 <= enemy.max_hp;

    // Half health is a beat of its own, not just a faster timer.  The boss
    // roars once: it stops firing, the Game clears the field around it and
    // calls in help, and the second half starts from a clean screen.  It stays
    // damageable throughout, so the roar is a breather rather than a shield.
    if rage && !enemy.boss_broken {
        enemy.boss_broken = true;
        enemy.boss_break = BOSS_BREAK_TIME;
        enemy.boss_timer = 0.0;
        enemy.boss_pose = 0.0;
    }

    if enemy.boss_break > 0.0 {
        let before = enemy.boss_break;
        enemy.boss_break = (enemy.boss_break - dt).max(0.0);
        // Holding the wind-up timer keeps the cast pose and the halo up for
        // the whole roar; the pattern code below never sees it expire.
        enemy.boss_timer = enemy.boss_break;
        if before > 0.0 && enemy.boss_break <= 0.0 {
            enemy.fire_timer = BOSS_BREAK_RECOVER;
        }
        return;
    }

    if enemy.boss_timer > 0.0 {
        enemy.boss_timer -= dt;
        if enemy.boss_timer <= 0.0 {
            enemy.boss_timer = 0.0;
            boss_release(enemy, boss, px, py, rage, enemy.echo_wait, spawns, summons);
            enemy.boss_pose = BOSS_POSE_TIME;
            if omen == BossOmen::Echo && !enemy.echo_wait {
                // 回响: the same pattern again after a short beat, so the
                // gap the player just stepped into is no longer safe.  The
                // cycle only resumes once the second volley has landed.
                enemy.echo_wait = true;
                enemy.boss_timer = OMEN_ECHO_DELAY;
            } else {
                enemy.echo_wait = false;
                let gap = if rage { 1.15 } else { 1.75 };
                enemy.fire_timer = if omen == BossOmen::Swift {
                    gap * OMEN_SWIFT
                } else {
                    gap
                };
            }
        }
        return;
    }

    enemy.fire_timer -= dt;
    if enemy.fire_timer <= 0.0 {
        // Telegraphed wind-up: the boss plays its cast pose for this long, and
        // the player gets a beat to move before the pattern lands.  疾行
        // shortens the wait but never the warning: a fair tell is not the
        // part of the fight the omen is allowed to take away.
        let wind: f32 = if rage { 0.34 } else { 0.46 };
        enemy.boss_timer = if omen == BossOmen::Swift {
            (wind * 0.88).max(0.30)
        } else {
            wind
        };
    }
}

/// The eight attack scripts.  Each one answers "what do I have to *do* here?",
/// so the bosses read as different fights rather than different colours.
fn boss_release(
    enemy: &mut Enemy,
    boss: BossKind,
    px: f32,
    py: f32,
    rage: bool,
    echo: bool,
    spawns: &mut Vec<(f32, f32, f32, f32)>,
    summons: &mut Vec<(EnemyKind, f32)>,
) {
    use std::f32::consts::TAU;
    let cx = enemy.rect.x + enemy.rect.w / 2.0;
    let cy = enemy.rect.y + enemy.rect.h * 0.45;
    let base = (py - cy).atan2(px - cx);

    match boss {
        // 钟渊: a slow ring you walk through, plus one aimed round that does
        // not let you stand still while threading it.
        BossKind::Bell => {
            let count = if rage { 14 } else { 10 };
            let spin = enemy.phase * 0.7;
            for k in 0..count {
                let angle = k as f32 / count as f32 * TAU + spin;
                spawns.push((cx, cy, angle.cos() * 138.0, angle.sin() * 138.0));
            }
            spawns.push((cx, cy, base.cos() * 268.0, base.sin() * 268.0));
        }
        // 阴极: a fast aimed fan.  No bullet to dodge sideways — the answer is
        // to break line of sight or dash through the gap between shots.
        BossKind::Monitor => {
            let shots: &[i32] = if rage {
                &[-2, -1, 0, 1, 2, 3]
            } else {
                &[-1, 0, 1]
            };
            let speed = if rage { 330.0 } else { 296.0 };
            for &k in shots {
                let angle = base + k as f32 * 0.16;
                spawns.push((cx, cy, angle.cos() * speed, angle.sin() * speed));
            }
        }
        // 霜刃: blinks to the far side of the player, then cuts three ways.
        // The teleport is the attack; the shots only punish standing still.
        BossKind::Wraith => {
            // A 回响 volley is the afterimage cutting, not a second blink:
            // the body stays where it landed.
            if !echo {
                let behind = px + if px < WORLD_W * 0.5 { 132.0 } else { -132.0 };
                let target = behind.clamp(56.0, WORLD_W - 56.0);
                enemy.home_x = target;
                enemy.rect.x = target - enemy.rect.w / 2.0;
            }
            for k in -1..=1 {
                let angle = base + k as f32 * 0.34;
                spawns.push((cx, cy, angle.cos() * 312.0, angle.sin() * 312.0));
            }
        }
        // 骸冠: a full circle that forces movement, then two bodies to keep
        // the floor busy while the ring closes in.
        BossKind::Crown => {
            let count = if rage { 14 } else { 11 };
            for k in 0..count {
                let angle = k as f32 / count as f32 * TAU;
                spawns.push((cx, cy, angle.cos() * 120.0, angle.sin() * 120.0));
            }
            if !echo {
                summons.push((EnemyKind::Maw, (cx - 90.0).clamp(30.0, WORLD_W - 30.0)));
                if rage {
                    summons.push((EnemyKind::Drone, (cx + 90.0).clamp(30.0, WORLD_W - 30.0)));
                }
            }
        }
        // 轨噬: one heavy bolt down the barrel line, then two low rounds.  The
        // answer is to leave the ground, not to step sideways.
        BossKind::Rail => {
            let speed = if rage { 520.0 } else { 452.0 };
            spawns.push((cx, cy, base.cos() * speed, base.sin() * speed));
            for k in [-1.0f32, 1.0] {
                let angle = base + k * 0.44;
                spawns.push((cx, cy + 16.0, angle.cos() * 188.0, angle.sin() * 188.0));
            }
            if !echo {
                // a slower bolt a beat behind the first: the rail fires twice
                spawns.push((cx, cy - 10.0, base.cos() * 300.0, base.sin() * 300.0));
            }
        }
        // 巢母: a spiral.  Arms turn with the body, so the safe lane rotates
        // instead of sitting still, and you weave rather than stand.
        BossKind::Hive => {
            let arms = if rage { 5 } else { 4 };
            let spin = enemy.phase * 2.4;
            for k in 0..arms {
                let angle = spin + k as f32 * TAU / arms as f32;
                spawns.push((cx, cy, angle.cos() * 152.0, angle.sin() * 152.0));
            }
            spawns.push((cx, cy, base.cos() * 236.0, base.sin() * 236.0));
        }
        // 双生: two halves, two opinions.  The upper mouth fires down, the lower
        // fires up, so the two fans cross a third of the arena out: the gap you
        // walk through moves as you close in.
        BossKind::Stitch => {
            for k in [-1.0f32, 0.0, 1.0] {
                let spread = k * 0.18;
                let down = base + spread + 0.11;
                let up = base + spread - 0.11;
                spawns.push((cx - 4.0, cy - 26.0, down.cos() * 318.0, down.sin() * 318.0));
                spawns.push((cx - 4.0, cy + 26.0, up.cos() * 318.0, up.sin() * 318.0));
            }
        }
        // 雨幕: rain from above.  Columns bracket the player, so the safe gap
        // moves rather than sits.
        BossKind::Veil => {
            let lanes = if rage { 7 } else { 5 };
            let step = 78.0;
            let start = px - (lanes as f32 - 1.0) / 2.0 * step;
            for k in 0..lanes {
                let x = (start + k as f32 * step).clamp(12.0, WORLD_W - 12.0);
                spawns.push((x, 26.0, 0.0, 300.0));
            }
            for k in [-1.0f32, 1.0] {
                spawns.push((cx, cy, base.cos() * 200.0 + k * 40.0, base.sin() * 200.0));
            }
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
    /// Projectile look; `WeaponKind::style()` for the player, `ENEMY_STYLE` for
    /// hostile shots.  Kept on the bullet so a shot keeps its look even after
    /// the player swaps weapons mid-flight.
    pub style: u8,
    /// Extra bodies this shot may pass through (穿甲协议).
    pub pierce: u8,
    /// 灼热 / 弧光 / 冰结, from the gun's own affix.  Kept on the shot rather
    /// than read from the gun at hit time, so swapping mid-flight does not
    /// retroactively load a bullet that was already in the air.
    pub element: Element,
    /// Strength of that load, straight off the affix roll.
    pub potency: u8,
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
            style: 0,
            pierce: 0,
            element: Element::None,
            potency: 0,
        }
    }
}


#[derive(Clone, Debug)]
pub struct Pickup {
    pub active: bool,
    /// The gun itself: model, rarity and the affixes it rolled.  Two pickups
    /// sharing a sprite are still two different guns.
    pub roll: Roll,
    pub rect: Rect,
    pub phase: f32,
    /// Seconds left on the floor.  A gun nobody wants is clutter: it fades out
    /// after twenty seconds so a long room does not end up carpeted in spares.
    pub life: f32,
}

impl Pickup {
    pub fn new(roll: Roll, x: f32, y: f32) -> Self {
        Self {
            active: true,
            roll,
            rect: Rect::new(x, y, 30.0, 30.0),
            phase: 0.0,
            life: PICKUP_LIFE,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub rect: Rect,
    pub vx: f32,
    pub vy: f32,
    pub hp: i32,
    pub max_hp: i32,
    pub shield: i32,
    /// Shield the HUD scales against; the Aegis boon raises it.
    pub shield_cap: i32,
    pub on_ground: bool,
    pub facing: f32,
    pub aim_x: f32,
    pub aim_y: f32,
    pub invuln: f32,
    pub dash_cd: f32,
    pub dash_cd_max: f32,
    pub dash_time: f32,
    pub skill_cd: f32,
    /// The length of the current cooldown, so the HUD meter still reads full
    /// after 脉冲电容 shortens it.
    pub skill_cd_max: f32,
    pub fire_cd: f32,
    pub damage: i32,
    /// Walk-cycle clock. Advances with movement speed so the frame sequence
    /// stays in step with actual motion instead of global time.
    pub anim: f32,
    /// Muzzle-kick amount, 1.0 right after firing and easing back to 0.
    pub recoil: f32,
    /// Countdowns that drive the attack / skill / hurt animation tracks. They
    /// run down on their own so a one-shot animation cannot stick.
    pub attack_time: f32,
    pub skill_time: f32,
    pub hurt_time: f32,
    /// 落地后的回弹倒计时（秒）：起跳落回地面那一下压扁一点再弹回来。
    pub land_time: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            rect: Rect::new(64.0, 424.0 - 104.0 * ACTOR_SCALE, 40.0 * ACTOR_SCALE, 104.0 * ACTOR_SCALE),
            vx: 0.0,
            vy: 0.0,
            hp: 5,
            max_hp: 5,
            shield: 2,
            shield_cap: 6,
            on_ground: false,
            facing: 1.0,
            aim_x: 1.0,
            aim_y: 0.0,
            invuln: 0.0,
            dash_cd: 0.0,
            dash_cd_max: 0.9,
            dash_time: 0.0,
            skill_cd: 0.0,
            skill_cd_max: 0.0,
            fire_cd: 0.0,
            damage: 1,
            anim: 0.0,
            recoil: 0.0,
            attack_time: 0.0,
            skill_time: 0.0,
            hurt_time: 0.0,
            land_time: 0.0,
        }
    }
}

impl Player {
    /// Build the run's hero.  The three permanent upgrades land first, then the
    /// character's own row, so a hero's weakness cannot be bought away and a
    /// hero's strength always reads on the roster card.
    fn from_save(save: &SaveData, hero: usize) -> Self {
        Self::with_bonus(save, hero, talents::of(save).bonus())
    }

    /// Same, with the board already summed.  `refresh_player` keeps the total
    /// on `Game` so the combat code can read it per shot without walking a
    /// thousand nodes every frame.
    fn with_bonus(save: &SaveData, hero: usize, talent: talents::Bonus) -> Self {
        let spec = hero_spec(hero);
        let mut p = Player::default();
        p.max_hp = (5 + save.vitality as i32 + spec.hp + talent.max_hp).max(2);
        p.hp = p.max_hp;
        p.shield_cap = (6 + spec.shield + talent.shield_cap).max(1)
            // 行者: the one ending you cannot un-answer.  It leaves a permanent
            // cell of rift energy on the frame, so a walker's runs start one
            // shield wider for good.
            + i32::from(save.endings & ENDING_WALKER != 0);
        p.shield = (2 + spec.shield).min(p.shield_cap);
        p.damage = 1 + save.damage as i32 + talent.damage;
        p.dash_cd_max = ((0.9 * 0.92_f32.powi(save.dash as i32) * spec.dash)
            * (1.0 - talent.dash))
            .max(0.4);
        p
    }
}

/// What the X button does.  Each hero owns exactly one of these, and the
/// cooldown that gates it lives in `HeroSpec` — no skill reads a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillKind {
    /// 电磁脉冲弹: clears the nearby barrage and stuns the bodies inside it.
    Emp,
    /// 碎片虹吸: drags every loose coin and drop in, then a short sprint.
    Siphon,
    /// 幽灵潜行: goes untouchable and unseen for a few seconds.
    Cloak,
    /// 壁垒冲击: a shoulder charge that is invulnerable on the way through.
    Charge,
    /// 畸变爆发: doubles the build for eight seconds, then takes a heart.
    Surge,
    /// 亡者回响: one damage wave across the whole room.
    Echo,
    /// 裂隙折跃: a short blink through fire, then a window of extra damage.
    Blink,
}

/// One of the seven.  Everything that makes a hero feel different is in this
/// row: the passive is a set of named numbers read at their own point of use,
/// and the skill is one dispatched verb.
///
/// The old build put every hero on the same stat block and handed all seven
/// the same EMP, which is why the roster board used to say "外形只影响外观".
/// That sentence is gone and so is the design it described.
pub struct HeroSpec {
    /// Sheet index, and the key every passive reads to find its owner.
    pub id: usize,
    /// 定位, one line, drawn under the name on the roster card.
    pub role: &'static str,
    pub passive: &'static str,
    pub passive_desc: &'static str,
    pub skill: &'static str,
    pub skill_desc: &'static str,
    pub kind: SkillKind,
    pub cd: f32,
    /// Echoes needed to open the character.  Zero for the two starters.
    pub unlock: u32,
    /// Extra health and shield cells on top of the base five and two.
    pub hp: i32,
    pub shield: i32,
    /// Walk multiplier, applied with the weather and the Sprint boons.
    pub speed: f32,
    /// Flat damage on every shot.
    pub power: i32,
    /// Damage removed from every hit that lands.
    pub armor: i32,
    /// Multiplies the drop roll and the coin purse.
    pub luck: f32,
    pub pay: f32,
    /// Dash cooldown multiplier.
    pub dash: f32,
    /// Accent for the roster card, the HUD skill block and the toast.
    pub accent: (u8, u8, u8),
}

/// Sheet order, so index 0 is also the CH-001 sprite the game boots into.
pub static HEROES: [HeroSpec; HERO_COUNT] = [
    HeroSpec {
        id: 0,
        role: "均衡",
        passive: "制式武装",
        passive_desc: "枪械基础伤害 +1，射击加成收益更高",
        skill: "电磁脉冲弹",
        skill_desc: "清空近身弹幕，震停 120 内的敌人",
        kind: SkillKind::Emp,
        cd: 18.0,
        unlock: 0,
        hp: 0,
        shield: 0,
        speed: 1.0,
        power: 1,
        armor: 0,
        luck: 1.0,
        pay: 1.0,
        dash: 1.0,
        accent: (0, 229, 255),
    },
    HeroSpec {
        id: 1,
        role: "资源",
        passive: "数据掠夺",
        passive_desc: "数据币 +40%，掉落与枪的运气 +30%",
        skill: "碎片虹吸",
        skill_desc: "把全场的币与掉落吸到脚下，4 秒提速",
        kind: SkillKind::Siphon,
        cd: 22.0,
        unlock: 0,
        hp: 0,
        shield: 1,
        speed: 1.0,
        power: 0,
        armor: 0,
        luck: 1.3,
        pay: 1.4,
        dash: 1.0,
        accent: (0, 255, 153),
    },
    HeroSpec {
        id: 2,
        role: "隐匿",
        passive: "数字虚化",
        passive_desc: "每局一次：致命伤害化作虚影，原地脱身",
        skill: "幽灵潜行",
        skill_desc: "3 秒隐身免伤，结束前一刻伤害翻倍",
        kind: SkillKind::Cloak,
        cd: 20.0,
        unlock: 90,
        hp: 0,
        shield: 0,
        speed: 1.06,
        power: 0,
        armor: 0,
        luck: 1.0,
        pay: 1.0,
        dash: 0.88,
        accent: (255, 92, 220),
    },
    HeroSpec {
        id: 3,
        role: "重装",
        passive: "义体重甲",
        passive_desc: "护盾上限 +4，每次受伤 -1，移速 -12%",
        skill: "壁垒冲击",
        skill_desc: "前冲 340，途中无敌并把撞到的敌人推开",
        kind: SkillKind::Charge,
        cd: 25.0,
        unlock: 120,
        hp: 2,
        shield: 4,
        speed: 0.88,
        power: 1,
        armor: 1,
        luck: 1.0,
        pay: 1.0,
        dash: 1.0,
        accent: (255, 156, 48),
    },
    HeroSpec {
        id: 4,
        role: "增幅",
        passive: "裂隙共鸣",
        passive_desc: "每 8 点增幅伤害 +1",
        skill: "畸变爆发",
        skill_desc: "8 秒内伤害 +50%、射速 +40%，结束扣 1 点生命上限",
        kind: SkillKind::Surge,
        cd: 24.0,
        unlock: 150,
        hp: 0,
        shield: 1,
        speed: 1.0,
        power: 0,
        armor: 0,
        luck: 1.1,
        pay: 1.0,
        dash: 1.0,
        accent: (168, 120, 255),
    },
    HeroSpec {
        id: 5,
        role: "猎杀",
        passive: "轮回记忆",
        passive_desc: "本房每 8 次击杀伤害 +1，离房清零",
        skill: "亡者回响",
        skill_desc: "全屏攻击波，对每个敌人造成 3 点伤害",
        kind: SkillKind::Echo,
        cd: 21.0,
        unlock: 180,
        hp: 0,
        shield: 0,
        speed: 1.0,
        power: 0,
        armor: 0,
        luck: 1.05,
        pay: 1.1,
        dash: 1.0,
        accent: (255, 72, 88),
    },
    HeroSpec {
        id: 6,
        role: "双轨",
        passive: "二元共存",
        passive_desc: "生命上限 -2，护盾上限 +5，冲刺冷却 -28%",
        skill: "裂隙折跃",
        skill_desc: "瞬移 180 穿过弹幕，随后 4 秒伤害 +30%",
        kind: SkillKind::Blink,
        cd: 16.0,
        unlock: 240,
        hp: -2,
        shield: 5,
        speed: 1.08,
        power: 0,
        armor: 0,
        luck: 1.0,
        pay: 1.0,
        dash: 0.72,
        accent: (255, 215, 0),
    },
];

/// Named indices for the passives that hook into the damage path, so a call
/// site says which hero it means instead of carrying a bare number.
pub const HERO_GHOST: usize = 2;
/// 4 = 增幅（裂隙共鸣）.  Named for the passive it keys, not for 夜刃's blink:
/// the constant used to be `HERO_WARP`, which read like the wrong hero.
pub const HERO_SURGE: usize = 4;
pub const HERO_HUNTER: usize = 5;

/// The spec for a hero index, clamped so a hand-edited save cannot panic.
pub fn hero_spec(index: usize) -> &'static HeroSpec {
    &HEROES[index.min(HERO_COUNT - 1)]
}

/// Encounter shape: every room rolls 2-5 waves of 10 monsters, and the final
/// wave brings one violet elite along.
///
/// A wave used to be sixteen bodies over eight columns.  On a 640 px window
/// that meant two or three monsters standing shoulder to shoulder on screen
/// at all times, and a long room ran to a hundred and thirty kill.  Ten over
/// five columns leaves a gap between bodies the player can actually walk
/// through, so the room reads as a fight instead of a wall.
pub const WAVE_SIZE: usize = 10;
pub const ELITES_IN_LAST_WAVE: usize = 1;
/// How many columns a wave is dealt across.  Ten bodies over five columns
/// leaves roughly 200 px between neighbours in the 1280 px room.
const WAVE_COLUMNS: usize = 5;
/// The hero's quiet zone.  Nothing lands behind the back or right under the
/// feet: walking into a room and finding a body already at your shoulder reads
/// as a cheap hit, not an ambush.  The two numbers differ because the front
/// of the hero is where the fight is supposed to be.
const QUIET_BEHIND: f32 = 250.0;
const QUIET_AHEAD: f32 = 130.0;
/// A whole beat between waves, so clearing one is a breath rather than a
/// trigger for the next wall to arrive.
pub const WAVE_GAP: f32 = 1.25;
const MIN_WAVES: u32 = 2;
const MAX_WAVES: u32 = 5;
const FLOOR_Y: f32 = 424.0;
/// Chance a normal monster leaves loot, and the hard cap on live drops.
const DROP_CHANCE: f32 = 0.14;
const MAX_DROPS: usize = 8;
/// What a normal body can drop (shards weigh double) and what an elite pays
/// out.  Kept as data so the drop table can be checked against `DropKind::ALL`
/// instead of drifting away from it.
const NORMAL_DROPS: [DropKind; 5] = [
    DropKind::Shard,
    DropKind::Shard,
    DropKind::Medkit,
    DropKind::Cell,
    DropKind::Pad,
];
/// Elites pay the two run-defining drops or, one time in five, a pet egg.
const ELITE_DROPS: [DropKind; 3] = [DropKind::Card, DropKind::Meltdown, DropKind::Egg];
/// A rare normal kill can also leave an egg, so a run that skips elites still
/// gets to meet the pet system.  Luck scales it like the other loot.
const EGG_DROP_CHANCE: f32 = 0.035;
/// Chance a normal monster gives up a gun, capped like the loot above.  One in
/// eleven trash bodies lands roughly two guns per room, so a room never feels
/// empty of choices, and every elite drops one for certain.
const GUN_DROP_CHANCE: f32 = 0.09;
const MAX_PICKUPS: usize = 3;
/// How long a dropped gun stays on the floor.  Long enough to finish the fight
/// in front of you, short enough that the room does not become a gun rack.
/// 站着的呼吸速率：一秒推进多少动画帧。
///
/// 角色表的待机是四帧一循环，7 fps 的播放速度下 0.57 秒就是一次"呼吸"，
/// 那是刚跑完的人在喘。真人静立大约 3~4 秒一次，像素动作又需要一点可读
/// 的动势，所以取 0.34：约 1.7 秒一循环，比原来慢一半以上，站着不动
/// 不再像在抖。菜单里的角色也用这一条，和局内是同一个呼吸。
pub const IDLE_RATE: f32 = 0.34;

/// 主角动作的时长（秒）。攻击、技能、受击表都只有四帧或两帧，这里按各自
/// 帧率把一轮播满：状态倒计时与绘制共用一个数，帧不会在倒计时结束前
/// 绕回起手帧，也不会在倒计时之后还停在最后一帧。落地压缩同样按这个
/// 时长回弹。
pub const ATTACK_ANIM: f32 = 0.24;
pub const SKILL_ANIM: f32 = 0.40;
pub const HURT_ANIM: f32 = 0.28;
pub const LAND_ANIM: f32 = 0.16;

pub const PICKUP_LIFE: f32 = 20.0;
/// The last stretch of that life is spent blinking, so leaving a good gun
/// behind is a choice and not something that happens while you look away.
pub const PICKUP_FADE: f32 = 3.5;
/// Chain window: a kill this soon after the last one keeps the chain alive.
const COMBO_WINDOW: f32 = 1.8;
/// Echoes paid for finishing a wave / clearing a room.
const WAVE_CLEAR_BONUS: u32 = 2;
/// Fade-in window for newly spawned monsters.
pub const SPAWN_TIME: f32 = 0.45;
/// A monster only opens fire once it is this close, in world pixels.  The
/// window is a little wider than the 640 px viewport, so anything already on
/// screen is a threat — but the far half of the room stops sniping through
/// the wall of the camera.  Shots the player cannot see coming are the main
/// reason a full room felt unfair rather than hard.
pub const FIRE_RANGE: f32 = 380.0;
const ROOM_CLEAR_BONUS: u32 = 10;
/// Data coins: local currency, wiped at the end of a run.
const KILL_COINS: u32 = 1;
const ELITE_COINS: u32 = 6;
const ROOM_COINS: u32 = 8;
/// 风险节点：两波短促的精英混编，结算双倍。
const RISK_WAVES: u32 = 2;
const RISK_ELITE_PER_WAVE: usize = 1;
/// Elite node shape: a short, sharp climax instead of a long wave.
const ELITE_PACK: usize = 3;
const ELITE_ESCORT: usize = 2;
/// Guard cells an Aegis elite starts with, and the seconds it has to go
/// untouched before one grows back.
pub const AFFIX_GUARD_CELLS: i32 = 3;
pub const AFFIX_GUARD_REGEN: f32 = 3.4;
/// How often a Caller elite brings in help.
pub const AFFIX_CALL_INTERVAL: f32 = 6.0;
/// Each split child carries this share of the parent's health.
pub const AFFIX_SPLIT_SHARE: f32 = 0.4;
pub const AFFIX_BURST_SHOTS: usize = 12;
/// Coins an affixed elite pays on top of the plain elite purse.
const AFFIX_COINS: u32 = 6;
/// Boss node: one finale per run, recoloured across this many palettes.  233
/// is not a round number on purpose — with a golden-angle hue step every index
/// lands somewhere the previous ones did not, so the eye never meets the same
/// boss twice.
pub const BOSS_VARIANT_COUNT: u32 = 233;

/// 区主台词在屏幕下沿停留的秒数。 够读完一行，又不至于一直压着它的脚。
pub const BOSS_LINE_TIME: f32 = 7.0;
const BOSS_CONTACT_DAMAGE: i32 = 2;
/// How long the death pose and the firing pose stay on screen.
pub const BOSS_DEATH_TIME: f32 = 0.95;
pub const BOSS_POSE_TIME: f32 = 0.55;
/// The half-health roar: long enough to read as a breath, short enough that
/// the player does not stand around waiting for the fight to resume.
pub const BOSS_BREAK_TIME: f32 = 1.15;
/// Grace after the roar, so the second half does not open with a pattern
/// landing on the frame the boss comes back.
pub const BOSS_BREAK_RECOVER: f32 = 0.85;
/// The finale's weather, one omen per run.  Every omen is applied inside
/// `boss_step`, so the five scripts stay the documented five moves; an omen
/// changes the shape of the asking, never the vocabulary.
pub const OMEN_SWIFT: f32 = 0.72;
pub const OMEN_ECHO_DELAY: f32 = 0.26;
pub const OMEN_SWARM_FIRST: f32 = 6.0;
pub const OMEN_SWARM_PERIOD: f32 = 8.0;
/// A boss pays like six rooms: it is the run's payday before the wheel spins.
const BOSS_COINS: u32 = ROOM_COINS * 6;
/// 守门房先走两波普通怪，守门人自己就是压轴。波次表不再单独塞精英：
/// 一个血条加十个杂兵挤在同一间房里，读不出"守门"这件事。
/// 守门人付终章的一半。它是路上的一道关，不是这趟的终点。
/// Loot magnetism: pulls within this radius at this speed (px/s).
const MAGNET_RANGE: f32 = 54.0;
const MAGNET_SPEED: f32 = 240.0;

#[allow(dead_code)] // 词缀/深度/主题/变体是这一房的身份，读数与测试都读它
struct RoomDef {
    platforms: Vec<Rect>,
    /// The bestiary this room draws its waves from.
    cast: &'static [EnemyKind],
    /// The guns this room can hand out.  Nothing is placed on the floor any
    /// more: a body has to fall before a gun appears, and it comes from this
    /// list, so a room's guns still match its theme.
    weapon_pool: &'static [WeaponKind],
    /// Which rule this particular room runs under.
    affix: RoomAffix,
    /// How deep into the rift the room sits: 浅层 / 深层 / 核层 / 末层.
    depth: usize,
    theme: usize,
    variant: usize,
}

/// What lives and shoots in a painted theme.  Layout and loot come from the
/// skeleton, so a theme only has to name its roster.
///
/// Each room owns its cast: two monsters, always the same two, in a fixed
/// order.  A theme used to fall through to a four-kind default, which made the
/// last painted room a soup of the whole bestiary and left the other six rooms
/// feeling interchangeable.  The data room is the one deliberate exception —
/// it is the room that steals frames from everywhere else, so it fields three.
struct ThemeRoster {
    cast: &'static [EnemyKind],
    weapon_pool: &'static [WeaponKind],
}

fn theme_roster(theme: usize) -> ThemeRoster {
    match theme {
        // 雨街: patrol craft over street cleaners.
        0 => ThemeRoster {
            cast: &[EnemyKind::Drone, EnemyKind::Cleaner],
            weapon_pool: &[
                WeaponKind::Pulse,
                WeaponKind::Trigger,
                WeaponKind::TwinPulse,
                WeaponKind::Nail,
                WeaponKind::Buzz,
                WeaponKind::Rail,
            ],
        },
        // 塌楼: brawlers and rollers in the rubble.
        1 => ThemeRoster {
            cast: &[EnemyKind::Cleaner, EnemyKind::Orb],
            weapon_pool: &[
                WeaponKind::Scatter,
                WeaponKind::Grit,
                WeaponKind::Shard,
                WeaponKind::Prism,
                WeaponKind::Lens,
                WeaponKind::Bead,
            ],
        },
        // 灰烬: crawlers that roll out of the cinders.
        2 => ThemeRoster {
            cast: &[EnemyKind::Maw, EnemyKind::Orb],
            weapon_pool: &[
                WeaponKind::Siege,
                WeaponKind::Meteor,
                WeaponKind::Grenade,
                WeaponKind::Frost,
                WeaponKind::Triple,
                WeaponKind::Coil,
            ],
        },
        // 冷雾: casters and their weather.
        3 => ThemeRoster {
            cast: &[EnemyKind::Mage, EnemyKind::Cloud],
            weapon_pool: &[
                WeaponKind::Edge,
                WeaponKind::Tendril,
                WeaponKind::TwinBlade,
                WeaponKind::Ring,
                WeaponKind::Orb,
                WeaponKind::Arc,
            ],
        },
        // 雷暴: the storm above, the drone below.
        4 => ThemeRoster {
            cast: &[EnemyKind::Cloud, EnemyKind::Drone],
            weapon_pool: &[
                WeaponKind::Storm,
                WeaponKind::Arc,
                WeaponKind::Coil,
                WeaponKind::Lance,
                WeaponKind::Plasma,
                WeaponKind::Beacon,
            ],
        },
        // 数据区: the one mixed room — three kinds, because it is the room
        // that copies everything else.
        5 => ThemeRoster {
            cast: &[EnemyKind::Mage, EnemyKind::Cloud, EnemyKind::Drone],
            weapon_pool: &[
                WeaponKind::Beacon,
                WeaponKind::Ray,
                WeaponKind::Crystal,
                WeaponKind::Singularity,
                WeaponKind::Flare,
                WeaponKind::Neutron,
            ],
        },
        // 尘室: a slow, ground-only room.
        6 => ThemeRoster {
            cast: &[EnemyKind::Maw, EnemyKind::Cleaner],
            weapon_pool: &[
                WeaponKind::Slug,
                WeaponKind::Dart,
                WeaponKind::Shardlet,
                WeaponKind::Scatter,
                WeaponKind::Edge,
                WeaponKind::Trigger,
            ],
        },
        // 裂隙外围: the core's own shore — casters standing in the tear,
        // and the guns that bend space instead of throwing bullets.
        _ => ThemeRoster {
            cast: &[EnemyKind::Mage, EnemyKind::Orb],
            weapon_pool: &[
                WeaponKind::Singularity,
                WeaponKind::Flare,
                WeaponKind::Neutron,
                WeaponKind::Tendril,
                WeaponKind::TwinBlade,
                WeaponKind::Ray,
            ],
        },
    }
}

/// Anything above this height counts as the upper tier and is mirrored into
/// the same band on the far side; below it the ledges stay near the floor.
const TIER_SPLIT: f32 = 296.0;
/// Mirroring clamps the two tiers into these bands so a catwalk can never be
/// dragged down to head height, nor a step lifted out of a jump.
const TIER_TOP: f32 = 288.0;
const TIER_BOTTOM: f32 = 300.0;

// Near-half skeletons, in 640 px space, floor excluded.  A jump clears roughly
// 170 px, so every ledge here is either reachable from the floor or from the
// step before it.
const LEDGES: [(f32, f32, f32); 2] = [(160.0, 344.0, 150.0), (400.0, 300.0, 124.0)];
const TWIN_TIER: [(f32, f32, f32); 4] = [
    (108.0, 352.0, 130.0),
    (470.0, 352.0, 110.0),
    (206.0, 258.0, 170.0),
    (430.0, 264.0, 140.0),
];
const STAIRS: [(f32, f32, f32); 4] = [
    (64.0, 360.0, 110.0),
    (206.0, 314.0, 110.0),
    (348.0, 268.0, 110.0),
    (490.0, 306.0, 104.0),
];
const PIT: [(f32, f32, f32); 3] = [
    (104.0, 350.0, 124.0),
    (424.0, 350.0, 124.0),
    (252.0, 262.0, 136.0),
];
const TOWERS: [(f32, f32, f32); 4] = [
    (136.0, 352.0, 104.0),
    (136.0, 286.0, 104.0),
    (404.0, 342.0, 104.0),
    (404.0, 272.0, 104.0),
];
const BRIDGE: [(f32, f32, f32); 1] = [(148.0, 308.0, 344.0)];
// A canopy with no way up would be scenery: two perches at jump range carry
// the climb to the roof walk.
const CANOPY: [(f32, f32, f32); 4] = [
    (44.0, 336.0, 98.0),
    (498.0, 336.0, 98.0),
    (56.0, 266.0, 200.0),
    (330.0, 266.0, 214.0),
];
const SPLIT: [(f32, f32, f32); 4] = [
    (56.0, 352.0, 140.0),
    (300.0, 352.0, 140.0),
    (516.0, 340.0, 108.0),
    (176.0, 260.0, 132.0),
];
const NEST: [(f32, f32, f32); 3] = [
    (196.0, 340.0, 244.0),
    (52.0, 310.0, 92.0),
    (498.0, 310.0, 92.0),
];

/// Nine platform skeletons.  A room is a painted theme crossed with one of
/// these, so the same backdrop can be walked as a single span, a staircase, a
/// pit or a two-tier gallery without repainting it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    Ledges,
    TwinTier,
    Stairs,
    Pit,
    Towers,
    Bridge,
    Canopy,
    Split,
    Nest,
}

impl Layout {
    pub const ALL: [Layout; 9] = [
        Layout::Ledges,
        Layout::TwinTier,
        Layout::Stairs,
        Layout::Pit,
        Layout::Towers,
        Layout::Bridge,
        Layout::Canopy,
        Layout::Split,
        Layout::Nest,
    ];

    /// The skeleton a room wears.  Themes rotate the order, so two themes that
    /// share a variant number never share a silhouette on the route.
    pub fn of(theme: usize, variant: usize) -> Layout {
        Layout::ALL[(theme + variant) % Layout::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        match self {
            Layout::Ledges => "单层台地",
            Layout::TwinTier => "双层回廊",
            Layout::Stairs => "阶梯井",
            Layout::Pit => "断口坑",
            Layout::Towers => "双塔台",
            Layout::Bridge => "长桥",
            Layout::Canopy => "高层天棚",
            Layout::Split => "三段台",
            Layout::Nest => "环巢",
        }
    }

    pub fn near(self) -> &'static [(f32, f32, f32)] {
        match self {
            Layout::Ledges => &LEDGES,
            Layout::TwinTier => &TWIN_TIER,
            Layout::Stairs => &STAIRS,
            Layout::Pit => &PIT,
            Layout::Towers => &TOWERS,
            Layout::Bridge => &BRIDGE,
            Layout::Canopy => &CANOPY,
            Layout::Split => &SPLIT,
            Layout::Nest => &NEST,
        }
    }

    /// A room with something to climb gets a second connector across the seam,
    /// so both tiers run the full width of the world.
    pub fn has_upper(self) -> bool {
        self.near().iter().any(|&(_, y, _)| y < TIER_SPLIT)
    }
}

/// The painted themes were authored for one screen.  A room now covers two
/// screens: keep the hand-placed near half, mirror its ledges into the far
/// half inside their own tier, and add the connectors that make the walk
/// between the halves its own set of jumps.
fn expand_platforms(layout: Layout, variant: usize) -> Vec<Rect> {
    let near = layout.near();
    let mut out = Vec::with_capacity(near.len() * 2 + 3);
    out.push(Rect::new(0.0, FLOOR_Y, WORLD_W, 56.0));
    for &(x, y, w) in near {
        out.push(Rect::new(x, y, w, 16.0));
    }
    for (index, &(x, y, w)) in near.iter().enumerate() {
        let fx = (WORLD_W - x - w - 28.0).clamp(20.0, WORLD_W - w - 20.0);
        let bob = ((variant + index) % 3) as f32 * 6.0 - 6.0;
        let fy = if y < TIER_SPLIT {
            (y + bob).clamp(244.0, TIER_TOP)
        } else {
            (y + bob).clamp(TIER_BOTTOM, 362.0)
        };
        out.push(Rect::new(fx, fy, w, 16.0));
    }
    out.push(Rect::new(
        548.0 + (variant % 2) as f32 * 22.0,
        336.0,
        152.0,
        16.0,
    ));
    if layout.has_upper() {
        out.push(Rect::new(
            790.0 - (variant % 3) as f32 * 20.0,
            266.0,
            144.0,
            16.0,
        ));
    }
    out
}


/// 每主题十四个地标名。888 个房名由「地标 + 层数」拼出来：八主题 ×
/// 十四地标 × 八层 = 896，取前 888 个，正好盖满整池，不用手写 888 条。
pub const LANDMARKS_PER_THEME: usize = 14;

pub const LANDMARKS: [[&str; LANDMARKS_PER_THEME]; THEME_COUNT] = [
    // 0 霓虹街巷
    [
        "雨夜天桥", "霓虹后巷", "招牌夹道", "高架雨棚", "双层骑楼", "天际连廊", "检票阶梯",
        "隧道天桥", "霓虹深井", "广告塔底", "雨夜码头", "铁轨深井", "换乘连廊", "末班列车",
    ],
    // 1 缓存废区
    [
        "崩塌晶格", "晶体回廊", "碎晶穹顶", "晶脉深井", "晶簇悬台", "断晶阶梯", "晶洞裂隙",
        "晶桥残段", "晶体天井", "碎晶夹层", "断层平台", "倒悬楼群", "残页天井", "删除栈道",
    ],
    // 2 欲望熔炉
    [
        "熔核圣坛", "熔渣通道", "火种祭坛", "熔炉腹地", "炽流高台", "熔池栈道", "焦塔双阶",
        "熔心穹室", "铁渣天桥", "熔渣竖井", "赌桌高台", "打赏灯廊", "直播栈桥", "燃尽回廊",
    ],
    // 3 记忆坟场
    [
        "静谧墓园", "骨碑林", "无名墓道", "亡者回廊", "墓碑阶梯", "瘴气天井", "悬棺高台",
        "骨灰穹顶", "残响墓室", "空棺长廊", "录音竖井", "旧影栈道", "忘川阶梯", "终末墓门",
    ],
    // 4 静电码头
    [
        "雷暴港区", "集装箱场", "潮汐码头", "港区双层", "龙门吊架", "暴雨舷梯", "锚链竖井",
        "集箱天桥", "吊臂栈道", "静电雾廊", "跨海桁架", "货柜深井", "潮汐平台", "无面栈桥",
    ],
    // 5 广告塔内
    [
        "漩涡回廊", "数据洪流", "光纤迷宫", "反色天井", "数据深井", "光缆双廊", "缓流平台",
        "碎片回廊", "广告竖井", "霓虹穹顶", "投屏长廊", "信号栈道", "副本夹层", "像素塔心",
    ],
    // 6 排水数渠
    [
        "废弃站台", "末班车台", "信号塔下", "站台夹层", "铁轨暗渠", "换乘暗廊", "闸机阶梯",
        "暗渠天桥", "排水深井", "倒灌栈道", "水线回廊", "暗渠穹顶", "泵房高台", "断轨尽头",
    ],
    // 7 裂隙外围
    [
        "断裂视界", "裂隙栈桥", "噪声回廊", "缝隙高台", "虚空吊桥", "错位天井", "折叠阶梯",
        "静默穹室", "残片浮台", "边界竖井", "尽头栈道", "回声平台", "无字碑廊", "核前厅",
    ],
];

/// 变体落到第几层：零层就是这间房本身，往后是同名房更深的版本。
const GRADE_MARKS: [&str; 8] = ["", "二", "三", "四", "五", "六", "七", "末"];

/// 一间房的名字。地标给地点，层数给"同一地点再往下走了几层"。
pub fn room_title(room: usize) -> String {
    let room = room.min(ROOM_COUNT - 1);
    let theme = room % THEME_COUNT;
    let variant = room / THEME_COUNT;
    let landmark = variant % LANDMARKS_PER_THEME;
    let grade = (variant / LANDMARKS_PER_THEME).min(GRADE_MARKS.len() - 1);
    let name = LANDMARKS[theme][landmark];
    if grade == 0 {
        name.to_string()
    } else {
        format!("{}·{}", name, GRADE_MARKS[grade])
    }
}

/// One stop on the route.  The plan calls for a chapter-by-chapter descent:
/// seven regions, each with its own keeper named in the brief, ending at the
/// core.  A run visits one room per stop, so the route bar is the table of
/// contents and the room's toast is the section header.
pub struct Chapter {
    /// 序章 / 第一章 … 终章
    pub name: &'static str,
    /// The region this stop is set in.
    pub region: &'static str,
    /// One line of setting, short enough for a handheld banner.
    pub line: &'static str,
    /// Who stands at the end of the region: the body every floor's boss cell
    /// answers to.  Seven floors, seven keepers, seven silhouettes borrowed
    /// from the five the game already draws.
    pub keeper: &'static str,
    /// 进门第一句。区主先开口，玩家才知道自己站到了谁的地盘上。
    pub taunt: &'static str,
}

pub const CHAPTERS: [Chapter; NODE_COUNT] = [
    Chapter {
        name: "序章",
        region: "末班车",
        line: "第一次睁眼，灯还没亮。",
        keeper: "无人守门",
        taunt: "灯还没亮，先别急着往里走。",
    },
    Chapter {
        name: "第一章",
        region: "霓虹街巷",
        line: "雨夜招牌一亮一灭，无人机在数人头。",
        keeper: "广告巡猎者",
        taunt: "你身上的光，比这条街的招牌好认。",
    },
    Chapter {
        name: "第二章",
        region: "缓存废区",
        line: "被删掉的街区堆在一起，楼倒着长。",
        keeper: "删除执刀人",
        taunt: "这一层的东西都被删过。你也不例外。",
    },
    Chapter {
        name: "第三章",
        region: "欲望熔炉",
        line: "消费、赌局、直播，颜色艳得刺眼。",
        keeper: "狂欢主神",
        taunt: "下场的人都会打赏。你打算给多少？",
    },
    Chapter {
        name: "第四章",
        region: "记忆坟场",
        line: "同一个死亡现场，循环播放。",
        keeper: "亡忆集合体",
        taunt: "我们认得你。你已经死过很多遍了。",
    },
    Chapter {
        name: "第五章",
        region: "静电码头",
        line: "倒着下的雨，和一整片静电雾。",
        keeper: "码头无面者",
        taunt: "潮水带不走的东西，我替你收着。",
    },
    Chapter {
        name: "终章",
        region: "裂隙核心",
        line: "一座一直重复运行的车站。",
        keeper: "原始回响",
        taunt: "坐下来。这一班车还没开。",
    },
];

/// 一层区主的分量：进得越深，身体越硬、赏得越多。
///
/// 七个区主共用五副剪影，靠血条和台词区分彼此；终章记 1.0，序章只有
/// 一半出头——第一层是练手的地方，不该一进门就撞墙。
pub fn floor_boss_scale(floor: usize) -> f32 {
    match floor.min(NODE_COUNT - 1) {
        0 => 0.52,
        1 => 0.60,
        2 => 0.68,
        3 => 0.78,
        4 => 0.86,
        5 => 0.93,
        _ => 1.0,
    }
}

/// 一层区主的赏金：序章只给一次清房的量，终章最厚。
pub fn floor_boss_coins(floor: usize) -> u32 {
    match floor.min(NODE_COUNT - 1) {
        0 => ROOM_COINS,
        1 => ROOM_COINS + ROOM_COINS / 2,
        2 => ROOM_COINS * 2,
        3 => ROOM_COINS * 3,
        4 => ROOM_COINS * 4,
        5 => ROOM_COINS * 5,
        _ => BOSS_COINS,
    }
}

/// 结局: the three answers the core accepts.  Bits live in `SaveData.endings`.
pub const ENDING_SEAL: u32 = 0b001;
pub const ENDING_TAKE: u32 = 0b010;
pub const ENDING_WALKER: u32 = 0b100;
pub const ENDING_COUNT: usize = 3;

pub struct Ending {
    pub bit: u32,
    /// 结局 A / 结局 B / 隐藏结局
    pub tag: &'static str,
    pub title: &'static str,
    /// What the core is told, shown on the card face.
    pub choice: &'static str,
    /// What it costs, shown under the choice.
    pub body: &'static str,
    /// The neon sign this answer lights in the station.
    pub badge: &'static str,
}

pub const ENDINGS: [Ending; ENDING_COUNT] = [
    Ending {
        bit: ENDING_SEAL,
        tag: "结局 A",
        title: "封口",
        choice: "关闭裂隙",
        body: "所有残响者的记忆一起被封存。城恢复正常，你成了普通市民，却总觉得自己在等一班不存在的车。",
        badge: "平静的灯",
    },
    Ending {
        bit: ENDING_TAKE,
        tag: "结局 B",
        title: "接管",
        choice: "把裂隙接进城市",
        body: "不关闭它，让城学会与它共存。代价是所有人都会偶尔看见另一个世界。",
        badge: "不熄的城",
    },
    Ending {
        bit: ENDING_WALKER,
        tag: "隐藏结局",
        title: "行者",
        choice: "不回答",
        body: "你不再是人，也不再是探员，成为裂隙与现实之间的引路人——无铭。",
        badge: "无铭",
    },
];

/// 成就灯牌: the wall above the cabinet.  A lamp lights the first time its
/// condition is met and never goes out — so the board answers "what have I
/// already done" without a menu of numbers.  Bits live in `SaveData.lamps`.
pub const LAMP_COUNT: usize = 8;

/// 档案柜的页数：七章、灯牌、统计。
pub const PANEL_SAVE_PAGES: usize = 3;

pub struct Lamp {
    /// Two characters: the plaque is 62 px wide and has to fit at 16 px.
    pub name: &'static str,
    /// What lights it, in the same two-or-four-character voice as the name.
    pub hint: &'static str,
    pub bit: u32,
}

pub const LAMPS: [Lamp; LAMP_COUNT] = [
    Lamp { name: "初灯", hint: "完成一局", bit: 1 << 0 },
    Lamp { name: "七章", hint: "档案集齐", bit: 1 << 1 },
    Lamp { name: "三答", hint: "结局全答", bit: 1 << 2 },
    Lamp { name: "连锁", hint: "连击 20", bit: 1 << 3 },
    Lamp { name: "残响", hint: "残响 800", bit: 1 << 4 },
    Lamp { name: "换枪", hint: "换枪 8 次", bit: 1 << 5 },
    Lamp { name: "区主", hint: "击败三位区主", bit: 1 << 6 },
    Lamp { name: "行者", hint: "行者结局", bit: 1 << 7 },
];

/// 房间词缀：同一副骨架在四种规矩下是四间房。这是策划案生成公式里
/// 「房间词缀」那个乘数，也是 888 间房里四分之三与邻居不同的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomAffix {
    /// 常规：不加规矩。
    Plain,
    /// 伏击：多一波，清完多给一份币。
    Ambush,
    /// 富集：掉落更厚，敌人血量高三成。
    Rich,
    /// 蚀变：敌人带精英词缀，赏金翻倍。
    Warped,
}

impl RoomAffix {
    pub const COUNT: usize = 4;
    pub const ALL: [RoomAffix; Self::COUNT] = [
        RoomAffix::Plain,
        RoomAffix::Ambush,
        RoomAffix::Rich,
        RoomAffix::Warped,
    ];

    /// 词缀夹在骨架与深度之间：每九套变体换一次规矩。
    pub fn of(variant: usize) -> Self {
        Self::ALL[(variant / Layout::ALL.len()) % Self::COUNT]
    }

    pub fn label(self) -> &'static str {
        match self {
            RoomAffix::Plain => "常规",
            RoomAffix::Ambush => "伏击",
            RoomAffix::Rich => "富集",
            RoomAffix::Warped => "蚀变",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            RoomAffix::Plain => "没有附加规矩",
            RoomAffix::Ambush => "多一波，赏金也更厚",
            RoomAffix::Rich => "掉落更厚，敌人更硬",
            RoomAffix::Warped => "敌人带词缀，赏金翻倍",
        }
    }

    /// 敌人血量倍率。
    pub fn hp_scale(self) -> f32 {
        match self {
            RoomAffix::Rich => 1.3,
            RoomAffix::Warped => 1.15,
            _ => 1.0,
        }
    }

    /// 清房赏金倍率。
    pub fn pay_scale(self) -> f32 {
        match self {
            RoomAffix::Ambush => 1.25,
            RoomAffix::Rich => 1.1,
            RoomAffix::Warped => 2.0,
            RoomAffix::Plain => 1.0,
        }
    }
}

/// 深度：越往下，敌人越硬、赏金越厚。111 套变体里前三档各占 36 套，
/// 最后三套是无深度的核层房，所以深度停在 3。
pub const DEPTH_COUNT: usize = 4;
pub const DEPTH_NAMES: [&str; DEPTH_COUNT] = ["浅层", "深层", "核层", "末层"];

pub fn depth_of(variant: usize) -> usize {
    (variant / (Layout::ALL.len() * RoomAffix::COUNT)).min(DEPTH_COUNT - 1)
}

/// 深度的血量与赏金倍率。
pub fn depth_scale(depth: usize) -> (f32, f32) {
    match depth.min(DEPTH_COUNT - 1) {
        0 => (1.0, 1.0),
        1 => (1.18, 1.25),
        2 => (1.4, 1.6),
        _ => (1.7, 2.2),
    }
}

fn room_def(index: usize) -> RoomDef {
    let index = index.min(ROOM_COUNT - 1);
    let theme = index % THEME_COUNT;
    let variant = index / THEME_COUNT;
    let layout = Layout::of(theme, variant);
    let platforms = expand_platforms(layout, variant);
    let roster = theme_roster(theme);
    RoomDef {
        platforms,
        cast: roster.cast,
        weapon_pool: roster.weapon_pool,
        affix: RoomAffix::of(variant),
        depth: depth_of(variant),
        theme,
        variant,
    }
}

pub struct Game {
    pub scene: Scene,
    pub paused_from: Scene,
    /// Seconds since the boot animation started.
    pub boot_t: f32,
    /// 0 = 开始游戏, 1 = 存档, 2 = 设置.
    pub title_cursor: usize,
    /// Which shelter terminal is open, if any.
    pub panel: Panel,
    /// Scene to fall back to when the panel closes (title or hub).
    pub panel_origin: Scene,
    pub panel_cursor: usize,
    /// Which 天赋 branch the board is showing.
    pub talent_branch: usize,
    /// 营地的自由走动：脚底中心的横坐标（营地世界坐标）、横向速度、朝向
    /// 与步态时钟。镜头由 `hub_cam` 按 `hub_x` 推出，不再把六家摊位摆成
    /// 一屏可选格。
    pub hub_x: f32,
    pub hub_vx: f32,
    pub hub_facing: f32,
    pub hub_anim: f32,
    /// 此刻站在哪个摊位的交谈范围里；走在半路时是 None。
    pub hub_near: Option<usize>,
    /// 档案柜三页：0 = 七章档案，1 = 成就灯牌，2 = 统计与两个操作。
    pub panel_page: usize,
    /// Two-step confirmation for the destructive save action.
    pub panel_armed: bool,
    /// 最近招呼过的摊位（摊主行礼与底部交谈提示读它）。
    pub hub_focus: usize,
    /// Seconds left in the keeper's greeting bow.  Counts down on its own, so
    /// a keeper bows once when the hero arrives and then goes back to idling.
    pub hub_greet_t: f32,
    /// True while a rolled plan is waiting for the player to depart.  It keeps
    /// a stroll between the shelter and the title from rerolling the boss, the
    /// bounty and the route, and it clears as soon as the run takes it.
    run_planned: bool,
    pub cleared: bool,
    pub room_index: usize,
    /// 进房时算好的房名，HUD 每帧直接读这一份。
    pub room_label: String,
    pub rooms_cleared: usize,
    pub room_cleared: bool,
    pub gate_open: bool,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    /// Template-driven, fixed-size particle pool.  No per-frame allocation.
    pub particles: ParticlePool,
    /// Three-band weather emitter built on the same pool.
    pub weather: WeatherField,
    pub pickups: Vec<Pickup>,
    /// Index into `pickups` of the gun the hero is standing over.  Guns are
    /// taken with a press, never by walking into them, so this is also what
    /// draws the "press A" prompt.
    pub near_pickup: Option<usize>,
    pub drops: Vec<Drop>,
    /// 宠物蛋：拾取后跟在身后，每次清房都有机会孵出战斗宠物。
    pub eggs: Vec<crate::pets::Egg>,
    /// 本局的战斗宠物。它们有血、会升级，也能替玩家挡弹。
    pub pets: Vec<crate::pets::Pet>,
    /// 宠物共享的击杀经验；到门槛全队一起升级。
    pub pet_xp: u32,
    /// Guns this room is allowed to drop.  Copied out of the room definition on
    /// load, so a kill can roll a weapon without rebuilding the room.
    pub gun_pool: Vec<WeaponKind>,
    pub platforms: Vec<Platform>,
    /// The gun in hand, with the affixes it was found with.  `gun.kind` is what
    /// the old `weapon` field used to hold; everything that only needs the
    /// model reads through it.
    pub gun: Roll,
    /// 天赋盘 summed once per refresh; the shot resolver reads it per shot.
    pub bonus: talents::Bonus,
    pub time: f32,
    pub kills: u32,
    pub echoes_gained: u32,
    pub toast: String,
    pub toast_timer: f32,
    pub save_dirty: bool,
    /// Which of the seven supplied characters the player is using.
    pub hero: usize,
    /// Wave counter for the current room: 1-based, `wave_total` rolled 2..=8.
    pub wave: u32,
    pub wave_total: u32,
    /// Countdown between a cleared wave and the next one.
    pub wave_timer: f32,
    /// Kill chain: every kill adds one, and 1.8 s without a kill resets it.
    pub combo: u32,
    pub combo_timer: f32,
    pub best_combo: u32,
    /// 单局计数：换枪次数与打掉的区主数。灯牌由它们点亮，所以只在一局
    /// 之内累加，`start_run` 清零。
    pub run_swaps: u32,
    pub bosses_beaten: u32,
    /// Extra echoes from kill chains and cleared waves.  Added to the kill and
    /// room payout when the run ends.
    pub bonus_echoes: u32,
    /// Screen shake in pixels, decaying every frame.
    pub shake: f32,
    /// Left edge of the 640 px camera window inside the 1280 px world.
    pub camera_x: f32,
    /// True until the player actually loses health, used by the end rating.
    pub no_hit: bool,
    /// Guards the per-wave payout so one cleared wave pays exactly once.
    wave_bonus_paid: bool,
    /// 当前楼层：0 序章 … 6 终章。也是 `CHAPTERS` 的下标。
    pub node_index: usize,
    /// 这一层的房间图。
    pub map: crate::dungeon::FloorMap,
    /// 玩家站在哪一格。
    pub cell: crate::dungeon::Pos,
    /// 这间房是 128 特别房里的第几号；普通房是 None。
    pub special: Option<u8>,
    pub node_kind: NodeKind,
    /// 这一层区主进门时说的那句，血条旁边读它。
    pub boss_line: &'static str,
    /// 台词还挂在屏幕下沿的秒数。 区主现在有 160 像素高，那句台词原来
    /// 整场都压在小腿上，所以改成进场后念一段就收走。
    pub boss_line_t: f32,
    /// Which of the three answers is highlighted on the core's card table.
    pub ending_cursor: usize,
    /// The bit of the answer that was given this run; zero until the core is
    /// answered.  Kept separate from `save.endings` so the epilogue can show
    /// "this one" even when it was already lit.
    pub ending_taken: u32,
    /// Seconds the epilogue has been on screen.
    pub epilogue_t: f32,
    /// Countdown on the chapter card that slides in when a room loads.
    pub chapter_t: f32,
    /// Which boss the finale draws, and which of the 233 palettes it wears.
    pub boss: BossKind,
    pub boss_variant: u32,
    /// The run's weather on that finale.  Dealt with the plan, so the shelter
    /// board, the route footer and the arrival toast can all name it before
    /// the last door opens.
    pub boss_omen: BossOmen,
    /// The affixes the elite node will field, rolled once at the start of the
    /// run.  The bounty is dealt before the last fork, so the cards can say
    /// what waits inside instead of the room springing it on the player.
    pub elite_marks: [EliteAffix; ELITE_PACK],
    /// Data coins earned this run; wiped with the rest of the build.
    pub coins: u32,
    pub coins_earned: u32,
    /// One counter per `BoonKind`, read at the point of use.
    pub boons: [u32; BOON_COUNT],
    /// The three cards currently offered.
    pub boon_choices: Vec<BoonKind>,
    /// The three guns a 武器房 offers.  Each one is already rolled, so the card
    /// shows the exact gun the player would walk out with.
    pub weapon_choices: [Roll; 3],
    pub weapon_cursor: usize,
    /// Rules for the 试炼房, checked when the wave clears.
    pub trial_no_skill: bool,
    pub trial_used_skill: bool,
    pub trial_hit_taken: bool,
    pub boon_cursor: usize,
    pub shop: Vec<ShopEntry>,
    pub shop_cursor: usize,
    /// Which of the four event faces this room drew, and which offers are spent.
    pub event: EventKind,
    pub event_cursor: usize,
    pub event_taken: [bool; EVENT_OFFERS],
    /// Kills since the last Leech payout.
    pub kills_since_heal: u32,
    /// Kills since the last 虹吸导管 payout.  Kept apart from the Leech counter
    /// so a gun and a build can each heal on their own schedule.
    pub kills_since_siphon: u32,
    /// Seconds toward the next 自愈镀层 shield cell.
    pub shield_regen: f32,
    // ---- hero state -------------------------------------------------------
    // Each of these belongs to one hero's passive or skill.  They live on the
    // run, not on `Player`, because a room change must not refund them.
    /// 轮回记忆: kills inside the current room.  Cleared on every load.
    pub kill_streak: u32,
    /// 数字虚化: the single cheat-death a run gets.
    pub phantom_used: bool,
    /// 幽灵潜行: seconds left of untouchable shadow.
    pub cloak_t: f32,
    /// 碎片虹吸: seconds left of the pick-up sprint.
    pub haste_t: f32,
    /// 畸变爆发: seconds left of the doubled build.
    pub surge_t: f32,
    /// 裂隙折跃: seconds left of the post-blink damage window.
    pub empower_t: f32,
    /// 壁垒冲击: seconds left of the invulnerable shoulder charge.
    pub charge_t: f32,
    pub save: SaveData,
    dust_cd: f32,
    fx_tick: f32,
    rng: u64,
    /// A second stream, used only for room cosmetics.  Keeping it apart from
    /// `rng` means the host can reseed the look of a room without making the
    /// gameplay rolls depend on the wall clock.
    layout_rng: u64,
}

impl Game {
    pub fn new(mut save: SaveData) -> Self {
        // A hand-edited or older save must not be able to ask for 0 fps or a
        // hero that does not exist.
        save.fps = if save.fps == 0 {
            60
        } else {
            save.fps.clamp(30, 240)
        };
        save.hero = save.hero.min(HERO_COUNT - 1);
        // A save written before the roster had locks could point at a hero the
        // player has not bought.  Fall back to the first open slot instead of
        // handing out a character for free.
        if save.unlocked & (1 << save.hero) == 0 {
            save.hero = 0;
        }
        let mut game = Self {
            scene: Scene::Boot,
            paused_from: Scene::Combat,
            boot_t: 0.0,
            title_cursor: 0,
            panel: Panel::None,
            panel_origin: Scene::Title,
            panel_cursor: 0,
            talent_branch: 0,
            hub_x: hub_stall_spot(0),
            hub_vx: 0.0,
            hub_facing: 1.0,
            hub_anim: 0.0,
            hub_near: Some(0),
            panel_page: 0,
            panel_armed: false,
            hub_focus: 0,
            hub_greet_t: 0.0,
            run_planned: false,
            cleared: false,
            room_index: 0,
            room_label: String::new(),
            rooms_cleared: 0,
            room_cleared: false,
            gate_open: false,
            player: Player::from_save(&save, save.hero),
            bonus: talents::of(&save).bonus(),
            enemies: Vec::new(),
            bullets: Vec::new(),
            particles: {
                let mut pool = ParticlePool::new();
                pool.set_density(if save.fx_lite { 0.45 } else { 1.0 });
                pool
            },
            weather: WeatherField::new(),
            pickups: Vec::new(),
            near_pickup: None,
            drops: Vec::new(),
            eggs: Vec::new(),
            pets: Vec::new(),
            pet_xp: 0,
            gun_pool: Vec::new(),
            platforms: Vec::new(),
            gun: Roll::stock(WeaponKind::Pulse),
            time: 0.0,
            kills: 0,
            echoes_gained: 0,
            toast: String::new(),
            toast_timer: 0.0,
            save_dirty: false,
            hero: save.hero,
            wave: 0,
            wave_total: MIN_WAVES,
            wave_timer: 0.0,
            combo: 0,
            combo_timer: 0.0,
            best_combo: 0,
            run_swaps: 0,
            bosses_beaten: 0,
            bonus_echoes: 0,
            shake: 0.0,
            camera_x: 0.0,
            no_hit: true,
            wave_bonus_paid: false,
            node_index: 0,
            map: crate::dungeon::FloorMap::empty(),
            cell: crate::dungeon::Pos::new(4, 3),
            special: None,
            node_kind: NodeKind::Combat,
            boss_line: "",
            boss_line_t: 0.0,
            ending_cursor: 0,
            ending_taken: 0,
            epilogue_t: 0.0,
            chapter_t: 0.0,
            boss: BossKind::Bell,
            boss_variant: 0,
            boss_omen: BossOmen::Swift,
            elite_marks: [
                EliteAffix::Aegis,
                EliteAffix::Split,
                EliteAffix::Caller,
            ],
            coins: 0,
            coins_earned: 0,
            boons: [0; BOON_COUNT],
            boon_choices: Vec::new(),
            weapon_choices: [Roll::stock(WeaponKind::Pulse); 3],
            weapon_cursor: 0,
            trial_no_skill: false,
            trial_used_skill: false,
            trial_hit_taken: false,
            boon_cursor: 0,
            shop: Vec::new(),
            shop_cursor: 0,
            event: EventKind::Merchant,
            event_cursor: 0,
            event_taken: [false; EVENT_OFFERS],
            kills_since_heal: 0,
            kills_since_siphon: 0,
            shield_regen: 0.0,
            kill_streak: 0,
            phantom_used: false,
            cloak_t: 0.0,
            haste_t: 0.0,
            surge_t: 0.0,
            empower_t: 0.0,
            charge_t: 0.0,
            dust_cd: 0.0,
            fx_tick: 0.0,
            save,
            rng: 0x2545_F491_4F6C_DD1D,
            layout_rng: 0x9E37_79B9_7F4A_7C15,
        };
        game.plan_run();
        game.load_floor(0, NodeKind::Combat);
        // The host starts on the boot animation; everything the title screen
        // shows (save totals, hub focus) is already loaded behind it.
        game.scene = Scene::Boot;
        game
    }

    /// Reseed the room-cosmetic stream.  The host calls this at startup so a
    /// fresh launch reshuffles the platform shapes; the deterministic
    /// gameplay rolls in `rng` are left alone.
    pub fn reseed_layout(&mut self, seed: u64) {
        self.layout_rng = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        // Cosmetic particles follow the same wall-clock stream as the room
        // skins, so a fresh launch changes their jitter too.
        self.particles.reseed(seed ^ 0xA5A5_1234_5678_9ABC);
    }

    /// Reduced-effects switch.  Gameplay is untouched: only emission density
    /// changes, and the choice is saved on the handheld.
    pub fn toggle_fx(&mut self) {
        self.save.fx_lite = !self.save.fx_lite;
        self.particles
            .set_density(if self.save.fx_lite { 0.45 } else { 1.0 });
        self.save_dirty = true;
        self.toast = if self.save.fx_lite {
            "粒子精简 · 已开启".into()
        } else {
            "粒子精简 · 已关闭".into()
        };
        self.toast_timer = 1.8;
    }

    /// Named template burst, kept separate from the legacy colour helper so
    /// each gameplay event can pick its own silhouette.
    fn fx_burst(&mut self, fx: Fx, x: f32, y: f32, count: usize) {
        self.particles.emit(fx, x, y, count);
    }

    /// 房名在进门时算一次存进 `room_label`：HUD 每帧都要读，不能让
    /// 它每帧去拼一次字符串。
    pub fn room_name(&self) -> &str {
        &self.room_label
    }

    /// Which skeleton this room is walking.  Shown next to the room name, so
    /// the player can tell "same street, different shape" at a glance.
    pub fn room_layout(&self) -> &'static str {
        let index = self.room_index.min(ROOM_COUNT - 1);
        Layout::of(index % THEME_COUNT, index / THEME_COUNT).label()
    }

    /// 这间房的规矩，暂停面板和进门 toast 都读它。
    pub fn room_affix(&self) -> RoomAffix {
        RoomAffix::of(self.room_index / THEME_COUNT)
    }

    /// 浅层 / 深层 / 核层 / 末层。
    pub fn room_depth(&self) -> usize {
        depth_of(self.room_index / THEME_COUNT)
    }

    /// 按倍率把一具刚刷出来的身体抬硬：最大血重算，当前血拉满。
    fn scale_body(enemy: &mut Enemy, scale: f32) {
        if (scale - 1.0).abs() < 0.01 {
            return;
        }
        enemy.max_hp = ((enemy.max_hp as f32) * scale).round() as i32;
        enemy.hp = enemy.max_hp;
    }

    /// 这一房的硬度：深度与词缀相乘。刷怪时读到，别处不改数值。
    /// Which painted room this body stands in.  Every machine is stamped with
    /// it at spawn so the sprite bank can hand back the right paint job.
    pub fn room_theme(&self) -> usize {
        self.room_index % THEME_COUNT
    }

    /// 这间厂牌怕什么、抗什么。 八套产线各有一条弱点与一条抗性，写在
    /// `elements::THEME_AFFINITY` 里；这里只是把房间号换成主题。
    pub fn room_affinity(&self) -> Affinity {
        Affinity::of_theme(self.room_theme())
    }

    pub fn room_hp_scale(&self) -> f32 {
        let (hp, _) = depth_scale(self.room_depth());
        (hp * self.room_affix().hp_scale()).max(0.5)
    }

    /// 这一房的赏金：深度与词缀相乘。
    pub fn room_pay_scale(&self) -> f32 {
        let (_, pay) = depth_scale(self.room_depth());
        (pay * self.room_affix().pay_scale()).max(0.5)
    }

    /// 这间房下到多深：浅层 / 深层 / 核层 / 末层。章节行的尾巴读它，
    /// 因为"我在哪一层、有多深"是同一句话。
    pub fn depth_name(&self) -> &'static str {
        DEPTH_NAMES[self.room_depth().min(DEPTH_COUNT - 1)]
    }

    /// 一行说清这间房的规矩：深度 + 词缀。说明另给，塞进进门的那句提示。
    pub fn room_rule_line(&self) -> String {
        format!("{} · {}", self.depth_name(), self.room_affix().label())
    }

    /// The chapter this stop belongs to.  The route is seven slots and the plan
    /// is seven chapters, so the slot number is the chapter number.
    pub fn chapter(&self) -> &'static Chapter {
        &CHAPTERS[self.node_index.min(NODE_COUNT - 1)]
    }

    /// "第三章 · 欲望熔炉", for banners and the pause sheet.
    pub fn chapter_line(&self) -> String {
        let chapter = self.chapter();
        format!("{} · {}", chapter.name, chapter.region)
    }

    /// True on the last slot: the only stop whose keeper is actually fought.
    /// Point one bit of the archive cabinet.  Called when a chapter is left
    /// behind, and for the core when an ending is chosen.
    fn archive_chapter(&mut self, slot: usize) {
        if slot >= NODE_COUNT {
            return;
        }
        let bit = 1u32 << slot;
        if self.save.archives & bit == 0 {
            self.save.archives |= bit;
            self.save_dirty = true;
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng & 0xFFFF) as f32 / 65535.0
    }

    /// Deals one random affix.  Packs rotate through `ALL` instead, so a pack
    /// never repeats; this is for a single elite folded into a wave.
    fn next_affix(&mut self) -> EliteAffix {
        let index = (self.next_rand() * EliteAffix::ALL.len() as f32) as usize;
        EliteAffix::ALL[index % EliteAffix::ALL.len()]
    }

    /// Deals the bounty the elite node will field: three different affixes,
    /// shuffled out of the four, so the pack always asks three questions and
    /// the fork cards can name them before the player commits.
    fn deal_elite_marks(&mut self) -> [EliteAffix; ELITE_PACK] {
        let mut pool = EliteAffix::ALL;
        for i in (1..pool.len()).rev() {
            let swap = (self.next_rand() * (i + 1) as f32) as usize % (i + 1);
            pool.swap(i, swap);
        }
        [pool[0], pool[1], pool[2]]
    }

    fn next_layout_rand(&mut self) -> f32 {
        self.layout_rng ^= self.layout_rng << 13;
        self.layout_rng ^= self.layout_rng >> 7;
        self.layout_rng ^= self.layout_rng << 17;
        (self.layout_rng & 0xFFFF) as f32 / 65535.0
    }

    /// Geometry, loot and the player's start position for a given theme.
    /// Combat-only content (waves, elites) is added by `load_node`.
    fn load_room(&mut self, theme: usize, populate: bool) {
        let def = room_def(theme.min(ROOM_COUNT - 1));
        self.room_index = theme.min(ROOM_COUNT - 1);
        self.room_label = room_title(self.room_index);
        // Every room has its own material, and every platform in it rolls its
        // own shape out of that material's set.  Two visits to the same room
        // therefore look different without changing the collision geometry.
        let material = Material::of_room(self.room_index);
        let shapes = material.shapes();
        // Every platform in a room gets a different shape where the material
        // offers enough of them, so one room never shows the same silhouette
        // twice side by side.
        let mut pool: Vec<usize> = (0..shapes.len()).collect();
        for index in (1..pool.len()).rev() {
            let swap = (self.next_layout_rand() * (index + 1) as f32) as usize % (index + 1);
            pool.swap(index, swap);
        }
        let mut built: Vec<Platform> = Vec::with_capacity(def.platforms.len());
        for (index, rect) in def.platforms.iter().enumerate() {
            let pick = pool[index % pool.len()];
            built.push(Platform {
                rect: *rect,
                skin: PlatformSkin {
                    material,
                    shape: shapes[pick],
                    seed: (self.next_layout_rand() * 4096.0) as u32 ^ index as u32,
                },
            });
        }
        self.platforms = built;
        self.enemies.clear();
        // Nothing is pre-placed any more: no loot on the ledges, no gun lying
        // on the floor.  Every item in a run comes off a body.  The room only
        // remembers which guns it is allowed to give up when one falls.
        self.drops = Vec::new();
        self.pickups = Vec::new();
        self.near_pickup = None;
        self.gun_pool = if populate { def.weapon_pool.to_vec() } else { Vec::new() };
        self.bullets.clear();
        self.particles.clear();
        self.weather.reset();
        self.gate_open = false;
        self.room_cleared = false;
        self.wave = 0;
        self.wave_total = 0;
        self.wave_timer = 0.0;
        self.player.rect.x = 64.0;
        self.player.rect.y = FLOOR_Y - self.player.rect.h;
        self.camera_x = 0.0;
        self.player.vx = 0.0;
        self.player.vy = 0.0;
        self.player.on_ground = false;
        self.player.invuln = 0.5;
    }

    /// 直接进第 `floor` 层的一间 `kind` 型房，房间取该层主题的第一套变体。
    ///
    /// 正式玩法走 `start_floor` / `load_cell`，房间由房间图给；这个入口留给
    /// 测试与截图，让它们能指名要看哪一层、哪种房，而不用先走一遍地图。
    pub fn load_floor(&mut self, floor: usize, kind: NodeKind) {
        let floor = floor.min(NODE_COUNT - 1);
        self.node_index = floor;
        self.special = None;
        self.enter_room(floor % THEME_COUNT, kind);
    }

    /// 走进房间图里的当前格。
    pub fn load_cell(&mut self) {
        let Some(cell) = self.map.at(self.cell).copied() else {
            return;
        };
        self.special = cell.special;
        self.enter_room(cell.room, cell.kind);
    }

    /// 进一间房：房里刷什么只由 `room` 和 `kind` 决定，谁把玩家送进来都走
    /// 这一条路——旧的路线是，新的房间图也是。
    fn enter_room(&mut self, room: usize, kind: NodeKind) {
        self.node_kind = kind;
        // 章节卡：每一格都是这趟下行里的一站，进站时报一次站名。
        self.chapter_t = CHAPTER_CARD_TIME;
        // 轮回记忆 is a room-long promise, so it breaks at the door.
        self.kill_streak = 0;
        self.load_room(room, kind.is_combat());
        match kind {
            NodeKind::Combat => {
                self.wave_total =
                    (MIN_WAVES + (self.next_rand() * (MAX_WAVES - MIN_WAVES + 1) as f32) as u32)
                        .min(MAX_WAVES);
                // 伏击房把波次顶到上界：进门就能从波次读数上看出这间房
                // 的规矩，又不越过 5 波的节奏预算。
                if self.room_affix() == RoomAffix::Ambush {
                    self.wave_total = MAX_WAVES;
                }
                // 这一间房的规矩，进门就在门牌上报一次：词缀要在战斗中
                // 被看见，不能只写在暂停页的读数里。
                let affix = self.room_affix();
                if affix != RoomAffix::Plain {
                    self.toast = format!("{}  {}", self.room_rule_line(), affix.note());
                    self.toast_timer = 2.1;
                } else if let Some((element, _)) = self.gun.element() {
                    // 只有手里这把的装药正好被这层克制或抗住时才报一句：
                    // 每间房都弹"本层弱点"会变成噪音，而"你这把枪在这里
                    // 打不动"是必须当场知道的。
                    let affinity = self.room_affinity();
                    self.toast = match affinity.tag(element) {
                        "克制" => format!("{}弹头 · 本层弱点，伤害 +50%", element.label()),
                        "被抗" => format!("{}弹头 · 本层抗性，伤害 -40%", element.label()),
                        _ => String::new(),
                    };
                    if !self.toast.is_empty() {
                        self.toast_timer = 2.0;
                    }
                }
                self.start_wave();
                self.scene = Scene::Combat;
            }
            NodeKind::Risk => {
                // The price is paid on the doorstep: no shield to hide behind.
                self.player.shield = 0;
                self.wave_total = RISK_WAVES;
                self.start_wave();
                self.scene = Scene::Combat;
                self.toast = "风险节点 · 护盾已被剥离".into();
                self.toast_timer = 2.4;
            }
            NodeKind::Elite => {
                self.wave = 1;
                self.wave_total = 1;
                self.spawn_elite_pack();
                self.scene = Scene::Combat;
                // The mark on a body says "different"; this says which three
                // answers the room is asking for.
                // 词缀名报完，再报一遍它们各自的规矩：三种词缀同时上场，
                // 只写缩写玩家读不懂。
                let notes: Vec<&str> = self
                    .elite_marks
                    .iter()
                    .map(|affix| affix.note())
                    .collect();
                self.toast = format!("精英节点 · {}  {}", squad_marks(&self.enemies), notes.join("/"));
                self.toast_timer = 2.4;
            }
            NodeKind::Boss => {
                self.wave = 1;
                self.wave_total = 1;
                self.spawn_boss();
                self.scene = Scene::Combat;
            }
            NodeKind::Boon => {
                self.room_cleared = true;
                self.gate_open = true;
                self.roll_boons();
                self.scene = Scene::Boon;
            }
            NodeKind::Shop => {
                self.room_cleared = true;
                self.gate_open = true;
                self.roll_shop();
                self.scene = Scene::Shop;
            }
            NodeKind::Weapon => {
                self.room_cleared = true;
                self.gate_open = true;
                // Three different models, and never a bare 制式 one: walking
                // into a 武器房 has to beat what the floor already handed out.
                let mut kinds: Vec<WeaponKind> = Vec::with_capacity(3);
                while kinds.len() < 3 {
                    let pick =
                        WeaponKind::ALL[(self.next_rand() * 36.0) as usize % WeaponKind::ALL.len()];
                    if !kinds.contains(&pick) {
                        kinds.push(pick);
                    }
                }
                let luck = self.hero_spec().luck * (1.0 + self.bonus.luck);
                let depth = self.node_index;
                let mut picks = [Roll::stock(WeaponKind::Pulse); 3];
                for (slot, kind) in picks.iter_mut().zip(kinds.iter()) {
                    let seed = (self.next_rand() * 1_000_000.0) as u32;
                    *slot = Roll::generate_at_least(*kind, depth, luck, seed, Rarity::Tuned);
                }
                self.weapon_choices = picks;
                // A shelf of three 调校 guns is a boring shelf: if the roll left
                // nothing above that, one of the three is lifted to 稀有.  The
                // room is rare enough that the trip has to be worth it.
                if self
                    .weapon_choices
                    .iter()
                    .all(|roll| roll.rarity.index() < Rarity::Rare.index())
                {
                    let slot = (self.next_rand() * 3.0) as usize % 3;
                    let seed = (self.next_rand() * 1_000_000.0) as u32;
                    self.weapon_choices[slot] = Roll::generate_at_least(
                        self.weapon_choices[slot].kind,
                        depth,
                        luck,
                        seed,
                        Rarity::Rare,
                    );
                }
                self.weapon_cursor = 0;
                self.scene = Scene::Weapon;
                self.toast = "武器房 · 三选一，换掉手中的枪".into();
                self.toast_timer = 2.2;
            }
            NodeKind::Curse => {
                self.room_cleared = true;
                self.gate_open = true;
                self.roll_boons();
                self.scene = Scene::Boon;
                self.toast = "诅咒房 · 强增幅附带代价".into();
                self.toast_timer = 2.2;
            }
            NodeKind::Reward => {
                self.room_cleared = true;
                self.gate_open = true;
                // 128 特别房各有编号，编号决定这一间比相邻那间多给多少。
                let bonus = self.special.map(|s| (s % 12) as u32).unwrap_or(0);
                let coins = 14 + (self.next_rand() * 12.0) as u32 + bonus;
                self.coins += coins;
                self.coins_earned += coins;
                self.player.hp = (self.player.hp + 2).min(self.player.max_hp);
                self.player.shield = (self.player.shield + 2).min(self.player.shield_cap);
                self.scene = Scene::Combat;
                self.toast = format!("奖励房 · 数据币 +{}，生命与护盾各 +2", coins);
                self.toast_timer = 3.0;
            }
            NodeKind::Event => {
                self.room_cleared = true;
                self.gate_open = true;
                self.roll_event();
                self.scene = Scene::Event;
                self.toast = format!("事件房 · {}", self.event.title());
                self.toast_timer = 2.4;
            }
            NodeKind::Trial => {
                // A single short wave; the rule is paid out on clear.
                self.wave = 1;
                self.wave_total = 1;
                // 特别房编号决定这一间考"不用技能"还是"不受伤"，同一编号
                // 永远是同一条规矩。
                self.trial_no_skill = match self.special {
                    Some(s) => s % 2 == 0,
                    None => self.next_rand() < 0.5,
                };
                self.trial_used_skill = false;
                self.trial_hit_taken = false;
                self.start_wave();
                self.scene = Scene::Combat;
                self.toast = if self.trial_no_skill {
                    "试炼 · 不使用技能".into()
                } else {
                    "试炼 · 不受伤".into()
                };
                self.toast_timer = 2.4;
            }
            NodeKind::Vault => {
                self.wave_total = 2;
                self.start_wave();
                self.scene = Scene::Combat;
                self.toast = "藏宝房 · 守卫清完，掉落翻倍".into();
                self.toast_timer = 2.4;
            }
        }
    }

    /// Three elites and a light escort: short, readable, and meaner than a wave.
    /// The affixes come from the bounty dealt at the start of the run, so the
    /// third fork's card was not guessing.  Three different questions at once
    /// instead of the same body three times.
    fn spawn_elite_pack(&mut self) {
        let cast = room_def(self.room_index.min(ROOM_COUNT - 1)).cast;
        let kinds = cast.len().max(1);
        for i in 0..ELITE_PACK {
            let kind = cast[(self.next_rand() * kinds as f32) as usize % kinds];
            let x = (150.0 + i as f32 * 340.0 + self.next_rand() * 60.0)
                .clamp(26.0, WORLD_W - 26.0);
            let floor = if kind.is_flying() { 318.0 } else { FLOOR_Y };
            let mut enemy = Enemy::new(kind, x, floor, self.room_theme());
            enemy.phase = self.next_rand() * 8.0;
            enemy.fire_timer = 0.8;
            enemy.spawn_fx = SPAWN_TIME;
            enemy.make_elite(self.elite_marks[i]);
            self.enemies.push(enemy);
        }
        for i in 0..ELITE_ESCORT {
            let kind = cast[(self.next_rand() * kinds as f32) as usize % kinds];
            let x = (60.0 + i as f32 * 260.0 + self.next_rand() * 60.0)
                .clamp(18.0, WORLD_W - 18.0);
            let floor = if kind.is_flying() {
                300.0 + self.next_rand() * 40.0
            } else {
                FLOOR_Y
            };
            let mut enemy = Enemy::new(kind, x, floor, self.room_theme());
            enemy.phase = self.next_rand() * 8.0;
            enemy.fire_timer = 1.1;
            enemy.spawn_fx = SPAWN_TIME;
            self.enemies.push(enemy);
        }
        self.toast = "精英节点 · 三个精英".into();
        self.toast_timer = 2.2;
    }

    /// One boss, centred on the right half so the player enters on its left.
    /// 这一层的区主入场。名字从章节表读，身体是本局抽到的那副剪影，
    /// 血条按层的深浅压过——第一层的那一位只有终章的一半。
    fn spawn_boss(&mut self) {
        let floor = self.node_index.min(NODE_COUNT - 1);
        let kind = self.boss;
        let mut enemy = Enemy::new_boss(kind, WORLD_W * 0.66, self.boss_variant, self.room_theme());
        let scale = floor_boss_scale(floor);
        let hp = ((enemy.max_hp as f32) * scale).round().max(80.0) as i32;
        enemy.hp = hp;
        enemy.max_hp = hp;
        enemy.spawn_fx = 0.9;
        enemy.fire_timer = 1.6;
        enemy.omen_clock = OMEN_SWARM_FIRST;
        self.enemies.push(enemy);
        self.shake = self.shake.max(7.0);
        // 区主先开口，再报预兆：这一层是谁的地盘，比规则先要到。
        self.boss_line = CHAPTERS[floor].taunt;
        self.boss_line_t = BOSS_LINE_TIME;
        crate::audio::play(Sfx::Roar);
        self.toast = format!(
            "{} · {}   预兆 {} · {}",
            CHAPTERS[floor].keeper,
            kind.label(),
            self.boss_omen.label(),
            self.boss_omen.note()
        );
        self.toast_timer = 3.6;
    }

    /// 第 `floor` 层守着的是谁。基地板要提前报终章那位，所以这条要能
    /// 按层取，不能只读当前层。
    pub fn keeper_of(floor: usize) -> &'static str {
        CHAPTERS[floor.min(NODE_COUNT - 1)].keeper
    }

    /// 场上的这位该叫什么：这一层的区主名，不是身体代号。
    pub fn boss_title(&self) -> &'static str {
        Self::keeper_of(self.node_index)
    }

    /// 区主上场时说的那句。读取时区主已经落场，所以它对得上人。
    pub fn boss_line(&self) -> &'static str {
        self.boss_line
    }

    /// 台词是否还该挂在屏幕下沿。 读秒归零后横幅让开，露出区主的脚。
    pub fn boss_line_visible(&self) -> bool {
        self.boss_line_t > 0.0
    }

    /// The boss on the field, if one is still standing.  The gauge reads from
    /// this instead of a cached copy so it can never drift from the body.
    pub fn boss_enemy(&self) -> Option<&Enemy> {
        self.enemies
            .iter()
            .find(|enemy| enemy.is_boss() && enemy.hp > 0)
    }

    /// Levels of one exact card.  Mostly used by the readout and by tests.
    pub fn boon(&self, kind: BoonKind) -> u32 {
        self.boons[kind.index()]
    }

    /// Total points in one effect family.  Gameplay reads this, not a single
    /// card, so any card in the family can deliver the same effect with a
    /// different strength and stack depth.
    pub fn boon_family(&self, family: BoonFamily) -> f32 {
        let mut points = 0.0;
        for (index, spec) in BOONS.iter().enumerate() {
            if spec.family == family {
                points += self.boons[index] as f32 * spec.potency;
            }
        }
        points
    }

    pub fn boon_total(&self) -> u32 {
        self.boons.iter().sum()
    }

    /// The row behind the hero in the roster, read by everything from the HUD
    /// skill block to the shot maths.  One accessor, so a hero swap cannot
    /// leave half the game on the old character.
    pub fn hero_spec(&self) -> &'static HeroSpec {
        hero_spec(self.hero)
    }

    /// How many milestones in this family are already paid for: 0, 1 or 2.
    /// Every effect below reads this instead of comparing points inline, so a
    /// threshold can be retuned in one place.
    pub fn family_tier(&self, family: BoonFamily) -> u32 {
        let points = self.boon_family(family);
        family
            .milestones()
            .iter()
            .filter(|step| points >= step.need as f32)
            .count() as u32
    }

    /// The next milestone in this family, with the points it still wants.
    pub fn family_next(&self, family: BoonFamily) -> Option<(&'static Milestone, u32)> {
        let points = self.boon_family(family);
        family
            .milestones()
            .iter()
            .find(|step| points < step.need as f32)
            .map(|step| (step, (step.need as f32 - points).ceil() as u32))
    }

    fn roll_boons(&mut self) {
        let mut pool: Vec<BoonKind> = BoonKind::ALL
            .iter()
            .copied()
            .filter(|kind| self.boons[kind.index()] < kind.max())
            .collect();
        self.boon_choices.clear();
        while self.boon_choices.len() < 3 && !pool.is_empty() {
            let index = (self.next_rand() * pool.len() as f32) as usize % pool.len();
            self.boon_choices.push(pool.remove(index));
        }
        if self.boon_choices.is_empty() {
            self.boon_choices.push(BoonKind::Power);
        }
        self.boon_cursor = 0;
    }

    fn apply_boon(&mut self, kind: BoonKind) {
        let index = kind.index();
        if self.boons[index] >= kind.max() {
            return;
        }
        let family = kind.family();
        let tier_before = self.family_tier(family);
        self.boons[index] += 1;
        if family == BoonFamily::Aegis {
            let gain = (2.0 * kind.potency()).round() as i32;
            self.player.shield_cap += gain;
            self.player.shield = (self.player.shield + gain).min(self.player.shield_cap);
        }
        let tier_after = self.family_tier(family);
        if tier_after > tier_before {
            // Crossing a threshold is the loudest thing a card can do, so it
            // gets the banner instead of the usual per-level line.
            let step = family.milestones()[(tier_after - 1) as usize];
            self.toast = format!(
                "{} 套装 {} · {}    {}",
                family.label(),
                if tier_after >= 2 { "II" } else { "I" },
                step.label,
                step.detail
            );
            self.toast_timer = 3.0;
            self.shake = self.shake.max(3.0);
        } else {
            self.toast = format!("增幅：{} Lv{}", kind.label(), self.boons[index]);
            self.toast_timer = 2.0;
        }
        self.fx_burst(Fx::PickupLine, 320.0, 200.0, 10);
    }

    fn random_boon(&mut self) -> Option<BoonKind> {
        let pool: Vec<BoonKind> = BoonKind::ALL
            .iter()
            .copied()
            .filter(|kind| self.boons[kind.index()] < kind.max())
            .collect();
        if pool.is_empty() {
            return None;
        }
        let index = (self.next_rand() * pool.len() as f32) as usize % pool.len();
        Some(pool[index])
    }

    fn roll_shop(&mut self) {
        self.shop = [
            ShopItem::Heal,
            ShopItem::Shield,
            ShopItem::Power,
            ShopItem::Boon,
            ShopItem::Reforge,
        ]
        .iter()
        .map(|item| ShopEntry {
            item: *item,
            sold: false,
        })
        .collect();
        self.shop_cursor = 0;
    }

    fn buy(&mut self, item: ShopItem) {
        match item {
            ShopItem::Heal => {
                self.player.hp = (self.player.hp + 2).min(self.player.max_hp);
            }
            ShopItem::Shield => {
                self.player.shield = self.player.shield_cap;
            }
            ShopItem::Power => {
                self.player.damage += 1;
            }
            ShopItem::Boon => {
                if let Some(kind) = self.random_boon() {
                    self.apply_boon(kind);
                }
            }
            ShopItem::Reforge => {
                let seed = (self.next_rand() * 1_000_000.0) as u32;
                self.gun.reforge(seed);
            }
        }
    }

    /// 事件房: draw one of the four faces and reset its two offers.
    fn roll_event(&mut self) {
        let roll = self.next_rand();
        let count = EventKind::ALL.len();
        self.event = EventKind::ALL[(roll * count as f32) as usize % count];
        self.event_cursor = 0;
        self.event_taken = [false; EVENT_OFFERS];
    }

    pub fn event_offer(&self, index: usize) -> Option<EventOption> {
        EventKind::offers(self.event).get(index).copied()
    }

    /// A price may never empty the bar it draws from: paying the last point of
    /// life kills you in a room with no enemies in it, which reads as a bug.
    pub fn can_pay(&self, price: EventPrice) -> bool {
        match price {
            EventPrice::Nothing => true,
            EventPrice::Coins(n) => self.coins >= n,
            EventPrice::Hp(n) => self.player.hp > n,
            EventPrice::MaxHp(n) => self.player.max_hp > n,
            EventPrice::ShieldCap(n) => self.player.shield_cap > n,
        }
    }

    fn pay_price(&mut self, price: EventPrice) {
        match price {
            EventPrice::Nothing => {}
            EventPrice::Coins(n) => self.coins = self.coins.saturating_sub(n),
            EventPrice::Hp(n) => self.player.hp = (self.player.hp - n).max(1),
            EventPrice::MaxHp(n) => self.bump_max_hp(-n),
            EventPrice::ShieldCap(n) => {
                self.player.shield_cap = (self.player.shield_cap - n).max(1);
                self.player.shield = self.player.shield.min(self.player.shield_cap);
            }
        }
    }

    /// Move the ceiling and carry the current bar with it, so "+2 最大生命"
    /// reads as two more points of health rather than two points of headroom.
    fn bump_max_hp(&mut self, delta: i32) {
        let before = self.player.max_hp;
        self.player.max_hp = (self.player.max_hp + delta).max(1);
        let applied = self.player.max_hp - before;
        self.player.hp = (self.player.hp + applied.max(0))
            .min(self.player.max_hp)
            .max(1);
    }

    fn grant(&mut self, option: EventOption) {
        for gain in option.gains {
            match *gain {
                EventGain::Coins(n) => {
                    self.coins += n;
                    self.coins_earned += n;
                }
                EventGain::Damage(n) => {
                    self.player.damage = (self.player.damage + n).max(1);
                }
                EventGain::MaxHp(n) => self.bump_max_hp(n),
                EventGain::Echoes(n) => self.bonus_echoes += n,
                EventGain::Boon => {
                    if let Some(kind) = self.random_boon() {
                        self.apply_boon(kind);
                    }
                }
                EventGain::StrongBoon => {
                    // Two rolls, and stop early if the pool has run dry.
                    for _ in 0..2 {
                        match self.random_boon() {
                            Some(kind) => self.apply_boon(kind),
                            None => break,
                        }
                    }
                }
                EventGain::Weapon => self.deal_event_gun(),
            }
        }
    }

    /// The box holds guns from this room's own pool, so a trade in chapter two
    /// cannot hand out a chapter-six weapon.
    fn deal_event_gun(&mut self) {
        let pool = if self.gun_pool.is_empty() {
            WeaponKind::ALL.to_vec()
        } else {
            self.gun_pool.clone()
        };
        let index = (self.next_rand() * pool.len() as f32) as usize % pool.len();
        // A trade is a gift, not a line gun: the box never hands over a plain
        // 制式 model, and the affixes are rolled the moment the lid opens.
        let seed = (self.next_rand() * 1_000_000.0) as u32;
        self.gun = Roll::generate_at_least(
            pool[index],
            self.node_index,
            self.hero_spec().luck * (1.0 + self.bonus.luck),
            seed,
            Rarity::Tuned,
        );
    }

/// Slide a spawn point out of the hero's quiet zone without stacking bodies.
///
/// The corridor is treated as one line with a hole punched in it: every slot is
/// laid along the remaining length in the order it arrived, so ten bodies keep
/// their relative spacing instead of piling up on the near edge of the gap.
fn clear_of_hero(x: f32, hero_x: f32, facing: f32) -> f32 {
    let start = 16.0;
    let end = WORLD_W - 16.0;
    let (lo, hi) = if facing >= 0.0 {
        (hero_x - QUIET_BEHIND, hero_x + QUIET_AHEAD)
    } else {
        (hero_x - QUIET_AHEAD, hero_x + QUIET_BEHIND)
    };
    let lo = lo.max(start);
    let hi = hi.min(end);
    let span = end - start;
    // A hero pinned in a corner can own nearly the whole corridor; there is no
    // hole left to punch, so the slot stays where the deal put it.
    if hi - lo >= span - 40.0 || hi <= lo {
        return x.clamp(start, end);
    }
    let gap = hi - lo;
    let t = ((x - start) / span).clamp(0.0, 1.0);
    let mut pos = start + t * (span - gap);
    if pos >= lo {
        pos += gap;
    }
    pos.clamp(start, end)
}

/// Fill the room with the next wave.  Ten monsters come in, spread over
/// five columns and two rows; the last wave adds one violet elite.
pub fn start_wave(&mut self) {
        self.wave += 1;
        self.wave_timer = WAVE_GAP;
        // 深度与房间词缀的硬度，这一波刷出来的身体都按它抬一次血。
        let room_scale = self.room_hp_scale();
        // 首领房的压轴是区主自己，最后一波不再搭一只紫名进来。
        let last = self.wave >= self.wave_total && self.node_kind != NodeKind::Boss;
        let cast = room_def(self.room_index.min(ROOM_COUNT - 1)).cast;
        let kinds = cast.len();
        // Where the hero stands right now: no body is dealt into the space
        // behind their back, so a room never opens with a hit already loaded.
        let hero_c = self.player.rect.x + self.player.rect.w / 2.0;
        let facing = self.player.facing;

        for i in 0..WAVE_SIZE {
            // Fixed line-up: the cast is dealt in order, so a room always
            // fields the same bodies in the same slots.  The wave index only
            // rotates the starting point, which keeps wave two from opening on
            // the exact frame of wave one.
            let kind = cast[(i + self.wave as usize) % kinds];
            let col = (i % WAVE_COLUMNS) as f32;
            let row = (i / WAVE_COLUMNS) as f32;
            let step = (WORLD_W - 60.0) / WAVE_COLUMNS as f32;
            // Five columns span the full 1280 px room instead of one viewport,
            // and the back row is offset by half a column: ten distinct stalls,
            // no two bodies ever sharing a spot.
            let stall = 20.0 + col * step + if row > 0.0 { step * 0.5 } else { 0.0 };
            let x = Self::clear_of_hero(stall, hero_c, facing);
            let floor = if kind.is_flying() {
                286.0 + row * 78.0
            } else {
                FLOOR_Y
            };
            let mut enemy = Enemy::new(kind, x, floor, self.room_theme());
            Self::scale_body(&mut enemy, room_scale);
            enemy.phase = self.next_rand() * 8.0;
            enemy.fire_timer = 0.9 + self.next_rand() * 1.8;
            enemy.spawn_fx = SPAWN_TIME;
            self.enemies.push(enemy);
        }

        if last {
            let seed = self.next_affix().index();
            for i in 0..ELITES_IN_LAST_WAVE {
                let kind = cast[(self.next_rand() * kinds as f32) as usize % kinds];
                let x = Self::clear_of_hero(
                    200.0 + i as f32 * 520.0 + self.next_rand() * 120.0,
                    hero_c,
                    facing,
                );
                let floor = if kind.is_flying() { 320.0 } else { FLOOR_Y };
                let mut enemy = Enemy::new(kind, x, floor, self.room_theme());
                Self::scale_body(&mut enemy, room_scale);
                enemy.phase = self.next_rand() * 8.0;
                enemy.fire_timer = 0.7;
                enemy.spawn_fx = SPAWN_TIME;
                enemy.make_elite(EliteAffix::ALL[(seed + i) % EliteAffix::ALL.len()]);
                self.enemies.push(enemy);
            }
            let marks = squad_marks(&self.enemies);
            self.toast = format!("最后一波 / {} · 精英{} 降临", self.wave_total, marks);
        } else {
            self.toast = format!("第 {} 波 / {}", self.wave, self.wave_total);
        }

        // Risk nodes fold an elite into every wave, first one included.
        if self.node_kind == NodeKind::Risk {
            for i in 0..RISK_ELITE_PER_WAVE {
                let kind = cast[(self.next_rand() * kinds as f32) as usize % kinds];
                let x = Self::clear_of_hero(
                    (160.0 + i as f32 * 660.0 + self.next_rand() * 100.0)
                        .clamp(26.0, WORLD_W - 26.0),
                    hero_c,
                    facing,
                );
                let floor = if kind.is_flying() { 320.0 } else { FLOOR_Y };
                let mut enemy = Enemy::new(kind, x, floor, self.room_theme());
                enemy.phase = self.next_rand() * 8.0;
                enemy.fire_timer = 0.7;
                enemy.spawn_fx = SPAWN_TIME;
                let affix = self.next_affix();
                enemy.make_elite(affix);
                self.enemies.push(enemy);
            }
            self.toast = format!(
                "风险波 {} / {} · 精英{} 混编",
                self.wave,
                self.wave_total,
                squad_marks(&self.enemies)
            );
        }
        self.toast_timer = 1.8;

        // 灰烬风暴里，新怪从灰里钻出来：给每个刚落地的敌人一撮上升灰。
        if self.room_index % 7 == 6 {
            let arrivals: Vec<(f32, f32)> = self
                .enemies
                .iter()
                .filter(|enemy| enemy.spawn_fx > 0.0)
                .map(|enemy| {
                    (
                        enemy.rect.x + enemy.rect.w * 0.5,
                        enemy.rect.y + enemy.rect.h * 0.5,
                    )
                })
                .collect();
            for (x, y) in arrivals {
                self.fx_burst(Fx::Ash, x, y, 3);
            }
        }
    }

    pub fn preview_room(&mut self, index: usize) {
        let theme = index.min(ROOM_COUNT - 1);
        self.load_room(theme, true);
        self.node_kind = NodeKind::Combat;
        self.wave_total = MIN_WAVES;
        self.start_wave();
        self.scene = Scene::Combat;
        self.rooms_cleared = theme;
    }

    /// Settle what the next run will be made of, without starting it.
    ///
    /// The shelter's map board draws this plan, so it has to be rolled while
    /// the player is still standing in front of the board: the boss waiting
    /// behind the last door, the elite bounty, which card each fork deals, and
    /// which variant of each theme the run visits.  `start_run` then walks the
    /// plan instead of rolling it, so the board is never wrong.
    pub fn plan_run(&mut self) {
        // Roll the finale here, not at the last node: the run can then show
        // which boss waits behind the last door from the first fork on.
        self.boss = BossKind::ALL[(self.next_rand() * BOSS_COUNT as f32) as usize % BOSS_COUNT];
        self.boss_variant =
            ((self.next_rand() * BOSS_VARIANT_COUNT as f32) as u32) % BOSS_VARIANT_COUNT;
        // Same reasoning for the elite node: the bounty is dealt here, so the
        // third fork can advertise the three affixes it is asking the build to
        // answer, and the room delivers exactly what the card promised.
        self.elite_marks = self.deal_elite_marks();
        // The finale's weather is dealt last on purpose: adding an omen (or
        // one more of them later) must not reshuffle the route a player has
        // already learned to read.
        self.boss_omen = BossOmen::ALL
            [(self.next_rand() * BossOmen::ALL.len() as f32) as usize % BossOmen::ALL.len()];
        self.run_planned = true;
    }

    pub fn start_run(&mut self) {
        self.cleared = false;
        // The run always wears the saved pick, even if the roster cursor was
        // left on a character that was never confirmed.
        self.hero = self.save.hero;
        self.bonus = talents::of(&self.save).bonus();
        self.player = Player::with_bonus(&self.save, self.hero, self.bonus);
        // The run opens on a plain service pistol; everything better is found.
        self.gun = Roll::stock(WeaponKind::Pulse);
        self.kills = 0;
        self.echoes_gained = 0;
        self.rooms_cleared = 0;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.best_combo = 0;
        self.run_swaps = 0;
        self.bosses_beaten = 0;
        self.bonus_echoes = 0;
        self.shake = 0.0;
        self.camera_x = 0.0;
        self.no_hit = true;
        self.coins = 0;
        self.coins_earned = 0;
        // Shelter supplies are spent here, before the first room rolls: the
        // stock is gone whether or not the run goes well.
        self.apply_kit();
        self.boons = [0; BOON_COUNT];
        // 宠物只活一局：上一局孵出来的不会带进这一局，正如蛋不会被存进档案。
        self.eggs.clear();
        self.pets.clear();
        self.pet_xp = 0;
        self.kills_since_heal = 0;
        self.kills_since_siphon = 0;
        // The hero's own bookkeeping resets with the build: a cheat-death is
        // once per run, and no skill buff survives the gate.
        self.kill_streak = 0;
        self.phantom_used = false;
        self.cloak_t = 0.0;
        self.haste_t = 0.0;
        self.surge_t = 0.0;
        self.empower_t = 0.0;
        self.charge_t = 0.0;
        self.toast.clear();
        self.toast_timer = 0.0;
        // The plan is spent the moment the run takes it, so the next visit to
        // the shelter rolls a new one.
        self.run_planned = false;
        self.start_floor(0);
    }

    pub fn update(&mut self, dt: f32, input: InputState) {
        let dt = dt.clamp(0.0, 1.0 / 30.0);
        self.time += dt;
        self.toast_timer = (self.toast_timer - dt).max(0.0);
        self.hub_greet_t = (self.hub_greet_t - dt).max(0.0);
        self.chapter_t = (self.chapter_t - dt).max(0.0);
        self.boss_line_t = (self.boss_line_t - dt).max(0.0);

        if input.fx_toggle {
            self.toggle_fx();
        }

        // Boot is a timed cut-scene: any confirm skips it, and it hands over
        // to the title on its own after `BOOT_LEN`.
        if self.scene == Scene::Boot {
            self.boot_t += dt;
            if input.confirm || self.boot_t >= BOOT_LEN {
                self.boot_t = BOOT_LEN;
                self.scene = Scene::Title;
            }
            self.update_particles(dt);
            return;
        }

        // A terminal overlay swallows input while it is open: the hub behind
        // it must not also react to the same confirm press.
        if self.panel != Panel::None {
            self.update_panel(input);
            self.update_particles(dt);
            return;
        }

        if input.pause {
            match self.scene {
                Scene::Paused => self.scene = self.paused_from,
                Scene::Combat => {
                    self.paused_from = Scene::Combat;
                    self.scene = Scene::Paused;
                }
                Scene::Station => self.scene = Scene::Title,
                _ => {}
            }
        }

        match self.scene {
            Scene::Boot => {}
            Scene::Title => self.update_title(input),
            Scene::Station => self.update_station(dt, input),
            Scene::Boon | Scene::Weapon => self.update_boon(input),
            Scene::Shop => self.update_shop(input),
            Scene::Event => self.update_event(input),
            Scene::Ending => self.update_ending(input),
            Scene::Epilogue => {
                self.epilogue_t += dt;
                // A beat before the confirm is allowed, so a held A from the
                // last gate cannot skip the answer it just chose.
                if self.epilogue_t > 0.6 && (input.confirm || input.jump) {
                    self.close_epilogue();
                }
            }
            Scene::Settlement => {
                if input.confirm {
                    // Back at the shelter the board has to promise the *next*
                    // run, so the plan is rolled on arrival, not on departure.
                    if !self.run_planned {
                        self.plan_run();
                    }
                    self.scene = Scene::Station;
                    self.enter_hub();
                }
            }
            Scene::Paused => {}
            Scene::Combat => self.update_combat(dt, input),
        }

        self.update_particles(dt);
    }

    /// Title menu: three rows, no sub-state.
    fn update_title(&mut self, input: InputState) {
        let rows = 3;
        if input.up_pressed || input.left_pressed {
            self.title_cursor = (self.title_cursor + rows - 1) % rows;
            self.fx_burst(Fx::Sweep, 180.0, 300.0, 5);
        }
        if input.down_pressed || input.right_pressed {
            self.title_cursor = (self.title_cursor + 1) % rows;
            self.fx_burst(Fx::Sweep, 180.0, 300.0, 5);
        }
        if !input.confirm {
            return;
        }
        self.fx_burst(Fx::PickupLine, 180.0, 300.0, 10);
        match self.title_cursor {
            0 => {
                // The map board here shows the plan.  Bouncing back to the
                // title keeps the plan that is already on the board, so the
                // boss and the route cannot be rerolled by walking out.
                if !self.run_planned {
                    self.plan_run();
                }
                self.scene = Scene::Station;
                self.enter_hub();
                self.toast = "已抵达 · 灾民临时聚集地".into();
                self.toast_timer = 2.4;
            }
            1 => self.open_panel(Panel::Save, Scene::Title),
            _ => self.open_panel(Panel::Options, Scene::Title),
        }
    }

    pub fn open_panel(&mut self, panel: Panel, origin: Scene) {
        self.panel = panel;
        self.panel_origin = origin;
        self.panel_cursor = 0;
        self.panel_page = 0;
        self.panel_armed = false;
    }

    pub fn close_panel(&mut self) {
        // Browsing the roster moves the preview cursor without moving the
        // pick.  Closing snaps it back, so the hub and the next run always
        // wear the character that was actually chosen.
        if self.panel == Panel::Roster {
            self.hero = self.save.hero;
        }
        self.panel = Panel::None;
        self.panel_armed = false;
        self.panel_cursor = 0;
    }

    /// Row count of each terminal, so the shared navigation knows where to
    /// clamp the cursor without cloning the layout out of the draw code.
    pub fn panel_rows(&self) -> usize {
        match self.panel {
            Panel::None => 0,
            Panel::Map => 1,
            Panel::Roster => 1,
            Panel::Talents => talents::SLOTS,
            Panel::Market => KIT_COUNT,
            // 档案柜三页：七章档案、八盏灯牌、统计与两个操作。
            Panel::Save => match self.panel_page {
                0 => NODE_COUNT,
                1 => LAMP_COUNT,
                _ => 2,
            },
            // 设置五行，桌面多一行显示方式。
            Panel::Options => 5 + HAS_DISPLAY_TOGGLE as usize,
        }
    }

    fn update_panel(&mut self, input: InputState) {
        if input.pause {
            self.close_panel();
            return;
        }
        let rows = self.panel_rows().max(1);
        // Keep the cursor inside the board even if the panel changed under it.
        self.panel_cursor = self.panel_cursor.min(rows - 1);
        if input.up_pressed {
            self.panel_cursor = (self.panel_cursor + rows - 1) % rows;
            self.panel_armed = false;
            crate::audio::play(Sfx::UiMove);
            self.fx_burst(Fx::Sweep, 320.0, 240.0, 5);
        }
        if input.down_pressed {
            self.panel_cursor = (self.panel_cursor + 1) % rows;
            self.panel_armed = false;
            crate::audio::play(Sfx::UiMove);
            self.fx_burst(Fx::Sweep, 320.0, 240.0, 5);
        }

        match self.panel {
            Panel::None => {}
            Panel::Map => {
                if input.confirm {
                    // 出发 is the only action on the map board: the run is
                    // armed here, never from a menu behind the player's back.
                    self.close_panel();
                    self.start_run();
                }
            }
            Panel::Roster => {
                if input.left_pressed {
                    self.hero = (self.hero + HERO_COUNT - 1) % HERO_COUNT;
                    self.remember_hero_pick();
                    self.fx_burst(Fx::Sweep, 320.0, 300.0, 6);
                }
                if input.right_pressed {
                    self.hero = (self.hero + 1) % HERO_COUNT;
                    self.remember_hero_pick();
                    self.fx_burst(Fx::Sweep, 320.0, 300.0, 6);
                }
                if input.confirm {
                    if self.hero_unlocked(self.hero) {
                        self.save.hero = self.hero;
                        self.save_dirty = true;
                        self.toast = format!("已选定 {}", HERO_NAMES[self.hero]);
                        self.toast_timer = 2.0;
                        self.close_panel();
                    } else {
                        // The confirm on a locked slot is the purchase, so the
                        // card never needs a second button for it.
                        self.unlock_hero(self.hero);
                        self.remember_hero_pick();
                    }
                }
            }
            Panel::Talents => {
                if input.left_pressed {
                    self.talent_branch =
                        (self.talent_branch + talents::BRANCHES - 1) % talents::BRANCHES;
                    self.panel_cursor = 0;
                    self.fx_burst(Fx::Sweep, 320.0, 260.0, 5);
                }
                if input.right_pressed {
                    self.talent_branch = (self.talent_branch + 1) % talents::BRANCHES;
                    self.panel_cursor = 0;
                    self.fx_burst(Fx::Sweep, 320.0, 260.0, 5);
                }
                if input.confirm {
                    self.buy_talent(talents::Branch::ALL[self.talent_branch], self.panel_cursor);
                }
            }
            Panel::Market => {
                if input.confirm {
                    self.buy_kit(self.panel_cursor.min(KIT_COUNT - 1));
                }
            }
            Panel::Save => {
                // ←/→ 翻抽屉：七章档案、灯牌墙、统计与两个操作。
                if input.left_pressed || input.right_pressed {
                    let last = PANEL_SAVE_PAGES - 1;
                    self.panel_page = if input.left_pressed {
                        (self.panel_page + last) % PANEL_SAVE_PAGES
                    } else {
                        (self.panel_page + 1) % PANEL_SAVE_PAGES
                    };
                    self.panel_cursor = 0;
                    self.panel_armed = false;
                    self.fx_burst(Fx::Sweep, 320.0, 300.0, 5);
                }
                if input.confirm && self.panel_page == 2 {
                    if self.panel_cursor == 0 {
                        self.close_panel();
                    } else if self.panel_armed {
                        self.reset_progress();
                        self.toast = "进度已清除".into();
                        self.toast_timer = 2.2;
                    } else {
                        self.panel_armed = true;
                    }
                }
            }
            Panel::Options => self.update_options(input),
        }
    }

    fn update_options(&mut self, input: InputState) {
        let row = self.panel_cursor;
        let step = input.left_pressed || input.right_pressed || input.confirm;
        if !step {
            return;
        }
        match row {
            0 => self.toggle_fx(),
            1 => self.toggle_shake(),
            2 => self.toggle_weather(),
            3 => self.toggle_sound(),
            4 => self.cycle_fps(),
            5 if HAS_DISPLAY_TOGGLE => self.cycle_window(),
            _ => {}
        }
    }

    /// Spend echoes on a permanent branch.  Kept public so the talent board
    /// and the old upgrade path read the same rules.
    /// Install the node under the cursor.  The board is rebuilt from the save
    /// every time, so a stale `Game` copy can never overwrite a purchase.
    pub fn buy_talent(&mut self, branch: talents::Branch, slot: usize) {
        let mut board = talents::of(&self.save);
        let Some(layer) = board.offer(branch) else {
            self.toast = format!("{} 已通到顶", branch.label());
            self.toast_timer = 2.0;
            return;
        };
        let picked = talents::node(branch, layer, slot);
        if self.save.echoes < picked.cost {
            self.toast = format!(
                "残响不足 · {} 还差 {}",
                picked.name,
                picked.cost - self.save.echoes
            );
            self.toast_timer = 2.0;
            crate::audio::play(Sfx::Deny);
            return;
        }
        board.install(branch, slot);
        self.save.echoes -= picked.cost;
        self.save.talents = board.as_slice().to_vec();
        self.save_dirty = true;
        self.refresh_player();
        crate::audio::play(Sfx::Buy);
        self.toast = format!(
            "{} {} {} · 第 {} 层",
            branch.label(),
            picked.name,
            picked.value(),
            layer + 1
        );
        self.toast_timer = 2.6;
        self.fx_burst(Fx::Victory, 320.0, 240.0, 10);
    }

    /// 旧的三条直线（生命 / 伤害 / 闪避）已经由天赋盘取代，界面上没有入口
    /// 了；函数留着是因为旧存档里那三级仍然生效，回归测试也还在按它买。
    #[allow(dead_code)]
    pub fn buy_upgrade(&mut self, choice: StationChoice) -> bool {
        if choice == StationChoice::EnterRift {
            return false;
        }
        let cost = self.station_cost(choice);
        if cost == u32::MAX {
            self.toast = "这一支已满".into();
            self.toast_timer = 1.8;
            return false;
        }
        if self.save.echoes < cost {
            self.toast = "残响不足".into();
            self.toast_timer = 1.8;
            return false;
        }
        self.save.echoes -= cost;
        match choice {
            StationChoice::Vitality => self.save.vitality += 1,
            StationChoice::Damage => self.save.damage += 1,
            StationChoice::Dash => self.save.dash += 1,
            StationChoice::EnterRift => {}
        }
        // A permanent upgrade is felt immediately by the player standing in
        // the shelter, without needing a run to start.
        self.refresh_player();
        self.save_dirty = true;
        self.toast = format!("{} 已安装", choice.label());
        self.toast_timer = 2.0;
        self.fx_burst(Fx::PickupLine, 320.0, 300.0, 12);
        true
    }

    /// Stock already waiting for the next run.
    pub fn kit_stock(&self, index: usize) -> u32 {
        match index {
            0 => self.save.kit_shield,
            1 => self.save.kit_coins,
            _ => self.save.kit_health,
        }
    }

    fn buy_kit(&mut self, index: usize) {
        let cost = kit_cost(index);
        if self.kit_stock(index) >= KIT_STOCK_MAX {
            self.toast = "这一格已装满".into();
            self.toast_timer = 1.8;
            return;
        }
        if self.save.echoes < cost {
            self.toast = "残响不足".into();
            self.toast_timer = 1.8;
            return;
        }
        self.save.echoes -= cost;
        match index {
            0 => self.save.kit_shield += 1,
            1 => self.save.kit_coins += 1,
            _ => self.save.kit_health += 1,
        }
        self.save_dirty = true;
        self.toast = format!("{} 已装箱", kit_name(index));
        self.toast_timer = 2.0;
        self.fx_burst(Fx::PickupLine, 320.0, 300.0, 10);
    }

    /// Consume the shelter supplies at the start of a run.  They are one-run
    /// bonuses, so the stock is zeroed the moment they are applied.
    fn apply_kit(&mut self) {
        let shield = self.save.kit_shield.min(KIT_STOCK_MAX) as i32;
        let coins = self.save.kit_coins.min(KIT_STOCK_MAX) * 15;
        let health = self.save.kit_health.min(KIT_STOCK_MAX) as i32;
        if shield > 0 {
            self.player.shield_cap += shield;
            self.player.shield = self.player.shield_cap;
        }
        if health > 0 {
            self.player.max_hp += health;
            self.player.hp = self.player.max_hp;
        }
        self.coins += coins;
        if shield + health > 0 || coins > 0 {
            self.save.kit_shield = 0;
            self.save.kit_coins = 0;
            self.save.kit_health = 0;
            self.save_dirty = true;
        }
    }

    /// Rebuild the player from the save file.  The shelter shows the run's
    /// real numbers, so a purchase (or a wipe) must be visible before 出发.
    pub fn refresh_player(&mut self) {
        self.bonus = talents::of(&self.save).bonus();
        self.player = Player::with_bonus(&self.save, self.hero, self.bonus);
    }

    pub fn toggle_shake(&mut self) {
        self.save.shake = !self.save.shake;
        self.save_dirty = true;
        self.toast = if self.save.shake {
            "屏幕震动 · 开".into()
        } else {
            "屏幕震动 · 关".into()
        };
        self.toast_timer = 1.6;
    }

    pub fn toggle_sound(&mut self) {
        self.save.sound = !self.save.sound;
        self.save_dirty = true;
        crate::audio::set_enabled(self.save.sound);
        if self.save.sound {
            crate::audio::play(Sfx::UiConfirm);
        }
        self.toast = if self.save.sound {
            "声音 · 开".into()
        } else {
            "声音 · 关".into()
        };
        self.toast_timer = 1.6;
    }

    pub fn toggle_weather(&mut self) {
        self.save.weather = !self.save.weather;
        self.save_dirty = true;
        self.toast = if self.save.weather {
            "动态天气 · 开".into()
        } else {
            "动态天气 · 关".into()
        };
        self.toast_timer = 1.6;
    }

    pub fn cycle_fps(&mut self) {
        self.save.fps = match self.save.fps {
            60 => 120,
            120 => 144,
            144 => 240,
            _ => 60,
        };
        self.save_dirty = true;
        self.toast = format!("目标帧率 · {}", self.save.fps);
        self.toast_timer = 1.6;
    }

    /// 窗口 / 全屏两档。倍数不在设置里挑：画面本来就按窗口尺寸等比缩放，
    /// 多一个倍数选项只会和"拖窗口"打架。掌机上没有窗口可言，这一项不显示，
    /// 存档里的值也原样留着不用。
    pub fn cycle_window(&mut self) {
        if !HAS_DISPLAY_TOGGLE {
            return;
        }
        self.save.window = (self.save.window + 1) % 2;
        self.save_dirty = true;
        self.toast = format!("显示 · {}", window_label(self.save.window));
        self.toast_timer = 1.6;
    }

    /// Whether the roster terminal has this slot open.
    pub fn hero_unlocked(&self, index: usize) -> bool {
        index < HERO_COUNT && self.save.unlocked & (1 << index) != 0
    }

    /// The run's opening build if this hero were picked.  The roster card
    /// shows a locked character's real numbers, so the price can be judged
    /// before it is paid.
    pub fn hero_preview(&self, index: usize) -> Player {
        Player::from_save(&self.save, index)
    }

    /// Persist the browse cursor only when it landed on an open slot.  A locked
    /// preview stays a preview, so backing out never costs the run its hero.
    fn remember_hero_pick(&mut self) {        if self.hero_unlocked(self.hero) && self.save.hero != self.hero {
            self.save.hero = self.hero;
            self.save_dirty = true;
        }
    }

    /// Buy a character with echoes.  Refunds nothing and toasts either way, so
    /// a mis-press on a locked slot never looks like a broken button.
    pub fn unlock_hero(&mut self, index: usize) {
        if index >= HERO_COUNT || self.hero_unlocked(index) {
            return;
        }
        let cost = hero_spec(index).unlock;
        if cost == 0 {
            self.save.unlocked |= 1 << index;
            self.save_dirty = true;
            return;
        }
        if self.save.echoes < cost {
            self.toast = format!("残响不足 · 还差 {} 点", cost - self.save.echoes);
            self.toast_timer = 2.2;
            return;
        }
        self.save.echoes -= cost;
        self.save.unlocked |= 1 << index;
        self.save_dirty = true;
        self.toast = format!("已解锁 {} · {}", HERO_NAMES[index], hero_spec(index).role);
        self.toast_timer = 2.6;
        self.fx_burst(Fx::PickupLine, 320.0, 220.0, 16);
    }

    /// Total installed talent tiers, shown on the save board: the old three
    /// lines plus every layer of the 天赋盘.
    pub fn talent_tiers(&self) -> u32 {
        self.save.vitality
            + self.save.damage
            + self.save.dash
            + talents::of(&self.save).total()
    }

    /// Wipe meta progress.  The run itself is untouched, so this can only be
    /// reached from the shelter and never eats a fight in progress.
    pub fn reset_progress(&mut self) {
        // Machine settings are not progress: wiping the run history must not
        // silently put the frame cap back to 60 or the weather back on.
        let (fx_lite, shake, weather, fps) =
            (self.save.fx_lite, self.save.shake, self.save.weather, self.save.fps);
        self.save = SaveData::default();
        self.save.hero = self.hero;
        self.save.fx_lite = fx_lite;
        self.save.shake = shake;
        self.save.weather = weather;
        self.save.fps = fps;
        self.refresh_player();
        self.particles
            .set_density(if self.save.fx_lite { 0.45 } else { 1.0 });
        self.save_dirty = true;
        self.panel_armed = false;
        self.panel_cursor = 0;
    }

    /// Three cards, one pick.  Choosing closes the overlay and leaves the exit
    /// open, so the player still walks out and feels the room change.
    fn update_boon(&mut self, input: InputState) {
        if self.scene == Scene::Weapon {
            if input.left_pressed || input.up_pressed {
                self.weapon_cursor = (self.weapon_cursor + 2) % 3;
                self.fx_burst(Fx::Sweep, 320.0, 240.0, 5);
            }
            if input.right_pressed || input.down_pressed {
                self.weapon_cursor = (self.weapon_cursor + 1) % 3;
                self.fx_burst(Fx::Sweep, 320.0, 240.0, 5);
            }
            if input.confirm {
                self.gun = self.weapon_choices[self.weapon_cursor.min(2)];
                self.fx_burst(Fx::PickupLine, 320.0, 240.0, 12);
                self.scene = Scene::Combat;
                self.gate_open = true;
                self.toast = format!("已换装：{} · 前往出口", self.gun.name());
                self.toast_timer = 2.4;
            }
            return;
        }
        let count = self.boon_choices.len().max(1);
        if input.left_pressed || input.up_pressed {
            self.boon_cursor = (self.boon_cursor + count - 1) % count;
            self.fx_burst(Fx::Sweep, 320.0, 240.0, 5);
        }
        if input.right_pressed || input.down_pressed {
            self.boon_cursor = (self.boon_cursor + 1) % count;
            self.fx_burst(Fx::Sweep, 320.0, 240.0, 5);
        }
        if input.confirm {
            if let Some(kind) = self.boon_choices.get(self.boon_cursor).copied() {
                let cursed = self.node_kind == NodeKind::Curse;
                self.apply_boon(kind);
                if cursed {
                    // The extra strength is already in the card's potency;
                    // the price is a dent in the shield buffer.
                    self.player.shield_cap = (self.player.shield_cap - 1).max(0);
                    self.player.shield = self.player.shield.min(self.player.shield_cap);
                }
                self.scene = Scene::Combat;
                self.gate_open = true;
                self.toast = if cursed {
                    "诅咒已装入 · 护盾上限 -1".into()
                } else {
                    "增幅已装入 · 前往出口".into()
                };
                self.toast_timer = 2.2;
            }
        }
    }

    fn update_shop(&mut self, input: InputState) {
        let rows = self.shop.len() + 1;
        if input.up_pressed {
            self.shop_cursor = (self.shop_cursor + rows - 1) % rows;
            self.fx_burst(Fx::Sweep, 320.0, 142.0, 5);
        }
        if input.down_pressed {
            self.shop_cursor = (self.shop_cursor + 1) % rows;
            self.fx_burst(Fx::Sweep, 320.0, 142.0, 5);
        }
        // B walks out at any time; the exit is always unlocked.
        if input.fire {
            self.leave_shop();
            return;
        }
        if !input.confirm {
            return;
        }
        if self.shop_cursor >= self.shop.len() {
            self.leave_shop();
            return;
        }
        let (item, sold) = (self.shop[self.shop_cursor].item, self.shop[self.shop_cursor].sold);
        if sold {
            self.toast = "已售出".into();
            self.toast_timer = 1.4;
            return;
        }
        if self.coins < item.price() {
            self.toast = "数据币不足".into();
            self.toast_timer = 1.4;
            return;
        }
        self.coins -= item.price();
        self.shop[self.shop_cursor].sold = true;
        self.buy(item);
        // 改装台 changes the gun rather than the purse, so the toast names the
        // new gun instead of repeating the shelf label.
        self.toast = if item == ShopItem::Reforge {
            format!("改装完成：{}", self.gun.name())
        } else {
            format!("购买：{}", item.label())
        };
        self.toast_timer = 1.8;
    }

    /// Three answers, one row.  Locked answers still take the cursor, so the
    /// requirement written under them is the thing the player reads.
    fn update_ending(&mut self, input: InputState) {
        let last = ENDING_COUNT - 1;
        if input.left_pressed || input.up_pressed {
            self.ending_cursor = (self.ending_cursor + last) % ENDING_COUNT;
            self.fx_burst(Fx::Sweep, 200.0, 250.0, 6);
        }
        if input.right_pressed || input.down_pressed {
            self.ending_cursor = (self.ending_cursor + 1) % ENDING_COUNT;
            self.fx_burst(Fx::Sweep, 440.0, 250.0, 6);
        }
        if !input.confirm {
            return;
        }
        if self.ending_available(self.ending_cursor) {
            self.choose_ending(self.ending_cursor);
        } else {
            self.toast = self.ending_hint(self.ending_cursor).to_string();
            self.toast_timer = 2.0;
        }
    }

    fn leave_shop(&mut self) {
        self.scene = Scene::Combat;
        self.gate_open = true;
        self.toast = "补给结束 · 前往出口".into();
        self.toast_timer = 2.0;
    }

    /// Two offers under the cursor and a third row to walk out.  Same grammar
    /// as the shop, deliberately: a rest stop should not teach a new control.
    fn update_event(&mut self, input: InputState) {
        let rows = EVENT_OFFERS + 1;
        if input.up_pressed {
            self.event_cursor = (self.event_cursor + rows - 1) % rows;
            self.fx_burst(Fx::Sweep, 320.0, 222.0, 5);
        }
        if input.down_pressed {
            self.event_cursor = (self.event_cursor + 1) % rows;
            self.fx_burst(Fx::Sweep, 320.0, 222.0, 5);
        }
        // B walks away at any time: a room you cannot leave is a trap.
        if input.fire {
            self.leave_event();
            return;
        }
        if !input.confirm {
            return;
        }
        if self.event_cursor >= EVENT_OFFERS {
            self.leave_event();
            return;
        }
        let option = match self.event_offer(self.event_cursor) {
            Some(option) => option,
            None => return,
        };
        if self.event_taken[self.event_cursor] {
            self.toast = "已经换过了".into();
            self.toast_timer = 1.4;
            return;
        }
        if !self.can_pay(option.price) {
            self.toast = option.price.refusal().to_string();
            self.toast_timer = 1.6;
            return;
        }
        // The generic line goes up first: if the payout crosses a 增幅 套装
        // milestone, that louder banner should be the one left on screen.
        self.toast = format!("{} · {}", self.event.title(), option.label);
        self.toast_timer = 2.0;
        self.pay_price(option.price);
        self.event_taken[self.event_cursor] = true;
        self.grant(option);
        self.fx_burst(Fx::PickupLine, 320.0, 250.0, 14);
    }

    fn leave_event(&mut self) {
        self.scene = Scene::Combat;
        self.gate_open = true;
        self.toast = "离开 · 前往出口".into();
        self.toast_timer = 2.0;
    }

    /// Shelter hub: the hero walks between six stalls instead of picking from
    /// one long list, so 地图 / 角色 / 天赋 / 商店 / 存档 / 设置 all read as
    /// places in the camp rather than menu rows.
    /// 镜头位置：跟着角色在 1280 px 宽的营地里滚，走到两端就停。
    pub fn hub_cam(&self) -> f32 {
        hub_camera(self.hub_x)
    }

    /// 此刻站在哪个摊位跟前：只有走进柜台两侧 `HUB_REACH` 以内才算，
    /// 所以从摊与摊之间走过时不会误开面板，也不会被吸到某一格上。
    pub fn hub_near_stall(&self) -> Option<usize> {
        (0..HUB_STATIONS.len()).find(|&i| (self.hub_x - hub_stall_spot(i)).abs() <= HUB_REACH)
    }

    /// 回到营地：从标题进来或结算回来都落在营地入口、地图摊跟前，站定
    /// 并让向导招呼一声。之后往哪走、走多远都不再有格子或焦点。
    pub fn enter_hub(&mut self) {
        self.hub_x = hub_stall_spot(0);
        self.hub_vx = 0.0;
        self.hub_facing = 1.0;
        self.hub_near = Some(0);
        self.hub_focus = 0;
        self.hub_greet_t = HUB_GREET_LEN;
    }

    /// 营地是能自由走动的休息处：方向键 / 十字键 / 左摇杆连续走动，
    /// 镜头跟着滚，路过摊位不会发生任何事；只有站在柜台前按 A 才交谈，
    /// 打开那一家自己的终端。
    fn update_station(&mut self, dt: f32, input: InputState) {
        let keys = (input.right as i32 - input.left as i32) as f32;
        let axis = if keys != 0.0 {
            keys
        } else if input.stick.0.abs() > 0.18 {
            input.stick.0.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let target = axis * HUB_WALK_SPEED;
        let follow = 1.0 - (-14.0 * dt).exp();
        self.hub_vx += (target - self.hub_vx) * follow;
        if axis == 0.0 && self.hub_vx.abs() < 4.0 {
            self.hub_vx = 0.0;
        }
        let next = (self.hub_x + self.hub_vx * dt).clamp(HUB_MARGIN, HUB_WORLD_W - HUB_MARGIN);
        // 顶到营地两头就把速度收掉，免得人停在边上腿还在原地跑。
        if (next - (self.hub_x + self.hub_vx * dt)).abs() > 0.001 {
            self.hub_vx = 0.0;
        }
        self.hub_x = next;

        if self.hub_vx > 12.0 {
            self.hub_facing = 1.0;
        } else if self.hub_vx < -12.0 {
            self.hub_facing = -1.0;
        }
        let speed = self.hub_vx.abs();
        let stride = if speed > 12.0 {
            (speed / 200.0).clamp(0.5, 1.45)
        } else {
            IDLE_RATE
        };
        self.hub_anim += dt * stride;

        let near = self.hub_near_stall();
        if near != self.hub_near {
            self.hub_near = near;
            if let Some(i) = near {
                self.hub_focus = i;
                self.hub_greet_t = HUB_GREET_LEN;
                let sx = hub_stall_x(i) - self.hub_cam();
                self.fx_burst(Fx::Sweep, sx, 330.0, 6);
            }
        }

        if input.confirm {
            if let Some(i) = near {
                let panel = HUB_STATIONS[i].1;
                self.open_panel(panel, Scene::Station);
            }
        }
    }

    #[allow(dead_code)]
    pub fn upgrade_level(&self, choice: StationChoice) -> u32 {
        match choice {
            StationChoice::EnterRift => 0,
            StationChoice::Vitality => self.save.vitality,
            StationChoice::Damage => self.save.damage,
            StationChoice::Dash => self.save.dash,
        }
    }

    #[allow(dead_code)]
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

    /// A cleared room gives every egg a hatch roll. Failures stay and get
    /// likelier next time; successes join the companion row, capped at four so
    /// the HUD and the draw loop stay bounded.
    fn hatch_eggs(&mut self) {
        if self.eggs.is_empty() {
            return;
        }
        use crate::pets::PetKind;
        let mut hatched: Vec<PetKind> = Vec::new();
        let mut ready: Vec<crate::pets::Egg> = Vec::new();
        // Take the eggs out first so `next_rand` can borrow `self` freely.
        let pending: Vec<crate::pets::Egg> = self.eggs.drain(..).collect();
        let full = self.pets.len() >= crate::pets::MAX_PETS;
        for egg in pending {
            if !full && self.next_rand() < crate::pets::Egg::hatch_chance(egg.misses) {
                hatched.push(egg.kind);
            } else {
                ready.push(egg);
            }
        }
        self.eggs = ready;
        for kind in hatched {
            let slot = self.pets.len();
            // A pet hatched mid-run starts at the team's current level, so a
            // late egg is not a level-one liability after thirty kills.
            let mut pet = crate::pets::Pet::new(kind, slot);
            let level = crate::pets::Pet::level_for_xp(self.pet_xp);
            pet.set_level(level);
            self.fx_burst(Fx::Victory, self.player.rect.x, self.player.rect.y - 10.0, 14);
            self.pets.push(pet);
            self.toast = format!(
                "孵化 · {} · {} · 吃{}",
                kind.label(),
                kind.skill(),
                kind.affinity_hint()
            );
            self.toast_timer = 3.0;
        }
    }

    /// Advance every companion: tick cooldowns, fire their ability, then let
    /// the team share the kill counter. Called once per combat frame.
    fn update_pets(&mut self, dt: f32) {
        if self.pets.is_empty() && self.eggs.is_empty() {
            return;
        }
        use crate::pets::PetKind;
        let (px, py) = (
            self.player.rect.x + self.player.rect.w * 0.5,
            self.player.rect.y + self.player.rect.h * 0.5,
        );
        let facing = self.player.facing;
        let time = self.time;
        // Positions first, so an ability fired this frame starts from the
        // pet's current spot rather than last frame's.
        let spots: Vec<Rect> = self
            .pets
            .iter()
            .map(|pet| pet.follow_rect(px, py, facing, time))
            .collect();
        let egg_spots: Vec<Rect> = self
            .eggs
            .iter()
            .enumerate()
            .map(|(i, egg)| crate::pets::egg_rect(egg, px, py, facing, i, time))
            .collect();
        for egg in &mut self.eggs {
            egg.phase += dt * 2.0;
        }
        let _ = egg_spots;

        // Nearest living body to each pet, copied out so the fire loop can
        // borrow the bullet pool freely.
        let targets: Vec<(f32, f32)> = self
            .enemies
            .iter()
            .filter(|e| e.hp > 0)
            .map(|e| {
                (
                    e.rect.x + e.rect.w * 0.5,
                    e.rect.y + e.rect.h * 0.5,
                )
            })
            .collect();

        // Synergies are read from `self` before the mutable pet loop, so no
        // borrow of the companions overlaps a call into the bullet pool.
        let synergies: Vec<f32> = self
            .pets
            .iter()
            .map(|pet| {
                crate::pets::synergy(self.family_tier(pet.kind.affinity()) as u8)
            })
            .collect();
        for i in 0..self.pets.len() {
            // Copy the fields we need: the calls below mutate `self`, so we
            // must not hold a borrow into `self.pets` across them.
            let (kind, level, cooldown) = {
                let pet = &self.pets[i];
                (pet.kind, pet.level, pet.cooldown - dt)
            };
            self.pets[i].phase += dt * (2.2 + level as f32 * 0.3);
            self.pets[i].cooldown = cooldown;
            if cooldown > 0.0 {
                continue;
            }
            let center = (
                spots[i].x + spots[i].w * 0.5,
                spots[i].y + spots[i].h * 0.5,
            );
            let synergy = synergies[i];
            match kind {
                PetKind::Homing | PetKind::Sentry => {
                    let dir = if kind == PetKind::Homing {
                        targets
                            .iter()
                            .min_by(|a, b| {
                                let da = (a.0 - center.0).powi(2) + (a.1 - center.1).powi(2);
                                let db = (b.0 - center.0).powi(2) + (b.1 - center.1).powi(2);
                                da.total_cmp(&db)
                            })
                            .map(|&(tx, ty)| (tx - center.0, ty - center.1))
                    } else {
                        Some((facing * 200.0, -8.0))
                    };
                    if let Some((dx, dy)) = dir {
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        let speed = 300.0;
                        let dmg =
                            (crate::pets::Pet::power(kind, level) as f32 * synergy).round() as i32;
                        self.spawn_bullet(
                            center.0,
                            center.1,
                            dx / len * speed,
                            dy / len * speed,
                            true,
                            dmg.max(1),
                            6,
                            0,
                        );
                        crate::audio::play(Sfx::Shoot);
                    }
                    self.pets[i].cooldown = crate::pets::Pet::period(kind, level);
                }
                PetKind::Spark => {
                    // Chain to the closest body inside a short radius.
                    if let Some(&(tx, ty)) = targets.iter().min_by(|a, b| {
                        let da = (a.0 - center.0).powi(2) + (a.1 - center.1).powi(2);
                        let db = (b.0 - center.0).powi(2) + (b.1 - center.1).powi(2);
                        da.total_cmp(&db)
                    }) {
                        let dist2 = (tx - center.0).powi(2) + (ty - center.1).powi(2);
                        if dist2 < 170.0 * 170.0 {
                            let dmg = (crate::pets::Pet::power(kind, level) as f32 * synergy)
                                .round()
                                .max(1.0) as i32;
                            for enemy in &mut self.enemies {
                                if enemy.hp > 0 {
                                    let ex = enemy.rect.x + enemy.rect.w * 0.5;
                                    let ey = enemy.rect.y + enemy.rect.h * 0.5;
                                    if (ex - tx).abs() < 1.0 && (ey - ty).abs() < 1.0 {
                                        enemy.take_hit(dmg);
                                        enemy.hit_flash = 0.1;
                                        break;
                                    }
                                }
                            }
                            self.fx_burst(Fx::Chain, tx, ty, 10);
                            crate::audio::play(Sfx::Arc);
                        }
                    }
                    self.pets[i].cooldown = crate::pets::Pet::period(kind, level);
                }
                // Passives are resolved where they are used: the magnet in
                // `update_drops`, the shield in `update_bullets`, the leech in
                // `register_kill`. Just tick the clock here.
                PetKind::Bulwark | PetKind::Magnet | PetKind::Leech => {
                    self.pets[i].cooldown = 0.5;
                }
            }
        }
    }

    /// Remove pets that died this frame, after the bullet loop has finished
    /// borrowing the vector.
    fn reap_pets(&mut self) {
        self.pets.retain(|pet| pet.hp > 0);
    }

    /// Extra magnet range from a 拾荒蛾 companion.  Used by `update_drops`.
    fn pet_magnet_range(&self) -> f32 {
        let mut bonus = 0.0;
        for pet in &self.pets {
            if pet.kind == crate::pets::PetKind::Magnet {
                bonus += crate::pets::Pet::aura(pet.kind, pet.level);
            }
        }
        bonus
    }

    /// Give the team a kill of experience and level them up at the thresholds.
    fn pet_gain_xp(&mut self) {
        if self.pets.is_empty() {
            return;
        }
        self.pet_xp += 1;
        let level = crate::pets::Pet::level_for_xp(self.pet_xp);
        for i in 0..self.pets.len() {
            let (gained, label, pet_level) = {
                let pet = &mut self.pets[i];
                let gained = pet.set_level(level);
                (gained, pet.kind.label(), pet.level)
            };
            if gained > 0 {
                self.toast = if pet_level >= crate::pets::MAX_LEVEL {
                    format!("{} 进化 · Lv{}", label, pet_level)
                } else {
                    format!("{} 升级 · Lv{}", label, pet_level)
                };
                self.toast_timer = 2.4;
                self.fx_burst(Fx::Victory, self.player.rect.x, self.player.rect.y - 12.0, 12);
            }
        }
    }

    fn update_combat(&mut self, dt: f32, input: InputState) {
        let mut p = self.player.clone();

        p.invuln = (p.invuln - dt).max(0.0);
        p.attack_time = (p.attack_time - dt).max(0.0);
        p.skill_time = (p.skill_time - dt).max(0.0);
        p.hurt_time = (p.hurt_time - dt).max(0.0);
        p.dash_cd = (p.dash_cd - dt).max(0.0);
        p.dash_time = (p.dash_time - dt).max(0.0);
        p.land_time = (p.land_time - dt).max(0.0);
        p.skill_cd = (p.skill_cd - dt).max(0.0);
        p.fire_cd = (p.fire_cd - dt).max(0.0);

        // Hero windows.  Each one is a countdown that ends on its own; only
        // 畸变爆发 has a bill to settle when it closes.
        self.cloak_t = (self.cloak_t - dt).max(0.0);
        self.haste_t = (self.haste_t - dt).max(0.0);
        self.empower_t = (self.empower_t - dt).max(0.0);
        self.charge_t = (self.charge_t - dt).max(0.0);
        if self.surge_t > 0.0 {
            self.surge_t -= dt;
            if self.surge_t <= 0.0 {
                self.surge_t = 0.0;
                // 畸变爆发 pays in maximum health: the overclock was borrowed.
                if p.max_hp > 2 {
                    p.max_hp -= 1;
                    p.hp = p.hp.min(p.max_hp);
                }
                self.toast = "畸变爆发结束 · 生命上限 -1".into();
                self.toast_timer = 2.2;
                self.fx_burst(Fx::Glitch, 320.0, 200.0, 10);
            }
        }

        // 十字键是开关量，左摇杆是模拟量：两边相加再夹到 1，所以摇杆推
        // 一半就走一半，推到底也不会比十字键更快。
        let digital = (input.right as i32 - input.left as i32) as f32;
        let move_x = (digital + input.stick.0).clamp(-1.0, 1.0);
        // 摇杆出死区后仍有零点几的抖动，用一个小阈值挡住，免得站着不动
        // 时角色左右翻面。十字键给的是 ±1，一定过阈值。
        if move_x < -0.12 {
            p.facing = -1.0;
        } else if move_x > 0.12 {
            p.facing = 1.0;
        }
        // 摇杆往下推同样是"朝下瞄"，和按住 ↓ 等价；两者都没有时才平射。
        let aim_y = if input.up {
            -1.0
        } else if input.down {
            1.0
        } else if input.stick.1.abs() > 0.45 {
            input.stick.1.signum()
        } else {
            0.0
        };
        p.aim_x = if aim_y != 0.0 { 0.0 } else { p.facing };
        p.aim_y = aim_y;

        if input.dash && p.dash_cd <= 0.0 {
            p.dash_time = 0.18;
            crate::audio::play(Sfx::Dash);
            let sprint_tier = self.family_tier(BoonFamily::Sprint);
            p.dash_cd = if sprint_tier >= 1 {
                p.dash_cd_max * 0.75
            } else {
                p.dash_cd_max
            };
            p.invuln = p.invuln.max(0.18);
            p.vx = p.facing * 560.0;
            // 破风: the dash lands as a shove.  Nothing takes damage — the perk
            // buys space and interrupts a volley, which is what a dash is for.
            if sprint_tier >= 2 {
                let cx = p.rect.x + p.rect.w / 2.0;
                for enemy in self.enemies.iter_mut() {
                    if enemy.hp <= 0 || enemy.is_boss() {
                        continue;
                    }
                    let ex = enemy.rect.x + enemy.rect.w / 2.0;
                    if (ex - cx).abs() > 70.0 {
                        continue;
                    }
                    let dir = if ex >= cx { 1.0 } else { -1.0 };
                    let push = if enemy.elite { 22.0 } else { 40.0 };
                    enemy.rect.x =
                        (enemy.rect.x + dir * push).clamp(6.0, WORLD_W - enemy.rect.w - 6.0);
                    enemy.fire_timer = enemy.fire_timer.max(0.6);
                }
            }
            self.fx_burst(
                Fx::Blade,
                p.rect.x + p.rect.w * 0.25,
                p.rect.y + p.rect.h * 0.16,
                12,
            );
        }

        if p.dash_time <= 0.0 && self.charge_t <= 0.0 {
            // Sprint stacks on top of the base speed, so the build is felt in
            // the feet and not only in the damage numbers.  The hero's own row
            // and the siphon's sprint ride on the same multiplier.
            let spec = self.hero_spec();
            let sprint = (1.0 + 0.15 * self.boon_family(BoonFamily::Sprint))
                * WeatherField::speed_scale(self.room_index)
                * spec.speed
                * (1.0 + self.bonus.speed)
                * if self.haste_t > 0.0 { 1.40 } else { 1.0 };
            // Ease into the target speed instead of snapping to it.  A body
            // that reaches full pace on the first frame and stops dead on the
            // last reads as a sprite being teleported; a 0.1 s ramp reads as
            // weight.  The floor is high enough that control still feels crisp.
            let target = move_x * 240.0 * sprint;
            let accel = if p.on_ground { 2600.0 } else { 1500.0 };
            let bite = (accel * dt).max(1.0);
            p.vx += (target - p.vx).clamp(-bite, bite);
            if move_x == 0.0 && p.vx.abs() < 6.0 {
                p.vx = 0.0;
            }
        }

        if input.jump && p.on_ground && p.dash_time <= 0.0 {
            p.vy = -560.0;
            p.on_ground = false;
            self.fx_burst(Fx::Pulse, p.rect.x + p.rect.w * 0.25, p.rect.y + p.rect.h, 6);
        }

        p.vy = (p.vy + 900.0 * dt).min(640.0);
        let old_bottom = p.rect.y + p.rect.h;
        // Fall speed at the moment of impact: a landing off a ledge should
        // throw dust, a landing off a 2 px step should not.
        let fall = p.vy;
        p.rect.x += p.vx * dt;
        p.rect.y += p.vy * dt;
        p.rect.x = p.rect.x.clamp(0.0, WORLD_W - p.rect.w);
        // 起跳那一帧已经把 on_ground 关掉了，所以只有真从空中落回平台
        // 才触发落地压缩；贴着地面走时这个值一直是 true。
        let was_ground = p.on_ground;
        p.on_ground = false;

        if p.vy >= 0.0 {
            for platform in self.platforms.clone() {
                let new_bottom = p.rect.y + p.rect.h;
                let horizontal = p.rect.x + p.rect.w > platform.rect.x
                    && p.rect.x < platform.rect.x + platform.rect.w;
                if horizontal
                    && old_bottom <= platform.rect.y + 2.0
                    && new_bottom >= platform.rect.y
                {
                    p.rect.y = platform.rect.y - p.rect.h;
                    p.vy = 0.0;
                    p.on_ground = true;
                    // 落地压缩：从空中落下来压一下再弹回去，和脚下的灰
                    // 一起把重量交代清楚。
                    if !was_ground && fall > 160.0 {
                        p.land_time = LAND_ANIM;
                    }
                    // 硬着陆：两侧各一撮灰，落地有重量。
                    if fall > 420.0 {
                        let fx = p.rect.x + p.rect.w * 0.5;
                        let fy = p.rect.y + p.rect.h;
                        self.kick_dust(fx, fy, -1.0);
                        self.kick_dust(fx, fy, 1.0);
                    }
                    break;
                }
            }
        }

        self.player = p;

        // Camera follows the hero with a little lag.  Clamping here keeps the
        // 640 px window inside the 1280 px room at both ends.
        let focus = self.player.rect.x + self.player.rect.w * 0.5 - SCREEN_W as f32 * 0.5;
        let target = focus.clamp(0.0, WORLD_W - SCREEN_W as f32);
        self.camera_x += (target - self.camera_x) * (1.0 - (-9.0 * dt).exp());

        // Animation clocks.  This number is seconds of animation per second of
        // real time, NOT a stride multiplier: the run track is four frames at
        // 14 fps, so 1.0 plays one full stride every 0.28 s.  It used to be
        // 13.0, which drove the sheet at 182 frame flips per second and made
        // every hero look like it was vibrating in place.
        let speed = self.player.vx.abs();
        // Foot speed follows ground speed.  A fixed rate made a walking hero
        // slide along on the same 14 fps cycle as a sprinting one, which is the
        // "ice skating" tell; tying the clock to velocity keeps the feet on the
        // floor at any pace.
        let stride = if self.player.dash_time > 0.0 {
            1.7
        } else if self.player.on_ground && speed > 12.0 {
            // 步频跟地面速度走并把上限收到 1.45 倍：冲刺叠满时四帧循环
            // 也不会转成电风扇，同时中速就已有清楚的跑步节奏。
            (speed / 210.0).clamp(0.5, 1.45)
        } else if self.player.on_ground {
            IDLE_RATE
        } else {
            0.0
        };
        self.player.anim += dt * stride;
        // 后坐力 0.11 s 收完：单发看得见枪身回弹，连射时又不会一直顶在
        // 满值上变成恒定后仰。
        self.player.recoil = (self.player.recoil - dt * 9.0).max(0.0);

        // Footfall dust keeps the run readable even when the legs are hidden
        // behind a platform.
        self.dust_cd = (self.dust_cd - dt).max(0.0);
        if self.dust_cd <= 0.0 && self.player.on_ground && self.player.vx.abs() > 40.0 {
            self.dust_cd = 0.16;
            let dir = self.player.facing;
            let x = self.player.rect.x + self.player.rect.w / 2.0 - dir * 9.0 * ACTOR_SCALE;
            let y = self.player.rect.y + self.player.rect.h - 1.0;
            self.kick_dust(x, y, dir);
        }

        // 酸雨轻联动：缓存废区每五秒剥掉一层护盾，只在有护盾时发生；
        // 不会掉血，所以读起来是“被环境磨掉缓冲”而不是暗算。
        if self.weather.acid_ready(dt, self.room_index % 7 == 1 && self.scene == Scene::Combat)
            && self.player.shield > 0
        {
            self.player.shield -= 1;
            let px = self.player.rect.x + self.player.rect.w * 0.5;
            let py = self.player.rect.y + self.player.rect.h * 0.35;
            self.fx_burst(Fx::Acid, px, py, 8);
        }

        if self.gate_open && input.interact {
            if let Some(door) = self.door_near() {
                self.walk(door);
                return;
            }
        }

        if self.player.rect.y > SCREEN_H as f32 + 20.0 {
            self.finish_run(false);
            return;
        }

        self.fire_weapon(input);
        self.use_skill(input);

        self.combo_timer = (self.combo_timer - dt).max(0.0);
        if self.combo_timer <= 0.0 {
            self.combo = 0;
        }
        self.shake = (self.shake - dt * 30.0).max(0.0);

        // 自愈镀层: one cell back every nine seconds, but only a missing cell.
        // The clock holds at zero when full so it cannot be banked.
        if self.family_tier(BoonFamily::Aegis) >= 2 {
            if self.player.shield < self.player.shield_cap {
                self.shield_regen += dt;
                if self.shield_regen >= 9.0 {
                    self.shield_regen = 0.0;
                    self.player.shield += 1;
                    self.fx_burst(
                        Fx::Echo,
                        self.player.rect.x + self.player.rect.w / 2.0,
                        self.player.rect.y + self.player.rect.h * 0.4,
                        6,
                    );
                }
            } else {
                self.shield_regen = 0.0;
            }
        }

        self.update_enemies(dt);
        self.update_pets(dt);
        self.update_bullets(dt);
        self.reap_pets();
        self.update_pickups(dt, input.interact);
        self.update_drops(dt);

        let player_rect = self.player.rect;
        let invulnerable = self.player.invuln > 0.0;
        let contact_damage = self
            .enemies
            .iter()
            .filter(|enemy| {
                enemy.hp > 0 && enemy.spawn_fx <= 0.0 && player_rect.overlaps(enemy.rect)
            })
            .map(|enemy| enemy.contact_damage())
            .max()
            .unwrap_or(0);
        if contact_damage > 0 && !invulnerable {
            self.damage_player(contact_damage);
        }

        if self.scene == Scene::Combat && self.node_kind.is_combat() && !self.room_cleared {
            let alive = self.enemies.iter().any(|enemy| enemy.hp > 0);
            if alive {
                self.wave_timer = WAVE_GAP;
                self.wave_bonus_paid = false;
            } else if self.wave < self.wave_total {
                // Breathing room between waves so the kill can register.
                self.wave_timer = (self.wave_timer - dt).max(0.0);
                if self.wave_timer <= 0.0 {
                    self.enemies.clear();
                    self.start_wave();
                }
                // A cleared wave always pays, so a careful player is not forced
                // to farm drops for echoes.
                if !self.wave_bonus_paid {
                    self.wave_bonus_paid = true;
                    self.bonus_echoes += WAVE_CLEAR_BONUS;
                }
            } else {
                // Keep any body that is still playing its death pose; a boss
                // that vanishes on the killing frame reads as a bug.
                self.enemies.retain(|enemy| enemy.hp > 0 || enemy.death_t > 0.0);
                self.room_cleared = true;
                self.gate_open = true;
                self.rooms_cleared += 1;
                self.bonus_echoes += ROOM_CLEAR_BONUS;
                // 清房是孵化的时刻：蛋在这里破壳，宠物也在这里长经验。
                self.hatch_eggs();
                let risk = self.node_kind == NodeKind::Risk;
                let boss = self.node_kind == NodeKind::Boss;
                let trial = self.node_kind == NodeKind::Trial;
                let trial_kept = !self.trial_hit_taken && (!self.trial_no_skill || !self.trial_used_skill);
                let coins = if risk {
                    ROOM_COINS * 2
                } else if boss {
                    // 区主的赏金按层递增：第一层只抵一次清房，终章最厚。
                    self.bosses_beaten += 1;
                    floor_boss_coins(self.node_index)
                } else if trial {
                    if trial_kept { ROOM_COINS * 2 } else { ROOM_COINS / 2 }
                } else {
                    // 深度与房间词缀一起抬赏金：越往下、规矩越狠，清房越值。
                    ((ROOM_COINS as f32 * self.room_pay_scale()).round() as u32).max(1)
                };
                self.coins += coins;
                self.coins_earned += coins;
                if trial && trial_kept {
                    if let Some(kind) = self.random_boon() {
                        self.apply_boon(kind);
                    }
                }
                if self.node_kind == NodeKind::Vault {
                    // Double the floor loot: a short guard wave pays in drops.
                    let drops = 4 + self.special.map(|s| (s % 3) as usize).unwrap_or(0);
                    for i in 0..drops {
                        let kind = match i % 4 {
                            0 => DropKind::Shard,
                            1 => DropKind::Cell,
                            2 => DropKind::Medkit,
                            _ => DropKind::Card,
                        };
                        let x = 70.0 + i as f32 * 145.0;
                        self.drops.push(crate::game::Drop {
                            active: true,
                            kind,
                            rect: Rect::new(x, FLOOR_Y - 18.0, 20.0, 18.0),
                            phase: i as f32 * 1.3,
                        });
                    }
                }
                let gate = gate_rect();
                self.fx_burst(Fx::Victory, gate.x + gate.w / 2.0, gate.y + gate.h / 2.0, 22);
                self.shake = self.shake.max(4.0);
                let label = match self.node_kind {
                    NodeKind::Elite => "精英已清空",
                    NodeKind::Risk => "风险已兑现",
                    NodeKind::Boss => "首领已击破",
                    NodeKind::Trial if trial_kept => "试炼达成 · 双倍结算",
                    NodeKind::Trial => "试炼失败 · 结算减半",
                    NodeKind::Vault => "藏宝房已开启",
                    _ => "房间已清空",
                };
                // The second half of a risk payout is a free implant.
                if risk {
                    if let Some(kind) = self.random_boon() {
                        self.apply_boon(kind);
                    }
                }
                // 区主倒下时留下一个植入体：每一次下楼都看得见收获。
                if boss {
                    if let Some(kind) = self.random_boon() {
                        self.apply_boon(kind);
                    }
                    self.shake = self.shake.max(if boss { 9.0 } else { 6.0 });
                    self.fx_burst(Fx::Victory, 320.0, 300.0, if boss { 40 } else { 28 });
                }
                self.toast = format!(
                    "{}  残响 +{}  数据币 +{}",
                    label, ROOM_CLEAR_BONUS, coins
                );
                self.toast_timer = 2.6;
            }
        }
    }

    /// The damage one non-crit shot of `roll` would land, with the build's flat
    /// bonuses and the gun's own 过载核心 already folded in.  The HUD and the
    /// 武器房 cards both read this, so the number a player compares is the
    /// number the shot actually deals.
    pub fn roll_damage(&self, roll: &Roll) -> i32 {
        let power = self.boon_family(BoonFamily::Power).round() as i32;
        let power_tier = self.family_tier(BoonFamily::Power);
        let spec = self.hero_spec();
        let mut base = self.player.damage + roll.kind.damage_bonus() + power + spec.power;
        // 裂隙共鸣 and 轮回记忆 both turn something the run already counts into
        // damage: the build for one, the room's body count for the other.
        if spec.id == HERO_SURGE {
            base += (self.boon_total() / 8) as i32;
        }
        if spec.id == HERO_HUNTER {
            base += (self.kill_streak / 8) as i32;
        }
        if power_tier >= 1 {
            base = (base as f32 * 1.15).round() as i32;
        }
        // 过载核心 lands after the family tiers, so a rolled +20% is worth the
        // same whether or not the build is deep.
        if roll.damage_mult() != 1.0 {
            base = ((base as f32 * roll.damage_mult()).round() as i32).max(1);
        }
        base
    }

    /// Shots per second of a given gun, 伺服击发 included.  Floored at one
    /// decimal in the card so two near-identical guns still compare.
    pub fn roll_rate(&self, roll: &Roll) -> i32 {
        let cd = ((roll.kind.spec().cooldown * roll.cooldown_mult())
            / (1.0 + self.bonus.rate))
            .max(0.01);
        (1.0 / cd).round() as i32
    }

    /// What the gun in hand hits for before crits and the hero windows.
    pub fn shot_base(&self) -> i32 {
        self.roll_damage(&self.gun)
    }

    fn fire_weapon(&mut self, input: InputState) {
        if !input.fire || self.player.fire_cd > 0.0 {
            return;
        }
        let p = self.player.clone();
        // The affixes are copied out with the model, so every read below is a
        // plain value and the gun cannot change under a half-resolved shot.
        let gun = self.gun;
        let weapon = gun.kind;
        // 元素装药 travels with the shot, not with the gun: the bullet records
        // what it was loaded with at the muzzle.
        let load = gun.element().unwrap_or((Element::None, 0));
        let len = (p.aim_x * p.aim_x + p.aim_y * p.aim_y).sqrt().max(1.0);
        let bx = p.aim_x / len;
        let by = p.aim_y / len;
        // Muzzle sits at hand height rather than on the chest: the character
        // sheet is unarmed, so shots have to leave from the leading hand.
        let muzzle_x = p.rect.x + p.rect.w / 2.0 + bx * 16.0 * ACTOR_SCALE;
        let muzzle_y = p.rect.y + p.rect.h * 0.54 + by * 12.0 * ACTOR_SCALE;

        // The build is resolved here, per shot, so no buff needs a cached stat.
        // Family tiers are read the same way: they are thresholds over the same
        // points the family total already carries, never a second stack.
        let base_damage = self.shot_base();
        let crit_points = self.boon_family(BoonFamily::Crit);
        let crit_tier = self.family_tier(BoonFamily::Crit);
        // 校准瞄具 adds flat points on top of the family's rate, so a gun can
        // crit on a build that never invested in 暴击.
        let crit_bonus = gun.crit_bonus();
        let crit_chance = (0.12 * crit_points
            + if crit_tier >= 1 { 0.08 } else { 0.0 }
            + crit_bonus
            + self.bonus.crit)
            .clamp(0.0, 0.95);
        let crit = (crit_points > 0.0 || crit_bonus > 0.0 || self.bonus.crit > 0.0)
            && self.next_rand() < crit_chance;
        // 致命收割 sets the base, the 天赋盘 adds on top of it so a deep build
        // can push crits past 2.5x without needing the tier.
        let crit_mult = (if crit_tier >= 2 { 2.5 } else { 2.0 }) + self.bonus.crit_mult;
        // The three hero windows all read as a multiplier on the shot, so a
        // buffed round and a normal round share every other rule.
        let mut window = 1.0;
        if self.cloak_t > 0.0 {
            window += 0.5;
        }
        if self.surge_t > 0.0 {
            window += 0.5;
        }
        if self.empower_t > 0.0 {
            window += 0.3;
        }
        let damage = (if crit {
            (base_damage as f32 * crit_mult).round()
        } else {
            base_damage as f32
        } * window)
            .round() as i32;
        let pierce_tier = self.family_tier(BoonFamily::Pierce);
        let pierce = self.boon_family(BoonFamily::Pierce).round() as u8
            + if pierce_tier >= 1 { 1 } else { 0 }
            + gun.extra_pierce();
        let split_tier = self.family_tier(BoonFamily::Split);
        let split = self.boon_family(BoonFamily::Split).round() as u32
            + if split_tier >= 1 { 1 } else { 0 }
            + gun.extra_shots();
        // Tier II swaps width for focus: the extra shots still fan out, they
        // just stay near the crosshair instead of spraying the room.
        let spread_step = if split_tier >= 2 { 0.07 } else { 0.10 };
        let rapid_tier = self.family_tier(BoonFamily::Rapid);
        let rapid = 0.86_f32.powf(self.boon_family(BoonFamily::Rapid))
            * if rapid_tier >= 1 { 0.88 } else { 1.0 };

        for offset in weapon.offsets() {
            for k in 0..=split {
                // Extra shots fan symmetrically around the base angle, so a
                // split weapon still points where the player aims.
                let spread = if split == 0 {
                    0.0
                } else {
                    (k as f32 - split as f32 / 2.0) * spread_step
                };
                let angle = offset + spread;
                let cos = angle.cos();
                let sin = angle.sin();
                let vx = (bx * cos - by * sin) * weapon.speed() * gun.speed_mult();
                let vy = (bx * sin + by * cos) * weapon.speed() * gun.speed_mult();
                self.spawn_loaded_bullet(
                    muzzle_x,
                    muzzle_y,
                    vx,
                    vy,
                    true,
                    damage,
                    weapon.style(),
                    pierce,
                    load.0,
                    load.1,
                );
            }
        }

        // 循环中断：one shot in eight costs nothing, so a maxed Rapid build
        // reads as a stutter of free rounds rather than a flat cooldown cut.
        let free = rapid_tier >= 2 && self.next_rand() < 0.12;
        // 畸变爆发 also runs the action faster, not just hotter.
        let overclock = if self.surge_t > 0.0 { 0.60 } else { 1.0 };
        self.player.fire_cd = if free {
            0.0
        } else {
            // 伺服击发 runs the action faster on top of whatever the build
            // already does; the same 0.05 s floor keeps it from stalling.
            (weapon.cooldown() * rapid * overclock * gun.cooldown_mult()
                / (1.0 + self.bonus.rate))
            .max(0.05)
        };
        self.player.recoil = 1.0;
        // 连射时让一轮攻击动作先播完：每发都把 attack_time 拨回 0.22 会让
        // 四帧表不停跳回起手帧，枪像在抖。只有上一轮走完（包括慢枪单发）
        // 才开新一轮；中间每一发仍然各自给一次后坐力。
        if self.player.attack_time <= 0.0 {
            self.player.attack_time = ATTACK_ANIM;
        }
        // Slow guns get the low, heavy shot; the fast ones a short click.
        crate::audio::play(if weapon.cooldown() >= 0.28 {
            Sfx::ShootHeavy
        } else {
            Sfx::Shoot
        });
        self.fx_burst(
            if crit { Fx::Glitch } else { Fx::Pulse },
            muzzle_x,
            muzzle_y,
            if crit { 8 } else { 2 },
        );
    }

    /// The X button.  Each hero owns exactly one verb, dispatched here, and the
    /// cooldown comes from the same row the HUD skill block reads — the meter
    /// and the gate can never disagree about how long is left.
    fn use_skill(&mut self, input: InputState) {
        if !input.skill || self.player.skill_cd > 0.0 {
            return;
        }
        let spec = self.hero_spec();
        self.trial_used_skill = true;
        // 脉冲电容 only touches the EMP: the other six verbs are the hero's, not
        // the gun's, and a capacitor has no business shortening them.
        let cd = if spec.kind == SkillKind::Emp {
            spec.cd * self.gun.emp_mult()
        } else {
            spec.cd
        };
        self.player.skill_cd = cd;
        self.player.skill_cd_max = cd;
        self.player.skill_time = SKILL_ANIM;
        let cx = self.player.rect.x + self.player.rect.w / 2.0;
        let cy = self.player.rect.y + self.player.rect.h * 0.46;
        self.shake = self.shake.max(5.0);
        self.fx_burst(Fx::Chain, cx, cy, 28);

        match spec.kind {
            SkillKind::Emp => {
                // 电磁脉冲弹: the front of the barrage goes down first, then the
                // bodies behind it stall.  A defensive button, not a nuke.
                for bullet in self.bullets.iter_mut() {
                    if !bullet.active || bullet.friendly {
                        continue;
                    }
                    let dx = bullet.x - cx;
                    let dy = bullet.y - cy;
                    if dx * dx + dy * dy < 160.0 * 160.0 {
                        bullet.active = false;
                    }
                }
                self.hit_ring(cx, cy, 120.0, 1, 0.6);
            }
            SkillKind::Siphon => {
                // 碎片虹吸: every loose coin and gun in the world arrives at the
                // boots, so the pick-up pass collects them on the next frame.
                for drop in self.drops.iter_mut() {
                    if drop.active {
                        drop.rect.x = cx - drop.rect.w * 0.5;
                        drop.rect.y = cy;
                    }
                }
                for pickup in self.pickups.iter_mut() {
                    if pickup.active {
                        pickup.rect.x = cx - pickup.rect.w * 0.5;
                        pickup.rect.y = cy;
                    }
                }
                self.haste_t = 4.0;
                self.coins += 3;
                self.coins_earned += 3;
                self.toast = "碎片虹吸 · 全场掉落归位，4 秒提速".into();
                self.toast_timer = 2.0;
            }
            SkillKind::Cloak => {
                // 幽灵潜行: nothing aims at what it cannot see.  `cloak_t` is read
                // by the damage path and by the shot maths (damage +50%).
                self.cloak_t = 3.0;
                self.player.invuln = self.player.invuln.max(3.0);
                for enemy in self.enemies.iter_mut() {
                    enemy.fire_timer = enemy.fire_timer.max(1.2);
                }
                self.toast = "幽灵潜行 · 3 秒不被看见".into();
                self.toast_timer = 2.0;
            }
            SkillKind::Charge => {
                // 壁垒冲击: a straight line with the shoulder down.  The sweep
                // lands once, at the press — a per-frame trample would delete
                // anything the charge passed through.
                self.charge_t = 0.35;
                self.player.vx = self.player.facing * 620.0;
                self.player.invuln = self.player.invuln.max(0.35);
                let mut defeated: Vec<Enemy> = Vec::new();
                for enemy in self.enemies.iter_mut() {
                    if enemy.hp <= 0 {
                        continue;
                    }
                    let ex = enemy.rect.x + enemy.rect.w * 0.5;
                    let ey = enemy.rect.y + enemy.rect.h * 0.5;
                    let ahead = (ex - cx) * self.player.facing;
                    if !(-24.0..=240.0).contains(&ahead) || (ey - cy).abs() > 74.0 {
                        continue;
                    }
                    enemy.take_hit(2);
                    enemy.hit_flash = 0.12;
                    enemy.fire_timer = enemy.fire_timer.max(0.8);
                    if !enemy.is_boss() {
                        enemy.rect.x = (enemy.rect.x + self.player.facing * 58.0)
                            .clamp(6.0, WORLD_W - enemy.rect.w - 6.0);
                    }
                    if enemy.hp <= 0 {
                        if enemy.is_boss() {
                            enemy.death_t = BOSS_DEATH_TIME;
                        }
                        defeated.push(enemy.clone());
                    }
                }
                for fallen in defeated {
                    self.resolve_kill(&fallen);
                }
                self.toast = "壁垒冲击 · 撞开一条路".into();
                self.toast_timer = 2.0;
            }
            SkillKind::Surge => {
                // 畸变爆发: the build runs hot, and the price is a heart, paid on
                // the frame the window closes (see `update_combat`).
                self.surge_t = 8.0;
                self.toast = "畸变爆发 · 8 秒超载".into();
                self.toast_timer = 2.0;
            }
            SkillKind::Echo => {
                // 亡者回响: the room's dead answer at once, everywhere.
                self.hit_ring(cx, cy, WORLD_W, 3, 0.0);
                for _ in 0..10 {
                    let x = self.camera_x + 32.0 + self.next_rand() * (SCREEN_W as f32 - 64.0);
                    let y = 150.0 + self.next_rand() * 240.0;
                    self.particles.emit(Fx::Echo, x, y, 6);
                }
                self.toast = "亡者回响 · 全屏攻击波".into();
                self.toast_timer = 2.0;
            }
            SkillKind::Blink => {
                // 裂隙折跃: a short step through the barrage, then a window
                // where the gun hits harder.
                let step = 180.0 * self.player.facing;
                self.player.rect.x =
                    (self.player.rect.x + step).clamp(0.0, WORLD_W - self.player.rect.w);
                self.player.invuln = self.player.invuln.max(1.4);
                self.empower_t = 4.0;
                self.fx_burst(Fx::Blade, cx, cy, 16);
                self.toast = "裂隙折跃 · 4 秒输出窗口".into();
                self.toast_timer = 2.0;
            }
        }

        if self.room_index % 7 == 3 {
            // 静谧墓园：技能击中雾里的目标会炸开一团紫雾。
            self.fx_burst(Fx::VioletFog, cx, cy, 16);
        }
    }

    /// Chip every living body inside `radius` of a point, with an optional
    /// hold on their trigger, and run the kills through the one path that pays
    /// them out.  Shared by the EMP, the echo wave and the shoulder charge, so
    /// none of them can invent its own kill accounting.
    fn hit_ring(&mut self, cx: f32, cy: f32, radius: f32, damage: i32, stun: f32) {
        let mut defeated: Vec<Enemy> = Vec::new();
        for enemy in &mut self.enemies {
            if enemy.hp <= 0 {
                continue;
            }
            let ex = enemy.rect.x + enemy.rect.w / 2.0;
            let ey = enemy.rect.y + enemy.rect.h / 2.0;
            let dx = ex - cx;
            let dy = ey - cy;
            if dx * dx + dy * dy >= radius * radius {
                continue;
            }
            enemy.take_hit(damage);
            enemy.hit_flash = 0.12;
            if stun > 0.0 {
                enemy.fire_timer = (enemy.fire_timer + stun).max(stun);
            }
            if enemy.hp <= 0 {
                if enemy.is_boss() {
                    enemy.death_t = BOSS_DEATH_TIME;
                }
                defeated.push(enemy.clone());
            }
        }
        for fallen in defeated {
            self.resolve_kill(&fallen);
        }
    }

    /// 玩家现在够得着哪扇门。
    ///
    /// 左右门就是房间两头的那两个口；上下门在中段的竖井上——地面上一个
    /// 发光的洞是下行，天花板上一个通风口是上行。只有清过房（或首领已经
    /// 倒下）门才认人。
    pub fn door_near(&self) -> Option<u8> {
        if !self.gate_open {
            return None;
        }
        let cell = self.map.at(self.cell)?;
        let rect = self.player.rect;
        let cx = rect.x + rect.w * 0.5;
        // 首领房清完，右门就是下行的入口。
        if self.node_kind == NodeKind::Boss {
            if rect.x + rect.w >= gate_rect().x - 30.0 {
                return Some(crate::dungeon::DOOR_E);
            }
            return None;
        }
        if cell.has(crate::dungeon::DOOR_E) && rect.x + rect.w >= gate_rect().x - 30.0 {
            return Some(crate::dungeon::DOOR_E);
        }
        if cell.has(crate::dungeon::DOOR_W) && rect.x <= 24.0 {
            return Some(crate::dungeon::DOOR_W);
        }
        let mid = (cx - WORLD_W * 0.5).abs() < 72.0;
        if cell.has(crate::dungeon::DOOR_S) && mid && rect.y + rect.h >= FLOOR_Y - 8.0 {
            return Some(crate::dungeon::DOOR_S);
        }
        if cell.has(crate::dungeon::DOOR_N) && mid && rect.y < 172.0 {
            return Some(crate::dungeon::DOOR_N);
        }
        None
    }

    /// 下一层：重新长一张房间图，站在入口那格。
    pub fn start_floor(&mut self, floor: usize) {
        self.node_index = floor.min(NODE_COUNT - 1);
        let level = self.node_index;
        let mut rng = self.rng;
        let map = crate::dungeon::generate(
            &mut || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                (rng & 0xFFFF) as f32 / 65535.0
            },
            level,
        );
        self.rng = rng;
        self.map = map;
        self.cell = self.map.start;
        if let Some(cell) = self.map.at_mut(self.cell) {
            cell.visited = true;
        }
        self.load_cell();
    }

    /// 走出一扇门：把当前格记成清过/走过，站到隔壁那格再进房。
    ///
    /// 清过的房可以回头走，所以这里只认门，不认进度；只有首领房例外——
    /// 里面那一位倒下之后，门口的灯改成"下行"，走哪扇门都是下一层。
    pub fn walk(&mut self, door: u8) {
        if self.node_kind == NodeKind::Boss {
            self.leave_floor();
            return;
        }
        let Some(next) = self.map.step(self.cell, door) else {
            return;
        };
        if let Some(cell) = self.map.at_mut(self.cell) {
            cell.cleared = self.room_cleared;
            cell.visited = true;
        }
        self.cell = next;
        if let Some(cell) = self.map.at_mut(next) {
            cell.visited = true;
        }
        self.load_cell();
    }

    /// 下楼：这一章归档，然后要么再长一层，要么站到核心面前。
    fn leave_floor(&mut self) {
        // Walking out of a chapter files it in the cabinet.
        self.archive_chapter(self.node_index);
        self.sync_lamps();
        if self.node_index + 1 >= NODE_COUNT {
            self.open_core();
            return;
        }
        self.start_floor(self.node_index + 1);
    }

    /// The last door in the run is not a door.  Behind it the core asks the one
    /// question the whole descent was building to, so instead of paying out
    /// straight away the run stops on three answers.
    fn open_core(&mut self) {
        self.archive_chapter(NODE_COUNT - 1);
        self.ending_cursor = 0;
        self.ending_taken = 0;
        self.epilogue_t = 0.0;
        self.scene = Scene::Ending;
        self.save_dirty = true;
        self.fx_burst(Fx::Victory, 320.0, 200.0, 30);
    }

    /// Which answers the core will accept this run.  Sealing and taking are
    /// always on the table — they are a choice, not a prize.  The walker is the
    /// hidden one: it wants every file in the cabinet and a hero who has
    /// already learned how not to be seen (缄默).
    pub fn ending_available(&self, index: usize) -> bool {
        match ENDINGS[index.min(ENDING_COUNT - 1)].bit {
            ENDING_WALKER => {
                self.save.archives.count_ones() as usize == NODE_COUNT
                    && self.hero == HERO_GHOST
            }
            _ => true,
        }
    }

    /// Why an answer is greyed out, so the card is never a dead end.
    pub fn ending_hint(&self, index: usize) -> &'static str {
        if self.ending_available(index) {
            return "";
        }
        let have = self.save.archives.count_ones() as usize;
        if have < NODE_COUNT {
            "档案未集齐"
        } else {
            "需要缄默走完终章"
        }
    }

    /// 灯牌点亮：八条条件全都可重算，所以没有额外的进度字段。一局结束、
    /// 一次归档或一次换枪之后跑一遍，把满足的位并进 `save.lamps`；写进
    /// 存档的灯不会再灭，墙上永远记得做到过什么。
    pub fn sync_lamps(&mut self) {
        let mut bits = 0u32;
        if self.save.runs > 0 {
            bits |= LAMPS[0].bit;
        }
        if self.save.archives.count_ones() as usize == NODE_COUNT {
            bits |= LAMPS[1].bit;
        }
        let all_answers = ENDING_SEAL | ENDING_TAKE | ENDING_WALKER;
        if self.save.endings & all_answers == all_answers {
            bits |= LAMPS[2].bit;
        }
        if self.best_combo >= 20 {
            bits |= LAMPS[3].bit;
        }
        if self.echoes_gained.max(self.pending_echoes()) >= 800 {
            bits |= LAMPS[4].bit;
        }
        if self.run_swaps >= 8 {
            bits |= LAMPS[5].bit;
        }
        if self.bosses_beaten >= 3 {
            bits |= LAMPS[6].bit;
        }
        if self.save.endings & ENDING_WALKER != 0 {
            bits |= LAMPS[7].bit;
        }
        if bits & !self.save.lamps != 0 {
            self.save.lamps |= bits;
            self.save_dirty = true;
        }
    }

    pub fn lamp_lit(&self, index: usize) -> bool {
        self.save.lamps & LAMPS[index.min(LAMP_COUNT - 1)].bit != 0
    }

    /// 灯下的那一行：亮着的写条件，没亮的写还差多少。整面墙都能读懂，
    /// 才不至于变成八个问号。
    pub fn lamp_hint(&self, index: usize) -> String {
        let index = index.min(LAMP_COUNT - 1);
        if self.lamp_lit(index) {
            return LAMPS[index].hint.to_string();
        }
        match index {
            0 => "完成一局".to_string(),
            1 => format!("档案 {}/{}", self.save.archives.count_ones(), NODE_COUNT),
            2 => format!("结局 {}/3", (self.save.endings & 0b111).count_ones()),
            3 => format!("连击 {}/20", self.best_combo),
            4 => format!("残响 {}", self.echoes_gained.max(self.pending_echoes())),
            5 => format!("换枪 {}/8", self.run_swaps),
            6 => format!("区主 {}/3", self.bosses_beaten.min(3)),
            _ => "七章齐".to_string(),
        }
    }

    /// Answer the core.  Pays the ending once, files the cabinet, and hands
    /// over to the epilogue.
    pub fn choose_ending(&mut self, index: usize) {
        let index = index.min(ENDING_COUNT - 1);
        if !self.ending_available(index) {
            return;
        }
        let bit = ENDINGS[index].bit;
        self.ending_taken = bit;
        self.ending_cursor = index;
        if self.save.endings & bit == 0 {
            self.save.endings |= bit;
        }
        self.sync_lamps();
        self.epilogue_t = 0.0;
        self.scene = Scene::Epilogue;
        self.save_dirty = true;
        self.fx_burst(Fx::Victory, 320.0, 210.0, 44);
    }

    /// Leave the epilogue for the settlement screen, which pays the run.
    pub fn close_epilogue(&mut self) {
        if self.scene == Scene::Epilogue {
            self.finish_run(true);
        }
    }

    /// One kill: chain counter, chain bonus, coins, loot.  Keep this the only
    /// place that touches `kills`, so the HUD counter can never drift from the
    /// loot or the coin purse.
    fn register_kill(&mut self, x: f32, y: f32, elite: bool, affix: Option<EliteAffix>) {
        self.kills += 1;
        // Companions learn from every body that drops.  The team shares one
        // XP counter, so an egg picked up late hatches at the current level.
        self.pet_gain_xp();
        self.combo += 1;
        self.combo_timer = COMBO_WINDOW;
        if self.combo > self.best_combo {
            self.best_combo = self.combo;
        }
        // Every five chained kills pays one extra echo, capped at +4.
        if self.combo % 5 == 0 {
            self.bonus_echoes += (self.combo / 5).min(4);
        }
        // An affixed elite is the most dangerous body in the room, so it is
        // also the best paid one: the purse scales with the puzzle.  数据掠夺
        // multiplies whatever the body was worth.
        let coins = if elite { ELITE_COINS } else { KILL_COINS }
            + if affix.is_some() { AFFIX_COINS } else { 0 };
        // 数据掠夺 pays a fraction of a coin per body, so a 40% bonus has to
        // land as an extra coin now and then rather than rounding away on the
        // one-coin kills that make up most of a room.
        let paid = coins as f32 * self.hero_spec().pay;
        let mut coins = paid.floor() as u32;
        if self.next_rand() < paid - coins as f32 {
            coins += 1;
        }
        self.coins += coins;
        self.coins_earned += coins;
        // 轮回记忆 reads this, and the room change clears it.
        self.kill_streak += 1;

        // Leech: kills trickle health back, more often at higher levels.
        let leech = self.boon_family(BoonFamily::Leech);
        let leech_tier = self.family_tier(BoonFamily::Leech);
        if leech > 0.0 {
            self.kills_since_heal += 1;
            let discount = if leech_tier >= 1 { 4.0 } else { 0.0 };
            let need = (16.0 - 3.0 * leech - discount).max(4.0).round() as u32;
            if self.kills_since_heal >= need {
                self.kills_since_heal = 0;
                if self.player.hp < self.player.max_hp {
                    self.player.hp += 1;
                    self.fx_burst(Fx::Echo, x, y, 5);
                }
            }
        }
        // 吞噬协议: an elite body is worth three heals at once, so the tier pays
        // out exactly when the room just got quieter.
        if leech_tier >= 2 && elite && self.player.hp < self.player.max_hp {
            self.player.hp = (self.player.hp + 3).min(self.player.max_hp);
            self.fx_burst(Fx::Echo, x, y, 12);
        }
        // 虹吸导管: the gun carries its own slow drip, so a build that never
        // touched 汲取 still gets something back from a long room.
        let siphon = self.gun.siphon_need();
        if siphon > 0 {
            self.kills_since_siphon += 1;
            if self.kills_since_siphon >= siphon {
                self.kills_since_siphon = 0;
                if self.player.hp < self.player.max_hp {
                    self.player.hp += 1;
                    self.fx_burst(Fx::Echo, x, y, 7);
                }
            }
        }
        // 血蛭 companion: every few kills returns a cell.  It shares the tally
        // with 虹吸 so a leech build and a siphon gun each keep their schedule.
        let pet_leech = self
            .pets
            .iter()
            .filter(|pet| pet.kind == crate::pets::PetKind::Leech)
            .map(|pet| crate::pets::Pet::aura(pet.kind, pet.level) as u32)
            .min()
            .unwrap_or(0);
        if pet_leech > 0 {
            self.kills_since_heal += 1;
            if self.kills_since_heal >= pet_leech {
                self.kills_since_heal = 0;
                if self.player.hp < self.player.max_hp {
                    self.player.hp += 1;
                    self.fx_burst(Fx::Echo, x, y, 8);
                }
            }
        }
        self.roll_drop(x, y, elite);
        self.roll_weapon_drop(x, y, elite);
    }

    /// One kill, fully resolved: particles, bookkeeping, then whatever the
    /// affix leaves behind.  Both damage paths end here, so an affix can never
    /// fire on the magazine and stay silent on the EMP.
    fn resolve_kill(&mut self, fallen: &Enemy) {
        let x = fallen.rect.x + fallen.rect.w / 2.0;
        let y = fallen.rect.y + fallen.rect.h / 2.0;
        self.fx_burst(Fx::Burst, x, y, 14);
        crate::audio::play(if fallen.is_boss() { Sfx::Death } else { Sfx::Kill });
        // 烧着的尸体把火递给最近的一具：灼热因此不只是"对单体更多伤害"，
        // 在一群挤在一起的小怪里，它会自己走一圈。
        if fallen.status.burn_t > 0.0 {
            let spread = fallen.status.burn_dps * crate::elements::BURN_SPREAD_SHARE;
            let mut best: Option<(usize, f32)> = None;
            for (i, other) in self.enemies.iter().enumerate() {
                if other.hp <= 0 {
                    continue;
                }
                let d = (other.rect.x - fallen.rect.x).powi(2)
                    + (other.rect.y - fallen.rect.y).powi(2);
                if d > (crate::elements::CHAIN_RADIUS * 1.4).powi(2) {
                    continue;
                }
                if best.map_or(true, |(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
            if let Some((i, _)) = best {
                let target = &mut self.enemies[i];
                target.status.burn_dps = target.status.burn_dps.max(spread);
                target.status.burn_t = target.status.burn_t.max(crate::elements::BURN_SPREAD_TIME);
                let tx = target.rect.x + target.rect.w * 0.5;
                let ty = target.rect.y + target.rect.h * 0.5;
                self.fx_burst(Fx::Scorch, tx, ty, 5);
            }
        }
        self.register_kill(x, y, fallen.elite, fallen.affix);
        match fallen.affix {
            Some(EliteAffix::Split) => {
                let hp = (fallen.max_hp as f32 * AFFIX_SPLIT_SHARE).round() as i32;
                for side in [-1.0f32, 1.0] {
                    let child_x = (x + side * 34.0).clamp(20.0, WORLD_W - 20.0);
                    let floor = if fallen.kind.is_flying() { 318.0 } else { FLOOR_Y };
                    let mut child = Enemy::new(fallen.kind, child_x, floor, fallen.theme);
                    child.hp = hp.max(2);
                    child.max_hp = child.hp;
                    child.spawn_fx = SPAWN_TIME;
                    child.phase = self.next_rand() * 8.0;
                    self.enemies.push(child);
                }
            }
            Some(EliteAffix::Burst) => {
                // The ring is slow and wide: it punishes standing on the body,
                // and a dash clears it in any direction.
                for k in 0..AFFIX_BURST_SHOTS {
                    let angle = k as f32 / AFFIX_BURST_SHOTS as f32 * std::f32::consts::TAU;
                    self.spawn_bullet(
                        x,
                        y,
                        angle.cos() * 168.0,
                        angle.sin() * 168.0,
                        false,
                        1,
                        ENEMY_STYLE,
                        0,
                    );
                }
                self.shake = self.shake.max(4.0);
            }
            _ => {}
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let player = self.player.clone();
        // Copied out before the loop: the enemies are borrowed mutably below,
        // and the omen is a small enum, not state the fight rewrites.
        let omen = self.boss_omen;
        let mut spawns: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut summons: Vec<(EnemyKind, f32)> = Vec::new();
        let mut breaks: Vec<(f32, f32)> = Vec::new();
        // A burn can kill, and a kill pays out through `resolve_kill`, which
        // needs `self` — so the corpses and the smoke leave this loop with the
        // rest of the deferred work.
        let mut burned: Vec<Enemy> = Vec::new();
        let mut puffs: Vec<(f32, f32, Fx)> = Vec::new();

        for enemy in &mut self.enemies {
            if enemy.hp <= 0 {
                // A dead boss still owns the screen for a beat: the death pose
                // is the only "you won" the fight gets before the gate opens.
                enemy.death_t = (enemy.death_t - dt).max(0.0);
                continue;
            }
            enemy.hit_flash = (enemy.hit_flash - dt).max(0.0);
            enemy.spawn_fx = (enemy.spawn_fx - dt).max(0.0);
            // 状态先于动作结算：身上还带着火的身体，就算这一帧没有新子弹
            // 打进来，也该在火上把剩下的血烧完。
            let burn = enemy.status.tick(dt);
            if enemy.status.burn_t > 0.0 {
                // One ember per frame per burning body: enough to read at a
                // glance, cheap enough that a whole room can burn at once.
                puffs.push((
                    enemy.rect.x + enemy.rect.w * 0.5,
                    enemy.rect.y + enemy.rect.h * 0.5,
                    Fx::Scorch,
                ));
            }
            if burn > 0 {
                enemy.hp -= burn;
                if enemy.hp <= 0 {
                    if enemy.is_boss() {
                        enemy.death_t = BOSS_DEATH_TIME;
                    }
                    burned.push(enemy.clone());
                    continue;
                }
            }
            if enemy.status.frozen() {
                // 冰结: the body holds entirely — no walk, no shot, no script.
                // Only the ice clock keeps running.
                enemy.status.freeze = (enemy.status.freeze - dt).max(0.0);
                continue;
            }
            // 冰结/减速 runs one clock for the whole body: shadow `dt` so the
            // walk, the trigger and a boss's script all slow by the same share.
            let dt = dt * enemy.status.pace();
            let pcx = player.rect.x + player.rect.w / 2.0;
            let pcy = player.rect.y + player.rect.h / 2.0;

            if let Some(boss) = enemy.boss {
                let was_broken = enemy.boss_broken;
                boss_step(enemy, boss, &player, dt, omen, &mut spawns, &mut summons);
                if enemy.boss_broken && !was_broken {
                    // The roar: report it, and call the two bodies that keep
                    // the floor busy while the field is being cleared.
                    let cx = enemy.rect.x + enemy.rect.w / 2.0;
                    breaks.push((cx, enemy.rect.y + enemy.rect.h * 0.5));
                    summons.push((EnemyKind::Maw, (cx - 84.0).clamp(30.0, WORLD_W - 30.0)));
                    summons.push((EnemyKind::Drone, (cx + 84.0).clamp(30.0, WORLD_W - 30.0)));
                }
                continue;
            }

            if enemy.kind.is_flying() {
                // Bob around the hover line the wave placed it on.  `phase` is
                // animation seconds now, so the sway runs at 3 rad/s (about
                // half a hertz) instead of multiplying a sped-up clock.
                let base = enemy.floor_y - enemy.rect.h - enemy.float_lift;
                enemy.phase += dt;
                enemy.rect.y = base + (enemy.phase * 3.0).sin() * 5.0;
            }

            // Every body turns to face the hero on every frame.  `dir` is what
            // the sprite pass mirrors on, so a monster that drifts right is
            // also looking right — nothing moonwalks backwards into the player.
            let body_x = enemy.rect.x + enemy.rect.w * 0.5;
            let gap = pcx - body_x;
            if gap.abs() > 4.0 {
                enemy.dir = gap.signum();
            }
            let gap = gap.abs();

            // Engagement range: a monster still half a room away keeps its
            // trigger cold.  Holding the timer just above zero (instead of
            // letting it run down) means nothing fires on the frame it walks
            // into range — there is always a tell before the first shot.
            if gap > FIRE_RANGE && enemy.fire_timer < 0.5 {
                enemy.fire_timer = 0.5;
            }

            // Affixes run on their own clocks, above whatever body they landed
            // on: they are a layer, not a seventh monster.
            match enemy.affix {
                Some(EliteAffix::Aegis) => {
                    if enemy.affix_guard < AFFIX_GUARD_CELLS {
                        enemy.affix_regen += dt;
                        if enemy.affix_regen >= AFFIX_GUARD_REGEN {
                            enemy.affix_guard += 1;
                            enemy.affix_regen = 0.0;
                        }
                    }
                }
                Some(EliteAffix::Caller) => {
                    enemy.affix_timer -= dt;
                    if enemy.affix_timer <= 0.0 {
                        enemy.affix_timer = AFFIX_CALL_INTERVAL;
                        let side = if enemy.dir >= 0.0 { 46.0 } else { -46.0 };
                        let x = (enemy.rect.x + enemy.rect.w * 0.5 + side)
                            .clamp(24.0, WORLD_W - 24.0);
                        summons.push((enemy.kind, x));
                    }
                }
                _ => {}
            }

            match enemy.kind {
                EnemyKind::Drone => {
                    // Hovers in toward the hero and holds a short stand-off,
                    // then snaps a single aimed shot.  No more pinball turns
                    // at the walls: the nose stays on the player throughout.
                    // (Its clock is advanced by the hover bob above.)
                    if gap > 84.0 {
                        let speed = walk_speed(gap, 72.0, 26.0);
                        enemy.rect.x = (enemy.rect.x + enemy.dir * speed * dt)
                            .clamp(18.0, WORLD_W - enemy.rect.w - 18.0);
                    }
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        let bx = enemy.rect.x + enemy.rect.w / 2.0;
                        let by = enemy.rect.y + enemy.rect.h * 0.6;
                        let (dx, dy) = (pcx - bx, pcy - by);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        spawns.push((bx, by, dx / len * 225.0, dy / len * 225.0));
                        enemy.fire_timer = 2.4;
                    }
                }
                EnemyKind::Cleaner => {
                    // Ground brawler: a steady walk into reach.  It used to
                    // sprint at 150 px/s from across the room and drop to 58
                    // the instant it arrived, which read as a stutter.
                    enemy.phase += dt;
                    if gap > 20.0 {
                        let speed = walk_speed(gap, 104.0, 26.0);
                        enemy.rect.x = (enemy.rect.x + enemy.dir * speed * dt)
                            .clamp(6.0, WORLD_W - enemy.rect.w - 6.0);
                    }
                }
                EnemyKind::Orb => {
                    // Rolls forward at a plod and spits a slow heavy shot.
                    enemy.phase += dt;
                    let cx = enemy.rect.x + enemy.rect.w / 2.0;
                    if gap > 22.0 {
                        let speed = walk_speed(gap, 76.0, 20.0);
                        enemy.rect.x = (enemy.rect.x + enemy.dir * speed * dt)
                            .clamp(10.0, WORLD_W - enemy.rect.w - 10.0);
                    }
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        let by = enemy.rect.y + enemy.rect.h * 0.45;
                        let (dx, dy) = (pcx - cx, pcy - by);
                        let len = (dx * dx + dy * dy).sqrt().max(1.0);
                        spawns.push((cx, by, dx / len * 152.0, dy / len * 152.0));
                        enemy.fire_timer = 2.9;
                    }
                }
                EnemyKind::Mage => {
                    // Caster: keeps a gap and fires a three-way fan.  It backs
                    // off facing the hero, so retreat never looks like fleeing.
                    // (Clock advanced by the hover bob.)
                    let cx = enemy.rect.x + enemy.rect.w / 2.0;
                    let step = if gap < 140.0 {
                        -enemy.dir * 30.0
                    } else if gap > 240.0 {
                        enemy.dir * walk_speed(gap, 84.0, 30.0)
                    } else {
                        0.0
                    };
                    enemy.rect.x = (enemy.rect.x + step * dt)
                        .clamp(14.0, WORLD_W - enemy.rect.w - 14.0);
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        let by = enemy.rect.y + enemy.rect.h * 0.5;
                        let base = (pcy - by).atan2(pcx - cx);
                        for k in -1..=1 {
                            let a = base + k as f32 * 0.26;
                            spawns.push((cx, by, a.cos() * 170.0, a.sin() * 170.0));
                        }
                        enemy.fire_timer = 3.6;
                    }
                }
                EnemyKind::Cloud => {
                    // Drifts overhead and drops paired lightning bolts.
                    // (Clock advanced by the hover bob.)
                    let cx = enemy.rect.x + enemy.rect.w / 2.0;
                    if gap > 70.0 {
                        let speed = walk_speed(gap, 78.0, 24.0);
                        enemy.rect.x = (enemy.rect.x + enemy.dir * speed * dt)
                            .clamp(14.0, WORLD_W - enemy.rect.w - 14.0);
                    }
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        let by = enemy.rect.y + enemy.rect.h;
                        for k in [-1.0f32, 1.0] {
                            spawns.push((cx, by, k * 46.0, 380.0));
                        }
                        enemy.fire_timer = 2.7;
                    }
                }
                EnemyKind::Maw => {
                    // Crawler: walks in, then releases a five-shot spray.
                    enemy.phase += dt;
                    let cx = enemy.rect.x + enemy.rect.w / 2.0;
                    if gap > 26.0 {
                        let speed = walk_speed(gap, 96.0, 28.0);
                        enemy.rect.x = (enemy.rect.x + enemy.dir * speed * dt)
                            .clamp(6.0, WORLD_W - enemy.rect.w - 6.0);
                    }
                    enemy.fire_timer -= dt;
                    if enemy.fire_timer <= 0.0 {
                        let by = enemy.rect.y + enemy.rect.h * 0.4;
                        let base = (pcy - by).atan2(pcx - cx);
                        for k in -2..=2 {
                            let a = base + k as f32 * 0.18;
                            spawns.push((cx, by, a.cos() * 188.0, a.sin() * 188.0));
                        }
                        enemy.fire_timer = 3.4;
                    }
                }
            }
        }

        for (x, y, fx) in puffs {
            self.fx_burst(fx, x, y, 1);
        }
        for fallen in burned {
            self.resolve_kill(&fallen);
        }
        for (x, y, vx, vy) in spawns {
            self.spawn_bullet(x, y, vx, vy, false, 1, ENEMY_STYLE, 0);
        }
        // Boss summons enter through the normal wave entrance, so they fade in
        // and cannot hit the player on the frame they appear.
        for (kind, x) in summons {
            let floor = if kind.is_flying() { 318.0 } else { FLOOR_Y };
            let mut enemy = Enemy::new(kind, x, floor, self.room_theme());
            enemy.phase = self.next_rand() * 8.0;
            enemy.fire_timer = 0.9;
            enemy.spawn_fx = SPAWN_TIME;
            self.enemies.push(enemy);
        }
        // The roar lands here: the screen it clears, the noise it makes, and
        // the one line that tells the player the fight changed gear.
        for (x, y) in breaks {
            for bullet in self.bullets.iter_mut() {
                if bullet.active && !bullet.friendly {
                    bullet.active = false;
                }
            }
            self.shake = self.shake.max(7.0);
            self.fx_burst(Fx::Warp, x, y, 24);
            // 守门战要报章节里的名字，而不是剪影的代号。
            self.toast = format!("{} · 二阶段", self.boss_title());
            self.toast_timer = 1.8;
        }
        // Corpses leave once their death pose finishes.
        self.enemies.retain(|enemy| enemy.hp > 0 || enemy.death_t > 0.0);
    }

    fn update_bullets(&mut self, dt: f32) {
        let player_rect = self.player.rect;
        let invulnerable = self.player.invuln > 0.0;
        let mut hits: Vec<(usize, i32, Element, u8)> = Vec::new();
        // 弧光 seeds: where the arc starts, what it carries, what it came from.
        let mut arcs: Vec<(f32, f32, i32, usize)> = Vec::new();
        // (被打碎冰壳的那具, 溅出去的伤害)：等整轮命中处理完再找周围的身体。
        let mut splashes: Vec<(usize, i32)> = Vec::new();
        let mut bursts: Vec<(f32, f32, usize, Fx)> = Vec::new();
        let mut killed: Vec<Enemy> = Vec::new();
        let mut conduction: Vec<(f32, f32)> = Vec::new();
        let mut player_hit = false;
        // Pets stand between the hero and incoming fire.  Positions are read
        // once here because the loop below borrows `bullets` mutably.
        let pet_guards: Vec<(f32, f32, f32)> = if self.pets.is_empty() {
            Vec::new()
        } else {
            let (px, py) = (
                self.player.rect.x + self.player.rect.w * 0.5,
                self.player.rect.y + self.player.rect.h * 0.5,
            );
            self.pets
                .iter()
                .map(|pet| {
                    let r = pet.follow_rect(px, py, self.player.facing, self.time);
                    let hit_r = if pet.kind == crate::pets::PetKind::Bulwark {
                        crate::pets::Pet::aura(pet.kind, pet.level)
                    } else {
                        9.0
                    };
                    (r.x + r.w * 0.5, r.y + r.h * 0.5, hit_r)
                })
                .collect()
        };
        let mut pet_damage: Vec<i32> = vec![0; pet_guards.len()];
        // Two build milestones read once per frame instead of once per bullet.
        let pierce_wide = self.family_tier(BoonFamily::Pierce) >= 2;
        let knock = self.family_tier(BoonFamily::Power) >= 2;
        let hero_x = player_rect.x + player_rect.w * 0.5;
        let wet_street = self.room_index % 7 == 0;
        let electric = matches!(
            self.gun.kind,
            WeaponKind::Storm
                | WeaponKind::Buzz
                | WeaponKind::Arc
                | WeaponKind::Bead
                | WeaponKind::Coil
                | WeaponKind::Ray
        );

        // Player shots get a light aim assist: the bodies are copied out once
        // per frame, because the bullet loop below borrows the pool mutably.
        let aim_targets: Vec<(f32, f32)> = self
            .enemies
            .iter()
            .filter(|enemy| enemy.hp > 0)
            .map(|enemy| {
                (
                    enemy.rect.x + enemy.rect.w * 0.5,
                    enemy.rect.y + enemy.rect.h * 0.5,
                )
            })
            .collect();

        for bullet in &mut self.bullets {
            if !bullet.active {
                continue;
            }
            if bullet.friendly {
                bend_toward(bullet, &aim_targets, dt);
            }
            bullet.x += bullet.vx * dt;
            bullet.y += bullet.vy * dt;
            bullet.life -= dt;
            if bullet.life <= 0.0
                || bullet.x < -8.0
                || bullet.x > WORLD_W + 8.0
                || bullet.y < -8.0
                || bullet.y > SCREEN_H as f32 + 8.0
            {
                bullet.active = false;
                continue;
            }
            // 贯穿弹道: a pierce-tier shot swallows a wider slice of the body it
            // crosses.  Only the player's shots grow — the same rect is what
            // tests an enemy round against the hero.
            let half = if bullet.friendly && pierce_wide { 4.5 } else { 3.0 };
            let br = Rect::new(bullet.x - half, bullet.y - half, half * 2.0, half * 2.0);
            if bullet.friendly {
                // Pierce: a shot spends one body per hit and keeps flying with
                // whatever budget is left, so a long rifle can line up a row.
                let mut left = bullet.pierce as i32 + 1;
                let mut struck = 0u8;
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if left == 0 {
                        break;
                    }
                    if enemy.hp <= 0 || !br.overlaps(enemy.rect) {
                        continue;
                    }
                    // 抗性 is read per body, not per gun: the same round
                    // hits this floor's machines differently than the last.
                    let scaled = (bullet.damage as f32
                        * enemy.affinity().damage(bullet.element))
                    .round() as i32;
                    hits.push((index, scaled.max(1), bullet.element, bullet.potency));
                    bursts.push((bullet.x, bullet.y, 4, Fx::Fracture));
                    if wet_street && electric {
                        conduction.push((bullet.x, bullet.y));
                    }
                    left -= 1;
                    struck += 1;
                    // Slide the shot to the far side of the body it just hit,
                    // so the same enemy cannot be hit twice on consecutive
                    // frames while the shot is still crossing it.
                    if bullet.vx.abs() >= bullet.vy.abs() {
                        bullet.x = if bullet.vx > 0.0 {
                            enemy.rect.x + enemy.rect.w + 2.0
                        } else {
                            enemy.rect.x - 2.0
                        };
                    } else {
                        bullet.y = if bullet.vy > 0.0 {
                            enemy.rect.y + enemy.rect.h + 2.0
                        } else {
                            enemy.rect.y - 2.0
                        };
                    }
                }
                if struck > 0 {
                    bullet.pierce = bullet.pierce.saturating_sub(struck);
                    if left == 0 {
                        bullet.active = false;
                    }
                }
            } else if !bullet.friendly {
                // A shot can be eaten by a companion before it reaches the
                // hero.  Bulwark's wider body makes this a deliberate build
                // choice, not a random rewrite of the hit.
                let mut blocked = None;
                for (k, &(cx, cy, hit_r)) in pet_guards.iter().enumerate() {
                    if (bullet.x - cx).powi(2) + (bullet.y - cy).powi(2) < hit_r * hit_r {
                        blocked = Some(k);
                        break;
                    }
                }
                if let Some(k) = blocked {
                    bullet.active = false;
                    pet_damage[k] += 1;
                    bursts.push((bullet.x, bullet.y, 6, Fx::Fracture));
                } else if br.overlaps(player_rect) && !invulnerable {
                    bullet.active = false;
                    player_hit = true;
                }
            }
        }

        // Pet damage lands after the bullet loop releases its borrow.  A
        // companion dying mid-volley still soaks that volley, then leaves.
        for (k, damage) in pet_damage.iter().enumerate() {
            if *damage > 0 && k < self.pets.len() {
                self.pets[k].hp -= *damage;
                if self.pets[k].hp <= 0 {
                    let (cx, cy, label) = {
                        let pet = &self.pets[k];
                        let r = pet.follow_rect(
                            player_rect.x + player_rect.w * 0.5,
                            player_rect.y + player_rect.h * 0.5,
                            self.player.facing,
                            self.time,
                        );
                        (r.x + r.w * 0.5, r.y + r.h * 0.5, pet.kind.label())
                    };
                    self.fx_burst(Fx::Glitch, cx, cy, 14);
                    self.toast = format!("{} 阵亡", label);
                    self.toast_timer = 2.0;
                }
            }
        }

        // 共鸣 branch: read once, outside the borrow of `enemies`.
        let burn_boost = 1.0 + self.bonus.burn;
        let chill_boost = 1.0 + self.bonus.chill;
        for (index, damage, element, potency) in hits {
            let enemy = &mut self.enemies[index];
            if enemy.hp <= 0 {
                continue;
            }
            let affinity = enemy.affinity();
            // 元素反应在伤害落地前读一次状态：冻住的身体是脆的，烧着的身体
            // 怕电。反应只改这一下的倍率，状态照常往上叠。
            let (reaction, mult) = crate::elements::react(
                element,
                enemy.status.frozen(),
                enemy.status.burn_t > 0.0,
            );
            let dealt = ((damage as f32) * mult).round() as i32;
            enemy.take_hit(dealt.max(1));
            enemy.hit_flash = 0.08;
            crate::audio::play(if enemy.is_boss() || enemy.elite {
                Sfx::HitArmor
            } else {
                Sfx::Hit
            });
            if reaction != crate::elements::Reaction::None {
                let ex = enemy.rect.x + enemy.rect.w * 0.5;
                let ey = enemy.rect.y + enemy.rect.h * 0.5;
                if reaction.thaws() {
                    enemy.status.thaw();
                    splashes.push((index, ((dealt as f32) * reaction.splash()).round() as i32));
                }
                let (count, fx, sound) = match reaction {
                    crate::elements::Reaction::Shatter => (10, Fx::Hail, Sfx::Shatter),
                    crate::elements::Reaction::Steam => (16, Fx::Ash, Sfx::Steam),
                    _ => (8, Fx::Scorch, Sfx::Arc),
                };
                crate::audio::play(sound);
                bursts.push((ex, ey, count, fx));
            }
            // 元素装药 lands after the damage: a body that dies to the shot
            // never animates a status it did not live to feel.
            if !element.is_none() && enemy.hp > 0 {
                let scale = affinity.status_scale(element);
                let ex = enemy.rect.x + enemy.rect.w * 0.5;
                let ey = enemy.rect.y + enemy.rect.h * 0.5;
                if enemy.status.apply_scaled(
                    element,
                    damage,
                    potency,
                    scale,
                    enemy.is_boss(),
                    burn_boost,
                    chill_boost,
                ) {
                    bursts.push((ex, ey, 12, Fx::Hail));
                    crate::audio::play(Sfx::Freeze);
                }
                if element == Element::Thermal {
                    bursts.push((ex, ey, 3, Fx::Scorch));
                    crate::audio::play(Sfx::Burn);
                }
                if element == Element::Shock {
                    // The trigger is pushed back before the arc jumps, so a
                    // shocked body visibly holds its fire for a beat.
                    enemy.fire_timer = enemy.fire_timer.max(0.5 * scale);
                    crate::audio::play(Sfx::Arc);
                    if !affinity.grounded(element) {
                        arcs.push((ex, ey, damage, index));
                    }
                }
            }
            // 震爆弹头: hits make room.  Bosses hold their ground, and elites
            // only give half, so the perk never turns a boss into a punching
            // bag the player can walk away from.
            if knock && !enemy.is_boss() {
                let push = if enemy.elite { 13.0 } else { 26.0 };
                let dir = if enemy.rect.x + enemy.rect.w * 0.5 >= hero_x {
                    1.0
                } else {
                    -1.0
                };
                enemy.rect.x =
                    (enemy.rect.x + dir * push).clamp(6.0, WORLD_W - enemy.rect.w - 6.0);
            }
            if enemy.hp <= 0 {
                if enemy.is_boss() {
                    enemy.death_t = BOSS_DEATH_TIME;
                }
                // The body travels on to `resolve_kill`, which needs its kind
                // and affix to know what to leave behind.
                killed.push(enemy.clone());
            }
        }

        // 弧光: one arc per shocked body, to the two nearest neighbours.  The
        // body that took the shot is skipped and a warded neighbour grounds
        // the arc, which is the one reason the card's 被抗 tag matters.
        // 碎冰与蒸汽：碎屑打到冰壳周围的身体上。半径比弧光短，所以这是
        // "先打成堆、再冻住"的奖励，而不是又一条清屏线。
        for (source, amount) in splashes {
            if amount <= 0 {
                continue;
            }
            let (sx, sy) = {
                let body = &self.enemies[source];
                (
                    body.rect.x + body.rect.w * 0.5,
                    body.rect.y + body.rect.h * 0.5,
                )
            };
            for (i, other) in self.enemies.iter_mut().enumerate() {
                if i == source || other.hp <= 0 {
                    continue;
                }
                let ox = other.rect.x + other.rect.w * 0.5;
                let oy = other.rect.y + other.rect.h * 0.5;
                if (ox - sx).powi(2) + (oy - sy).powi(2) > (CHAIN_RADIUS * 0.6).powi(2) {
                    continue;
                }
                let scaled =
                    (amount as f32 * other.affinity().damage(Element::None)).round() as i32;
                other.take_hit(scaled.max(1));
                other.hit_flash = 0.08;
                bursts.push((ox, oy, 4, Fx::Hail));
            }
        }

        for (x, y, damage, source) in arcs {
            let mut near: Vec<(usize, f32)> = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(index, enemy)| *index != source && enemy.hp > 0)
                .filter_map(|(index, enemy)| {
                    let ex = enemy.rect.x + enemy.rect.w * 0.5;
                    let ey = enemy.rect.y + enemy.rect.h * 0.5;
                    let d = (ex - x).hypot(ey - y);
                    if d < CHAIN_RADIUS {
                        Some((index, d))
                    } else {
                        None
                    }
                })
                .collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1));
            let chain_targets = CHAIN_TARGETS + self.bonus.chain.max(0) as usize;
            for (index, _) in near.into_iter().take(chain_targets) {
                let target = &mut self.enemies[index];
                if target.hp <= 0 || target.affinity().grounded(Element::Shock) {
                    continue;
                }
                let carried = (damage as f32
                    * CHAIN_SHARE
                    * target.affinity().damage(Element::Shock))
                .round() as i32;
                target.take_hit(carried.max(1));
                target.hit_flash = 0.08;
                target.status.apply(Element::Shock, carried, 0, 0.6, target.is_boss());
                let tx = target.rect.x + target.rect.w * 0.5;
                let ty = target.rect.y + target.rect.h * 0.5;
                bursts.push((tx, ty, 6, Fx::Chain));
                if target.hp <= 0 {
                    if target.is_boss() {
                        target.death_t = BOSS_DEATH_TIME;
                    }
                    killed.push(target.clone());
                }
            }
        }

        for (x, y, count, fx) in bursts {
            self.fx_burst(fx, x, y, count);
        }
        // 霓虹雨轻联动：电属性打在湿地面上会沿水膜短路，炸出一段紫电链。
        for (x, y) in conduction {
            self.fx_burst(Fx::Chain, x, y, 6);
        }
        for fallen in killed {
            self.resolve_kill(&fallen);
        }

        if player_hit {
            self.damage_player(1);
        }
    }

    /// Loot is deliberately tiny and quiet: a 22 px box, a soft halo and a
    /// one-line toast.  Nothing here changes the weapon, so the floor never
    /// competes with the gun pickups.
    fn update_drops(&mut self, dt: f32) {
        let mut taken: Vec<(DropKind, f32, f32)> = Vec::new();
        let (px, py) = (
            self.player.rect.x + self.player.rect.w / 2.0,
            self.player.rect.y + self.player.rect.h / 2.0,
        );
        // 拾荒蛾 stretches the arm's reach; a magnet build stacks with it.
        let magnet_range = MAGNET_RANGE + self.pet_magnet_range();
        for drop in &mut self.drops {
            if !drop.active {
                continue;
            }
            drop.phase += dt * 2.6;
            // A short magnet: loot within arm's reach slides over instead of
            // demanding a pixel-perfect step.
            let dcx = drop.rect.x + drop.rect.w / 2.0;
            let dcy = drop.rect.y + drop.rect.h / 2.0;
            let (dx, dy) = (px - dcx, py - dcy);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < magnet_range && dist > 1.0 {
                let pull = MAGNET_SPEED * dt * (1.0 - dist / magnet_range).max(0.35);
                drop.rect.x += dx / dist * pull;
                drop.rect.y += dy / dist * pull;
            }
            if !self.player.rect.overlaps(drop.rect) {
                continue;
            }
            drop.active = false;
            taken.push((
                drop.kind,
                drop.rect.x + drop.rect.w / 2.0,
                drop.rect.y + drop.rect.h / 2.0,
            ));
        }
        for (kind, x, y) in taken {
            self.apply_drop(kind, x, y);
        }
    }

    fn apply_drop(&mut self, kind: DropKind, x: f32, y: f32) {
        crate::audio::play(if kind == DropKind::Shard {
            Sfx::Coin
        } else {
            Sfx::Pickup
        });
        match kind {
            DropKind::Pad => {
                self.player.skill_cd = 0.0;
                self.player.dash_cd = 0.0;
            }
            DropKind::Shard => self.echoes_gained += 3,
            DropKind::Card => self.player.damage += 1,
            DropKind::Medkit => {
                self.player.hp = (self.player.hp + 2).min(self.player.max_hp);
            }
            DropKind::Cell => self.player.shield += 2,
            DropKind::Meltdown => {
                // Room-wide shock: every live monster takes two, so a lucky
                // disc can carve a hole in a 16-strong wave.
                for enemy in &mut self.enemies {
                    if enemy.hp > 0 {
                        enemy.take_hit(2);
                        enemy.hit_flash = 0.12;
                    }
                }
                self.fx_burst(Fx::RiftLine, x, y, 30);
                self.shake = self.shake.max(7.0);
            }
            DropKind::Egg => {
                // The kind is rolled now and stored on the egg, so the hatch
                // card can name what is inside without depending on luck then.
                let pet = crate::pets::PetKind::ALL
                    [(self.next_rand() * crate::pets::PetKind::COUNT as f32) as usize
                        % crate::pets::PetKind::COUNT];
                self.eggs.push(crate::pets::Egg::new(pet));
            }
        }
        self.toast = format!("拾取：{}", kind.label());
        self.toast_timer = 1.6;
        self.fx_burst(Fx::PickupLine, x, y, 10);
    }

    /// Scatter loot on a kill.  Cap the live count so a 16-monster wave cannot
    /// carpet the floor; elites always leave something worth crossing the room
    /// for.
    fn roll_drop(&mut self, x: f32, y: f32, elite: bool) {
        let live = self.drops.iter().filter(|d| d.active).count();
        if live >= MAX_DROPS {
            return;
        }
        let luck = self.hero_spec().luck;
        let chance = if elite { 1.0 } else { DROP_CHANCE * luck };
        if self.next_rand() > chance {
            return;
        }
        let pick = if elite {
            // Elites hand out the two run-defining drops, cards most often and
            // an egg one time in five.
            let roll = self.next_rand();
            ELITE_DROPS[if roll < 0.48 {
                0
            } else if roll < 0.8 {
                1
            } else {
                2
            }]
        } else if self.eggs.len() < crate::pets::MAX_EGGS
            && self.next_rand() < EGG_DROP_CHANCE * luck
        {
            // A rare egg from trash, so a run that dodges every elite still
            // gets to meet the hatch loop.
            DropKind::Egg
        } else {
            NORMAL_DROPS[(self.next_rand() * NORMAL_DROPS.len() as f32) as usize
                % NORMAL_DROPS.len()]
        };
        let dx = (x - 13.0).clamp(8.0, WORLD_W - 32.0);
        // Loot falls to the first surface under the corpse instead of hanging
        // in mid-air where a flyer died.
        let dy = self.landing_y(dx, y);
        self.drops.push(Drop::new(pick, dx, dy));
    }

    /// A fallen body may leave a gun behind.  The gun is drawn from this
    /// room's own pool, lands on the first surface under the corpse, and is
    /// capped so a long fight cannot carpet the floor with pickups.
    fn roll_weapon_drop(&mut self, x: f32, y: f32, elite: bool) {
        let live = self.pickups.iter().filter(|pickup| pickup.active).count();
        if live >= MAX_PICKUPS || self.gun_pool.is_empty() {
            return;
        }
        let luck = self.hero_spec().luck;
        let chance = if elite { 1.0 } else { GUN_DROP_CHANCE * luck };
        if self.next_rand() > chance {
            return;
        }
        let len = self.gun_pool.len();
        let pick = (self.next_rand() * len as f32) as usize % len;
        let kind = self.gun_pool[pick];
        let dx = (x - 15.0).clamp(8.0, WORLD_W - 38.0);
        let dy = self.landing_y(dx, y);
        // The body only picks the model; the rarity and the affixes are rolled
        // from the floor's table.  An elite never leaves a bare 制式 gun, so the
        // hardest body in the room is always worth walking over to.
        let seed = (self.next_rand() * 1_000_000.0) as u32;
        let least = if elite { Rarity::Tuned } else { Rarity::Stock };
        let roll = Roll::generate_at_least(kind, self.node_index, luck, seed, least);
        self.pickups.push(Pickup::new(roll, dx, dy));
    }

    /// Top-most surface below `y` at column `x`, minus the drop's height.
    fn landing_y(&self, x: f32, y: f32) -> f32 {
        let mut floor = FLOOR_Y;
        for platform in &self.platforms {
            let under = platform.rect.y > y - 4.0;
            let overlaps = x + 14.0 >= platform.rect.x && x + 12.0 <= platform.rect.x + platform.rect.w;
            if under && overlaps && platform.rect.y < floor {
                floor = platform.rect.y;
            }
        }
        (floor - 26.0).clamp(48.0, FLOOR_Y - 26.0)
    }

    /// Guns are lifted by a press, the same way the exit is used.  Walking over
    /// one used to swap the weapon by accident, which is the one decision in a
    /// run that should never be made for you.
    fn update_pickups(&mut self, dt: f32, take: bool) {
        for pickup in &mut self.pickups {
            if pickup.active {
                pickup.phase += dt * 3.0;
                pickup.life -= dt;
                if pickup.life <= 0.0 {
                    pickup.active = false;
                }
            }
        }
        self.near_pickup = None;

        let body = self.player.rect;
        let body_c = body.x + body.w * 0.5;
        let mut best: Option<(usize, f32)> = None;
        for (index, pickup) in self.pickups.iter().enumerate() {
            if !pickup.active {
                continue;
            }
            // Reach is a little wider than the icon: the hero has to be on top
            // of the gun, but not pixel-perfect on it.
            let zone = Rect::new(
                pickup.rect.x - 16.0,
                pickup.rect.y - 14.0,
                pickup.rect.w + 32.0,
                pickup.rect.h + 22.0,
            );
            if !body.overlaps(zone) {
                continue;
            }
            let dx = (pickup.rect.x + pickup.rect.w * 0.5 - body_c).abs();
            if best.map_or(true, |(_, near)| dx < near) {
                best = Some((index, dx));
            }
        }

        let Some((index, _)) = best else {
            return;
        };
        self.near_pickup = Some(index);
        if !take {
            return;
        }

        let pickup = &mut self.pickups[index];
        pickup.active = false;
        let roll = pickup.roll;
        let x = pickup.rect.x + 9.0;
        let y = pickup.rect.y + 9.0;
        self.near_pickup = None;
        self.gun = roll;
        self.run_swaps += 1;
        self.sync_lamps();
        // The toast names the gun and its first affix: the HUD only has room
        // for the name, so this is the one moment the modification is spelled
        // out before the fight swallows it.
        self.toast = match roll.affix(0) {
            Some(affix) => format!("武器：{} · {}", roll.name(), affix.kind.detail(affix.value)),
            None => format!("武器：{}", roll.name()),
        };
        self.toast_timer = 2.5;
        self.fx_burst(Fx::PickupLine, x, y, 18);
    }

    fn damage_player(&mut self, amount: i32) {
        if self.scene != Scene::Combat || self.player.invuln > 0.0 {
            return;
        }
        // 幽灵潜行: nothing lands on someone the room cannot see.
        if self.cloak_t > 0.0 {
            return;
        }
        let spec = self.hero_spec();
        // 义体重甲 shaves a point off every hit, shield chip included.  The
        // floor of one keeps a wall of 1-damage shots from being free.
        let amount = (amount - spec.armor).max(1);
        let had_shield = self.player.shield;
        let mut phantom = false;
        if self.player.shield > 0 {
            self.player.shield = (self.player.shield - amount).max(0);
            self.shake = self.shake.max(6.0);
        } else {
            self.player.hp -= amount;
            crate::audio::play(Sfx::Hurt);
            self.no_hit = false;
            self.trial_hit_taken = true;
            self.shake = self.shake.max(9.0);
            // 数字虚化: the one death that does not count.  It leaves the hero on
            // a single cell with a long window to get out.
            if self.player.hp <= 0 && spec.id == HERO_GHOST && !self.phantom_used {
                self.phantom_used = true;
                phantom = true;
                self.player.hp = 1;
                let cx = self.player.rect.x + self.player.rect.w / 2.0;
                let cy = self.player.rect.y + self.player.rect.h / 2.0;
                for bullet in self.bullets.iter_mut() {
                    if !bullet.active || bullet.friendly {
                        continue;
                    }
                    let dx = bullet.x - cx;
                    let dy = bullet.y - cy;
                    if dx * dx + dy * dy < 190.0 * 190.0 {
                        bullet.active = false;
                    }
                }
                self.toast = "数字虚化 · 这一下没有落地".into();
                self.toast_timer = 2.6;
                self.fx_burst(Fx::Glitch, cx, cy, 26);
            }
        }
        // 应激立场: the moment the last cell goes, the burst throws the incoming
        // fire away.  It only fires on a break, never on a hit that lands on
        // bare health, so the tier reads as "shield did its job".
        if had_shield > 0 && self.player.shield == 0 && self.family_tier(BoonFamily::Aegis) >= 1 {
            let cx = self.player.rect.x + self.player.rect.w / 2.0;
            let cy = self.player.rect.y + self.player.rect.h / 2.0;
            let mut cleared = 0;
            for bullet in self.bullets.iter_mut() {
                if !bullet.active || bullet.friendly {
                    continue;
                }
                let dx = bullet.x - cx;
                let dy = bullet.y - cy;
                if dx * dx + dy * dy < 160.0 * 160.0 {
                    bullet.active = false;
                    cleared += 1;
                }
            }
            if cleared > 0 {
                self.fx_burst(Fx::Chain, cx, cy, 18);
            }
        }
        // A little more breathing room after a hit: on a 640 px screen with a
        // pack crowding in, 0.75 s could expire while the hero was still inside
        // the same three bodies.
        self.player.invuln = if phantom { 2.2 } else { 0.95 };
        self.player.hurt_time = HURT_ANIM;
        self.player.vx = -self.player.facing * 120.0;
        self.player.vy = -140.0;
        self.fx_burst(
            Fx::Glitch,
            self.player.rect.x + self.player.rect.w / 2.0,
            self.player.rect.y + self.player.rect.h * 0.5,
            10,
        );
        if self.player.hp <= 0 {
            self.finish_run(false);
        }
    }

    fn finish_run(&mut self, cleared: bool) {
        if self.scene == Scene::Settlement {
            return;
        }
        self.cleared = cleared;
        crate::audio::play(if cleared { Sfx::Clear } else { Sfx::Death });
        let raw = self.pending_echoes() + if cleared { 20 } else { 0 };
        self.echoes_gained = (raw as f32 * (1.0 + self.bonus.echo)).round() as u32;
        self.save.echoes += self.echoes_gained;
        self.save.runs += 1;
        self.save.best_room = self.save.best_room.max(self.rooms_cleared as u32);
        self.sync_lamps();
        self.scene = Scene::Settlement;
        self.save_dirty = true;
        self.fx_burst(
            if cleared { Fx::Victory } else { Fx::UiGlitch },
            320.0,
            240.0,
            if cleared { 40 } else { 14 },
        );
    }

    /// Echoes earned so far, following the same formula the settlement screen
    /// pays out, so the HUD number never contradicts the final total.
    pub fn pending_echoes(&self) -> u32 {
        self.kills * 3
            + self.rooms_cleared as u32 * 5
            + self.bonus_echoes
            + if self.no_hit { 8 } else { 0 }
    }

    /// End-of-run grade.  Kills and rooms set the baseline; a clean run and a
    /// long kill chain push it up a letter.
    pub fn rank(&self) -> &'static str {
        let score = self.kills * 2
            + self.rooms_cleared as u32 * 30
            + self.best_combo * 3
            + if self.no_hit { 40 } else { 0 };
        // Bands are scaled for a full six-room clear: a run that reaches
        // every room and never takes a hit is an A, and only a high kill
        // count on top of that pushes it to an S.
        match score {
            421.. => "S",
            257..=420 => "A",
            140..=256 => "B",
            _ => "C",
        }
    }

    /// A plain round: hostile fire, elite bursts and every call site that has
    /// no load to carry.  Kept as its own name so those sites never have to
    /// spell out `Element::None, 0`.
    fn spawn_bullet(
        &mut self,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        friendly: bool,
        damage: i32,
        style: u8,
        pierce: u8,
    ) {
        self.spawn_loaded_bullet(
            x,
            y,
            vx,
            vy,
            friendly,
            damage,
            style,
            pierce,
            Element::None,
            0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_loaded_bullet(
        &mut self,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        friendly: bool,
        damage: i32,
        style: u8,
        pierce: u8,
        element: Element,
        potency: u8,
    ) {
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
                style,
                pierce,
                element,
                potency,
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
                style,
                pierce,
                element,
                potency,
            });
        }
    }

    /// A single low, backward puff kicked up by a footstep.  The weather field
    /// picks the material: rain splashes, acid bubbles, ash puffs, data dust.
    fn kick_dust(&mut self, x: f32, y: f32, dir: f32) {
        self.weather
            .footfall(self.room_index, x, y, dir, &mut self.particles);
    }

    fn update_particles(&mut self, dt: f32) {
        self.particles.update(dt, &self.platforms);
        self.fx_tick = (self.fx_tick - dt).max(0.0);

        let in_room = !matches!(
            self.scene,
            Scene::Station | Scene::Settlement | Scene::Boot | Scene::Title
        );
        if in_room && self.save.weather {
            let player_rect = self.player.rect;
            let camera_x = self.camera_x;
            self.weather
                .update(dt, self.room_index, &player_rect, camera_x, &mut self.particles);
        }

        if self.fx_tick <= 0.0 {
            if self.scene == Scene::Station {
                // Slow vertical drift behind the identity card and station
                // panel.  It is clipped to the panel so the text stays clean.
                let x = 30.0 + self.particles.rand() * 470.0;
                let y = 110.0 + self.particles.rand() * 250.0;
                self.particles.spawn_spec(Fx::SelectFlow, x, y, 1.0);
                self.fx_tick = 0.12;
            } else if self.weather.flash > 0.4 {
                // Lightning / failing-tube flash flickers the corner HUD.
                self.fx_burst(Fx::HudCurrent, 552.0, 116.0, 3);
                self.fx_tick = 0.12;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kill everything until the exit opens.  Up to eight waves, each behind a
    /// short beat, so the loop needs a wide guard.
    fn clear_to_the_exit(game: &mut Game) {
        let mut guard = 0;
        while !game.gate_open && guard < 900 {
            for enemy in &mut game.enemies {
                enemy.hp = 0;
            }
            game.update(1.0 / 30.0, InputState::default());
            guard += 1;
        }
        assert!(game.gate_open, "gate never opened after the last wave");
    }

    // ---- 宠物蛋 / 战斗宠物 ------------------------------------------------

    #[test]
    fn picking_up_an_egg_keeps_it_until_a_room_clears() {
        use crate::pets::{Egg, PetKind};
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.apply_drop(DropKind::Egg, 100.0, 320.0);
        assert_eq!(game.eggs.len(), 1);
        assert!(game.pets.is_empty(), " picking the egg alone must not hatch it");
        let inside = game.eggs[0].kind;
        assert!(PetKind::ALL.contains(&inside));

        // A failed roll keeps the egg and raises its odds; force a guaranteed
        // hatch by clearing with enough misses banked.
        game.eggs[0].misses = 9;
        let _ = Egg::hatch_chance(9);
        game.hatch_eggs();
        assert!(game.eggs.is_empty());
        assert_eq!(game.pets.len(), 1);
        assert_eq!(game.pets[0].kind, inside);
    }

    #[test]
    fn eggs_retry_on_a_failed_hatch_and_never_vanish() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.eggs.push(crate::pets::Egg::new(crate::pets::PetKind::Homing));
        // With rng 0 the first roll fails; the egg must stay and get likelier.
        for _ in 0..3 {
            game.hatch_eggs();
            if game.pets.is_empty() {
                assert_eq!(game.eggs.len(), 1, "a failed hatch must keep the egg");
            }
        }
    }

    #[test]
    fn kills_level_the_whole_pet_team() {
        use crate::pets::PetKind;
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.pets.push(crate::pets::Pet::new(PetKind::Homing, 0));
        game.pets.push(crate::pets::Pet::new(PetKind::Spark, 1));
        for _ in 0..10 {
            game.pet_gain_xp();
        }
        assert_eq!(game.pet_xp, 10);
        assert!(game.pets.iter().all(|pet| pet.level == 2));
        for _ in 0..20 {
            game.pet_gain_xp();
        }
        assert!(game.pets.iter().all(|pet| pet.level == 3 && pet.evolved()));
    }

    #[test]
    fn a_pet_eats_a_shot_before_it_reaches_the_hero() {
        use crate::pets::{Pet, PetKind};
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.scene = Scene::Combat;
        game.player.invuln = 0.0;
        game.pets.push(Pet::new(PetKind::Bulwark, 0));
        game.pets[0].hp = 9;
        let hp = game.player.hp;
        // Fire at the exact spot the companion occupies.
        let (px, py) = (
            game.player.rect.x + game.player.rect.w * 0.5,
            game.player.rect.y + game.player.rect.h * 0.5,
        );
        let r = game.pets[0].follow_rect(px, py, game.player.facing, game.time);
        let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
        game.spawn_bullet(cx, cy, 0.0, 0.0, false, 3, 0, 0);
        game.update_bullets(1.0 / 60.0);
        assert_eq!(game.player.hp, hp, "the companion took the hit");
        assert!(game.pets[0].hp < 9, "the companion lost health");
    }

    #[test]
    fn a_magnet_pet_widens_the_pickup_radius() {
        use crate::pets::{Pet, PetKind};
        let mut game = Game::new(SaveData::default());
        game.start_run();
        assert_eq!(game.pet_magnet_range(), 0.0);
        game.pets.push(Pet::new(PetKind::Magnet, 0));
        assert!(game.pet_magnet_range() > 0.0);
    }

    #[test]
    fn the_drop_table_can_pay_an_egg() {
        // The table must stay complete as new drops are added.
        for kind in DropKind::ALL {
            assert!(!kind.label().is_empty());
        }
        assert!(ELITE_DROPS.contains(&DropKind::Egg));
    }

    /// Walk the whole route, resolving rest stops the way a player would.
    /// `pick` is the card taken at every fork: 0 is the left card.
    /// 走完整局：清房、穿门、答完核心。房间图里没有"选路口"这一步，
    /// 门就是选择，所以这里只管按门走。
    fn walk_dungeon(game: &mut Game) {
        let mut guard = 0;
        while game.scene != Scene::Settlement && guard < 400 {
            match game.scene {
                Scene::Combat => {
                    clear_to_the_exit(game);
                    use_any_door(game);
                }
                Scene::Boon | Scene::Weapon => {
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            confirm: true,
                            interact: true,
                            ..InputState::default()
                        },
                    );
                }
                Scene::Shop | Scene::Event => {
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            fire: true,
                            ..InputState::default()
                        },
                    );
                }
                // 最后一道门后面是核心的问话：走通全程的测试按第一张答，
                // 也就是「封口」，这样普通的清关测试不必逐个写结局分支。
                Scene::Ending => {
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            confirm: true,
                            interact: true,
                            ..InputState::default()
                        },
                    );
                }
                Scene::Epilogue => {
                    // 结局页停留 0.6 秒才认确认键，免得最后一道门的 A
                    // 一路带过去把自己刚选的结局跳掉。
                    for _ in 0..45 {
                        game.update(1.0 / 60.0, InputState::default());
                    }
                    game.update(
                        1.0 / 60.0,
                        InputState {
                            confirm: true,
                            interact: true,
                            ..InputState::default()
                        },
                    );
                }
                _ => break,
            }
            guard += 1;
        }
    }

    /// 从当前房走出去：优先右门，其次左门，再上下竖井；首领房直接下楼。
    fn use_any_door(game: &mut Game) {
        use crate::dungeon::{DOOR_E, DOOR_N, DOOR_S, DOOR_W};
        if game.node_kind == NodeKind::Boss {
            game.player.rect.x = gate_rect().x + 4.0;
            game.player.rect.y = FLOOR_Y - game.player.rect.h;
            game.update(
                1.0 / 60.0,
                InputState {
                    confirm: true,
                    interact: true,
                    ..InputState::default()
                },
            );
            return;
        }
        // 朝首领房走：一层有分支，随便找一扇门会在岔路上打转。
        let pick = game
            .map
            .first_step(game.cell, game.map.boss)
            .or_else(|| {
                [DOOR_E, DOOR_W, DOOR_S, DOOR_N]
                    .into_iter()
                    .find(|door| game.map.step(game.cell, *door).is_some())
            });
        let Some(door) = pick else {
            return;
        };
        let mid = WORLD_W * 0.5 - 10.0;
        game.player.rect.x = match door {
            DOOR_E => gate_rect().x + 4.0,
            DOOR_W => 8.0,
            _ => mid,
        };
        game.player.rect.y = if door == DOOR_N {
            120.0
        } else {
            FLOOR_Y - game.player.rect.h
        };
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
    }


    #[test]
    fn the_map_board_is_what_starts_a_run() {
        let mut game = Game::new(SaveData::default());
        game.scene = Scene::Station;
        // The hub never starts a run on its own: confirm opens 地图, and only
        // the board's button actually walks through the rift.
        game.update(0.016, InputState { confirm: true, ..InputState::default() });
        assert_eq!(game.scene, Scene::Station);
        assert_eq!(game.panel, Panel::Map);
        game.update(0.016, InputState { confirm: true, ..InputState::default() });
        assert_eq!(game.scene, Scene::Combat);
        assert_eq!(game.enemies.len(), WAVE_SIZE);
        assert_eq!(game.wave, 1);
        assert!((MIN_WAVES..=MAX_WAVES).contains(&game.wave_total));
        assert_eq!(game.gun.kind, WeaponKind::Pulse);
        assert_eq!(game.gun.rarity, Rarity::Stock);
    }

    #[test]
    fn actors_are_scaled_to_sixty_percent() {
        let player = Player::default();
        assert!((player.rect.h - 104.0 * ACTOR_SCALE).abs() < 0.01);
        // Ground monsters stand on the floor line...
        let ground = Enemy::new(EnemyKind::Cleaner, 100.0, FLOOR_Y, 0);
        assert!((ground.rect.y + ground.rect.h - FLOOR_Y).abs() < 0.01);
        assert!(ground.float_lift == 0.0);
        // ...flyers hang a lift above it instead.
        let flyer = Enemy::new(EnemyKind::Drone, 100.0, FLOOR_Y, 0);
        assert!(flyer.float_lift > 0.0);
        assert!((flyer.rect.y + flyer.rect.h + flyer.float_lift - FLOOR_Y).abs() < 0.01);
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
            game.spawn_bullet(100.0, 100.0, 1.0, 0.0, true, 1, 0, 0);
        }
        assert!(game.bullets.len() <= MAX_BULLETS);
    }

    #[test]
    fn clearing_all_rooms_settles_run() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        walk_dungeon(&mut game);
        assert_eq!(game.scene, Scene::Settlement);
        assert!(game.cleared);
        assert_eq!(
            game.save.endings & ENDING_SEAL,
            ENDING_SEAL,
            "the core was answered but no ending was filed"
        );
        assert_eq!(
            game.save.archives.count_ones() as usize,
            NODE_COUNT,
            "a full clear should file every chapter"
        );
        assert!(
            game.rooms_cleared >= NODE_COUNT,
            "七层至少各清一间，实际 {}",
            game.rooms_cleared
        );
        assert!(game.echoes_gained >= 35);
        assert!(game.coins_earned > 0, "a cleared run must have paid coins");
    }


    #[test]
    fn the_hidden_answer_asks_for_the_whole_cabinet() {
        let mut game = Game::new(SaveData::default());
        // Sealing and taking are choices, so they are never locked.
        assert!(game.ending_available(0));
        assert!(game.ending_available(1));
        assert!(!game.ending_available(2), "the walker was open from the start");
        assert_eq!(game.ending_hint(2), "档案未集齐");

        // A full cabinet is not enough on its own: the walker wants the hero
        // who already knows how to disappear.
        game.save.archives = (1u32 << NODE_COUNT) - 1;
        game.hero = HERO_HUNTER;
        assert!(!game.ending_available(2));
        assert_eq!(game.ending_hint(2), "需要缄默走完终章");

        game.hero = HERO_GHOST;
        assert!(game.ending_available(2));
        assert_eq!(game.ending_hint(2), "");
    }

    #[test]
    fn choosing_an_ending_files_it_once() {
        let mut game = Game::new(SaveData::default());
        game.save.endings = ENDING_TAKE;
        game.choose_ending(0);
        assert_eq!(game.ending_taken, ENDING_SEAL);
        assert_eq!(game.scene, Scene::Epilogue);
        assert_eq!(game.save.endings, ENDING_TAKE | ENDING_SEAL);

        // Answering the same way twice is not a second payout.
        let before = game.save.endings;
        game.choose_ending(0);
        assert_eq!(game.save.endings, before);
    }

    #[test]
    fn a_locked_answer_cannot_be_taken() {
        let mut game = Game::new(SaveData::default());
        game.choose_ending(2);
        assert_eq!(game.ending_taken, 0, "the walker answered a shut door");
        assert_eq!(game.save.endings, 0);
        assert_ne!(game.scene, Scene::Epilogue);
    }

    #[test]
    fn leaving_a_floor_files_that_chapter() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        assert_eq!(game.save.archives, 0, "arriving filed the chapter early");
        let mut guard = 0;
        while game.node_index == 0 && guard < 60 {
            clear_to_the_exit(&mut game);
            use_any_door(&mut game);
            guard += 1;
        }
        assert!(
            game.save.archives & 1 != 0,
            "leaving chapter one did not file it"
        );
        assert_eq!(
            game.save.archives & !1,
            0,
            "chapters ahead were filed before they were walked"
        );
    }


    #[test]
    fn the_walker_leaves_a_cell_of_rift_energy() {
        let mut save = SaveData::default();
        let plain = Player::from_save(&save, 0).shield_cap;
        save.endings = ENDING_WALKER;
        let walker = Player::from_save(&save, 0).shield_cap;
        assert_eq!(walker, plain + 1);
    }

    #[test]
    fn every_event_face_sells_two_things() {
        for kind in EventKind::ALL {
            let offers = kind.offers();
            assert_eq!(offers.len(), EVENT_OFFERS, "{} lost an offer", kind.title());
            for offer in offers.iter() {
                assert!(!offer.label.is_empty());
                assert!(!offer.detail.is_empty());
                assert!(
                    !offer.gains.is_empty(),
                    "{} / {} pays nothing",
                    kind.title(),
                    offer.label
                );
            }
        }
        // The four faces must not share a title: the toast says which one it was.
        let mut titles: Vec<&str> = EventKind::ALL.iter().map(|kind| kind.title()).collect();
        titles.sort_unstable();
        titles.dedup();
        assert_eq!(titles.len(), EventKind::ALL.len());
    }

    #[test]
    fn an_event_price_never_empties_the_bar_it_draws_from() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.player.hp = 2;
        assert!(!game.can_pay(EventPrice::Hp(2)), "two health paid two health");
        assert!(game.can_pay(EventPrice::Hp(1)));
        game.player.max_hp = 2;
        assert!(!game.can_pay(EventPrice::MaxHp(2)));
        game.player.shield_cap = 1;
        assert!(!game.can_pay(EventPrice::ShieldCap(2)));
        game.coins = 34;
        assert!(!game.can_pay(EventPrice::Coins(35)));
        game.coins = 35;
        assert!(game.can_pay(EventPrice::Coins(35)));
        assert!(game.can_pay(EventPrice::Nothing));
    }

    #[test]
    fn taking_an_offer_pays_both_ways() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.scene = Scene::Event;
        game.event = EventKind::Agent;
        game.event_cursor = 0;
        game.coins = 40;
        let hp = game.player.hp;
        let max_hp = game.player.max_hp;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        // 分他一份补给: 30 coins for two points of ceiling, and the bar follows.
        assert_eq!(game.coins, 10);
        assert_eq!(game.player.max_hp, max_hp + 2);
        assert_eq!(game.player.hp, hp + 2);
        assert!(game.event_taken[0]);
        assert_eq!(game.scene, Scene::Event, "one purchase closed the room");

        // The same row cannot be bought twice.
        let coins = game.coins;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.coins, coins, "a spent offer charged again");
        assert_eq!(game.player.max_hp, max_hp + 2);
    }

    #[test]
    fn an_offer_you_cannot_afford_is_refused() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.scene = Scene::Event;
        game.event = EventKind::Agent;
        game.event_cursor = 0;
        game.coins = 5;
        let max_hp = game.player.max_hp;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.coins, 5);
        assert_eq!(game.player.max_hp, max_hp);
        assert!(!game.event_taken[0]);
    }

    #[test]
    fn leaving_the_event_opens_the_gate() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.scene = Scene::Event;
        game.event_cursor = EVENT_OFFERS;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Combat);
        assert!(game.gate_open);

        // B walks out of the room from anywhere, including from an offer row.
        game.scene = Scene::Event;
        game.event_cursor = 0;
        game.update(
            1.0 / 60.0,
            InputState {
                fire: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Combat);
    }

    #[test]
    fn an_event_room_opens_its_own_scene() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(3, NodeKind::Event);
        assert_eq!(game.scene, Scene::Event);
        assert_eq!(game.node_kind, NodeKind::Event);
        assert!(game.gate_open);
        // The shop must not be what an event room hands you any more: the two
        // rooms used to share one overlay, so this is the regression guard.
        assert!(
            game.shop.is_empty(),
            "the event room stocked a shop"
        );
    }

    #[test]
    fn the_altar_pays_two_boons_for_two_points_of_ceiling() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.scene = Scene::Event;
        game.event = EventKind::Altar;
        game.event_cursor = 0;
        let max_hp = game.player.max_hp;
        let before: u32 = game.boons.iter().sum();
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.player.max_hp, max_hp - 2);
        assert!(game.player.hp <= game.player.max_hp);
        let after: u32 = game.boons.iter().sum();
        assert_eq!(after, before + 2, "the altar paid out less than two boons");
    }

    #[test]
    fn the_merchant_trades_from_this_rooms_pool() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.scene = Scene::Event;
        game.event = EventKind::Merchant;
        game.event_cursor = 0;
        let hp = game.player.hp;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.player.hp, hp - 2, "the gun cost no blood");
        assert!(
            game.gun_pool.contains(&game.gun.kind),
            "the merchant handed out a gun from another room"
        );
    }


    #[test]
    fn a_floor_only_rolls_rooms_of_its_own_depth() {
        // 第 0 层是浅层，第 6 层是末层：暂停页上的「深处」读数与房间图
        // 必须说的是同一件事。
        let mut game = Game::new(SaveData::default());
        for run in 0..12u32 {
            game.rng = 0x9E37_79B9 ^ (run as u64).wrapping_mul(2_246_822_519);
            for floor in 0..NODE_COUNT {
                game.start_floor(floor);
                let expect = floor.min(DEPTH_COUNT - 1);
                for cell in game.map.cells.iter().flatten() {
                    let variant = cell.room / THEME_COUNT;
                    assert_eq!(
                        depth_of(variant),
                        expect,
                        "第 {floor} 层抽到了别的深度"
                    );
                }
            }
        }
    }

    #[test]
    fn every_floor_ends_on_its_own_keeper() {
        // 七层各有一个人守着：名字与台词从章节表读，血条逐层加厚。
        let mut prev_hp = 0;
        for floor in 0..NODE_COUNT {
            let mut game = Game::new(SaveData::default());
            game.start_run();
            game.load_floor(floor, NodeKind::Boss);
            let keeper = game.boss_enemy().expect("the boss cell stood empty");
            assert_eq!(game.boss_title(), CHAPTERS[floor].keeper);
            assert!(!CHAPTERS[floor].taunt.is_empty(), "区主该有一句进门的话");
            assert_eq!(game.boss_line(), CHAPTERS[floor].taunt);
            assert!(
                keeper.max_hp as u32 > prev_hp,
                "第 {floor} 层的区主没有比上一层更厚"
            );
            prev_hp = keeper.max_hp as u32;
            assert_eq!(
                game.enemies.iter().filter(|enemy| enemy.is_boss()).count(),
                1,
                "一首领房只该有一位区主站场上"
            );
        }
    }

    #[test]
    fn beating_a_keeper_opens_the_way_down() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(3, NodeKind::Boss);
        assert!(!game.gate_open, "the way down was open before the keeper fell");
        for enemy in &mut game.enemies {
            enemy.hp = 0;
        }
        for _ in 0..40 {
            game.update(1.0 / 30.0, InputState::default());
        }
        assert!(game.gate_open, "the way down stayed shut");
        assert_eq!(game.bosses_beaten, 1);
        assert_eq!(game.coins_earned, floor_boss_coins(3));
        assert!(game.room_cleared);
    }

    #[test]
    fn keeper_payout_grows_with_depth() {
        // 越往下，区主赏得越多；但每一层都比一次清房厚，终章最厚。
        let mut prev = 0;
        for floor in 0..NODE_COUNT {
            let coins = floor_boss_coins(floor);
            assert!(coins > prev, "第 {floor} 层的赏金没有比上一层厚");
            assert!(coins >= ROOM_COINS);
            prev = coins;
        }
        assert_eq!(floor_boss_coins(NODE_COUNT - 1), BOSS_COINS);
    }

    #[test]
    fn every_room_in_the_pool_has_a_name_a_floor_and_a_cast() {
        let mut names = std::collections::HashSet::new();
        let mut themes = [false; THEME_COUNT];
        let mut affixes = [false; RoomAffix::COUNT];
        let mut depths = [false; DEPTH_COUNT];
        let mut layouts = std::collections::HashSet::new();
        for room in 0..ROOM_COUNT {
            let def = room_def(room);
            let name = room_title(room);
            assert!(!name.is_empty());
            assert!(names.insert(name.clone()), "duplicate room name {name}");
            assert!(!def.platforms.is_empty());
            assert!(!def.cast.is_empty());
            themes[def.theme] = true;
            affixes[def.affix as usize] = true;
            depths[def.depth] = true;
            layouts.insert(Layout::of(def.theme, def.variant));
        }
        assert_eq!(names.len(), ROOM_COUNT);
        assert!(themes.iter().all(|hit| *hit), "八个主题都要出现在池子里");
        assert!(affixes.iter().all(|hit| *hit), "四种词缀都要有房");
        assert!(depths.iter().all(|hit| *hit), "四档深度都要有房");
        assert_eq!(layouts.len(), Layout::ALL.len());
    }

    #[test]
    fn every_ledge_is_reachable_and_inside_the_world() {
        // A jump clears about 174 px.  Every ledge must either sit within that
        // of the floor, or within reach of another ledge, and the whole
        // skeleton has to stay inside the 1280 px world.
        const JUMP: f32 = 168.0;
        for room in 0..ROOM_COUNT {
            let def = room_def(room);
            for rect in def.platforms.iter().skip(1) {
                assert!(rect.x >= 0.0 && rect.x + rect.w <= WORLD_W, "room {room} off-world");
                let reachable = def.platforms.iter().any(|other| {
                    other.y > rect.y
                        && other.y - rect.y <= JUMP
                        && other.x < rect.x + rect.w + 90.0
                        && rect.x < other.x + other.w + 90.0
                });
                assert!(
                    reachable,
                    "room {room}: ledge at ({}, {}) has nothing below it within a jump",
                    rect.x, rect.y
                );
            }
            // Nothing rides the skeleton any more: loot and guns both come off
            // the bodies, so a room only has to keep a pool to drop from.
            assert!(
                def.weapon_pool.len() >= 3,
                "room {room} has too few guns to drop"
            );
        }
    }

    #[test]
    fn a_two_tier_room_has_a_ceiling_to_climb() {
        // The point of the new skeletons: at least one of them is a real
        // second floor, reachable from the ledges below rather than the floor.
        let mut climbed = 0;
        for room in 0..ROOM_COUNT {
            let def = room_def(room);
            let upper = def.platforms.iter().filter(|p| p.y < TIER_SPLIT).count();
            if upper >= 2 {
                climbed += 1;
            }
        }
        assert!(climbed >= 7, "only {climbed} rooms stack a second tier");
    }

    #[test]
    fn every_room_type_is_reachable_from_the_map() {
        // 房间图里每一种房都得能长出来：十二种房型不是靠路线表手动摆的，
        // 是靠 `roll_kind` 在一层的空格上抽出来的。
        let mut seen = [false; 12];
        let mut game = Game::new(SaveData::default());
        for run in 0..60u32 {
            for floor in 0..NODE_COUNT {
                game.rng = 0x2545_F491_4F6C_DD1D
                    ^ (run as u64).wrapping_mul(2_654_435_761)
                    ^ (floor as u64).wrapping_mul(40_503);
                game.start_floor(floor);
                for cell in game.map.cells.iter().flatten() {
                    seen[cell.kind as usize] = true;
                }
            }
        }
        for (index, hit) in seen.iter().enumerate() {
            assert!(*hit, "node type {} never dealt", index);
        }
        assert_eq!(NodeKind::Weapon.label(), "武器房");
        assert_eq!(NodeKind::Vault.label(), "藏宝房");
        assert_eq!(NodeKind::Boss.label(), "首领节点");
    }

    #[test]
    fn each_floor_draws_from_its_own_theme() {
        // 一层一个主题：房间图里每一间房都属于这一层的主题，房号全在池子里。
        let mut game = Game::new(SaveData::default());
        for _ in 0..4 {
            game.start_run();
            for floor in 0..NODE_COUNT {
                game.start_floor(floor);
                let theme = floor % THEME_COUNT;
                for cell in game.map.cells.iter().flatten() {
                    assert_eq!(
                        cell.room % THEME_COUNT,
                        theme,
                        "第 {floor} 层抽到了别的主题"
                    );
                    assert!(cell.room < ROOM_COUNT);
                }
            }
        }
    }


    #[test]
    fn every_room_gets_its_own_material_and_a_mixed_set_of_shapes() {
        // Each room owns one material, and that material offers at least
        // three shapes, so no two visits to a room look the same.
        // Each theme owns one material; four variants of that theme share it.
        for theme in 0..THEME_COUNT {
            let material = Material::of_room(theme);
            let shapes = material.shapes();
            assert!(shapes.len() >= 3, "theme {theme} has too few platform shapes");
            for other in 0..THEME_COUNT {
                if other != theme {
                    assert_ne!(
                        Material::of_room(other),
                        material,
                        "themes {theme} and {other} share a material"
                    );
                }
            }
            for variant in 0..VARIANTS_PER_THEME {
                assert_eq!(
                    Material::of_room(theme + variant * THEME_COUNT),
                    material,
                    "variant lost its theme's material"
                );
            }
        }
        // Loading a room dresses every platform in that room's material and
        // in one of its shapes.
        let mut game = Game::new(SaveData::default());
        for room in 0..ROOM_COUNT {
            game.preview_room(room);
            let material = Material::of_room(room);
            let shapes = material.shapes();
            assert!(!game.platforms.is_empty());
            for platform in &game.platforms {
                assert_eq!(platform.skin.material, material);
                assert!(shapes.contains(&platform.skin.shape));
            }
        }
    }

    #[test]
    fn platform_shapes_vary_between_loads_of_the_same_room() {
        // The shape is rolled per platform, so re-entering a room must be
        // able to produce a different silhouette.
        let mut game = Game::new(SaveData::default());
        let mut seen: Vec<crate::platforms::Shape> = Vec::new();
        for _ in 0..24 {
            game.preview_room(0);
            for platform in &game.platforms {
                if !seen.contains(&platform.skin.shape) {
                    seen.push(platform.skin.shape);
                }
            }
        }
        assert!(
            seen.len() >= 2,
            "the street kept the same platform shape across every load"
        );
    }

    #[test]
    fn the_exit_stays_inside_the_right_wall() {
        let gate = gate_rect();
        assert!(gate.x + gate.w <= WORLD_W);
        assert!(gate.y + gate.h <= SCREEN_H as f32);
        // The player must be able to reach it, so it has to sit low enough
        // to be walked into from the floor.
        assert!(gate.y + gate.h >= FLOOR_Y - 8.0);
    }

    #[test]
    fn the_room_is_two_viewports_wide() {
        assert_eq!(WORLD_W, SCREEN_W as f32 * 2.0);
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let floor = game
            .platforms
            .iter()
            .find(|platform| platform.rect.w >= WORLD_W)
            .expect("no full-width floor");
        assert_eq!(floor.rect.w, WORLD_W);
        assert!(
            game.platforms
                .iter()
                .any(|platform| platform.rect.x >= SCREEN_W as f32),
            "the far half has no ledges"
        );
        // Nothing is pre-placed, so the proof is a kill out there: the gun and
        // the loot it leaves must stay in the half they fell in.
        game.register_kill(WORLD_W - 120.0, 400.0, true, None);
        assert!(
            game.pickups
                .iter()
                .any(|pickup| pickup.rect.x >= SCREEN_W as f32),
            "a gun dropped in the far half did not stay there"
        );
        assert!(
            game.drops
                .iter()
                .any(|drop| drop.rect.x >= SCREEN_W as f32),
            "loot dropped in the far half did not stay there"
        );
    }

    #[test]
    fn camera_follows_the_hero_and_stops_at_both_walls() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        for _ in 0..180 {
            game.update(
                1.0 / 60.0,
                InputState {
                    right: true,
                    ..InputState::default()
                },
            );
        }
        assert!(game.camera_x > 0.0, "the camera never left the first screen");
        assert!(game.camera_x <= WORLD_W - SCREEN_W as f32);
        game.player.rect.x = WORLD_W - game.player.rect.w;
        for _ in 0..60 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert!((game.camera_x - (WORLD_W - SCREEN_W as f32)).abs() < 1.0);
    }

    #[test]
    fn waves_reach_into_the_far_half() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.start_wave();
        assert!(
            game.enemies
                .iter()
                .any(|enemy| enemy.rect.x >= SCREEN_W as f32),
            "a wave must put targets beyond the first viewport"
        );
    }

    #[test]
    fn a_run_always_settles_however_it_is_walked() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        walk_dungeon(&mut game);
        assert_eq!(game.scene, Scene::Settlement);
        assert!(game.cleared);
        assert!(game.rooms_cleared >= NODE_COUNT, "七层都走过了");
    }


    #[test]
    fn a_boss_room_leads_down_a_floor() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // 一路走到本层的首领房：房间里没有"选路口"这回事了，门就是选择。
        let mut guard = 0;
        while game.node_kind != NodeKind::Boss && guard < 60 {
            clear_to_the_exit(&mut game);
            use_any_door(&mut game);
            guard += 1;
        }
        assert_eq!(game.node_kind, NodeKind::Boss, "没摸到首领房");
        let floor = game.node_index;
        clear_to_the_exit(&mut game);
        // 首领倒下，右门变成下行。
        use_any_door(&mut game);
        assert_eq!(game.node_index, floor + 1, "首领房没有把这一局送下一层");
        assert_ne!(game.scene, Scene::Settlement);
        assert_eq!(game.cell, game.map.start, "新一层要从入口开始");
    }


    #[test]
    fn risk_node_strips_shield_and_pays_double() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.player.shield = 3;
        game.load_floor(1, NodeKind::Risk);
        assert_eq!(game.node_kind, NodeKind::Risk);
        assert_eq!(game.player.shield, 0, "风险房先把护盾卸掉");
        assert_eq!(game.wave_total, RISK_WAVES);
        assert_eq!(
            game.enemies.iter().filter(|enemy| enemy.elite).count(),
            RISK_ELITE_PER_WAVE
        );

        let coins = game.coins;
        clear_to_the_exit(&mut game);
        assert!(game.gate_open);
        // Kills pay per body, so compare against the flat room bonus: the
        // risk payout has to read as double the normal clear.
        assert!(game.coins - coins > ROOM_COINS, "风险房必须双倍结算");
        assert_eq!(game.boon_total(), 1, "清空风险房白送一层增幅");
    }

    #[test]
    fn boon_choice_applies_and_opens_the_exit() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(1, NodeKind::Boon);
        assert_eq!(game.scene, Scene::Boon);
        assert_eq!(game.boon_choices.len(), 3);
        assert!(!game.boon_choices.contains(&BoonKind::Power) || game.boons[0] == 0);

        let picked = game.boon_choices[0];
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Combat);
        assert!(game.gate_open);
        assert_eq!(game.boon(picked), 1);
        assert_eq!(game.boon_total(), 1);
    }

    #[test]
    fn shop_spends_coins_and_sells_once() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(3, NodeKind::Shop);
        assert_eq!(game.scene, Scene::Shop);
        assert_eq!(game.shop.len(), 5);

        game.coins = 40;
        game.shop_cursor = 2; // 弹道校准: +1 damage
        let damage = game.player.damage;
        let price = game.shop[2].item.price();
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.player.damage, damage + 1);
        assert_eq!(game.coins, 40 - price);
        assert!(game.shop[2].sold);

        // A second press must not charge again.
        let coins = game.coins;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.coins, coins);
        assert_eq!(game.player.damage, damage + 1);
    }

    #[test]
    fn shop_refuses_purchases_without_coins() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(3, NodeKind::Shop);
        game.coins = 0;
        game.shop_cursor = 3; // 增幅芯片
        let damage = game.player.damage;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.coins, 0);
        assert!(!game.shop[3].sold);
        assert_eq!(game.boon_total(), 0);
        assert_eq!(game.player.damage, damage);
    }

    #[test]
    fn split_boon_fires_extra_projectiles() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.gun = Roll::stock(WeaponKind::Pulse);
        game.player.fire_cd = 0.0;
        game.boons[BoonKind::Split.index()] = 2;
        game.update(
            1.0 / 60.0,
            InputState {
                fire: true,
                ..InputState::default()
            },
        );
        let live = game.bullets.iter().filter(|b| b.active && b.friendly).count();
        assert_eq!(live, 3, "split 2 must turn one shot into three");
    }

    #[test]
    fn pierce_shots_pass_through_bodies() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.enemies.push(Enemy::new(EnemyKind::Cleaner, 212.0, FLOOR_Y, 0));
        game.enemies.push(Enemy::new(EnemyKind::Cleaner, 240.0, FLOOR_Y, 0));
        let hp: Vec<i32> = game.enemies.iter().map(|e| e.hp).collect();

        game.spawn_bullet(212.0, 404.0, 400.0, 0.0, true, 1, 0, 1);
        for _ in 0..8 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert_eq!(game.enemies[0].hp, hp[0] - 1);
        assert_eq!(
            game.enemies[1].hp,
            hp[1] - 1,
            "a piercing shot must reach the second body"
        );
    }

    #[test]
    fn plain_shots_stop_at_one_body() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.enemies.push(Enemy::new(EnemyKind::Cleaner, 212.0, FLOOR_Y, 0));
        game.enemies.push(Enemy::new(EnemyKind::Cleaner, 240.0, FLOOR_Y, 0));
        let hp: Vec<i32> = game.enemies.iter().map(|e| e.hp).collect();

        game.spawn_bullet(212.0, 404.0, 400.0, 0.0, true, 1, 0, 0);
        for _ in 0..8 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert_eq!(game.enemies[0].hp, hp[0] - 1);
        assert_eq!(game.enemies[1].hp, hp[1], "no pierce, no second hit");
    }

    #[test]
    fn elite_node_is_three_elites_and_a_short_wave() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(NODE_COUNT - 2, NodeKind::Elite);
        assert_eq!(game.node_kind, NodeKind::Elite);
        assert_eq!(game.wave_total, 1);
        let elites = game.enemies.iter().filter(|e| e.elite).count();
        assert_eq!(elites, ELITE_PACK);
        assert_eq!(game.enemies.len(), ELITE_PACK + ELITE_ESCORT);
        for enemy in game.enemies.iter().filter(|e| e.elite) {
            assert_eq!(enemy.hp, enemy.kind.stats().2 * 3);
        }
    }

    #[test]
    fn kills_pay_data_coins() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.coins = 0;
        game.coins_earned = 0;
        game.register_kill(120.0, 400.0, false, None);
        assert_eq!(game.coins, KILL_COINS);
        game.register_kill(120.0, 400.0, true, None);
        assert_eq!(game.coins, KILL_COINS + ELITE_COINS);
        assert_eq!(game.coins_earned, KILL_COINS + ELITE_COINS);
    }

    #[test]
    fn leech_boon_turns_kills_into_health() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.player.hp = 2;
        game.player.max_hp = 5;
        game.boons[BoonKind::Leech.index()] = 4;
        for _ in 0..4 {
            game.register_kill(120.0, 400.0, false, None);
        }
        assert_eq!(game.player.hp, 3, "four kills at leech 4 must heal one");
    }

    #[test]
    fn aegis_boon_raises_the_shield_cap() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let cap = game.player.shield_cap;
        game.player.shield = 1;
        game.apply_boon(BoonKind::Aegis);
        assert_eq!(game.player.shield_cap, cap + 2);
        assert_eq!(game.player.shield, 3);
        // Stacked past its cap, further picks are ignored.
        game.boons[BoonKind::Aegis.index()] = BoonKind::Aegis.max();
        let cap = game.player.shield_cap;
        game.apply_boon(BoonKind::Aegis);
        assert_eq!(game.player.shield_cap, cap);
    }

    #[test]
    fn purchasing_vitality_applies_next_run() {
        let mut save = SaveData::default();
        save.echoes = 100;
        let mut game = Game::new(save);
        game.buy_upgrade(StationChoice::Vitality);
        assert_eq!(game.save.vitality, 1);
        assert_eq!(game.save.echoes, 85);
        assert!(game.save_dirty);
        game.start_run();
        assert_eq!(game.player.max_hp, 6);
        assert_eq!(game.player.hp, 6);
    }

    #[test]
    fn emp_damages_nearby_enemies() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // Rooms spawn empty while the new cast is being designed, so the test
        // places its own target right next to the player.
        game.enemies.push(Enemy::new(EnemyKind::Drone, 96.0, 360.0, 0));
        game.enemies[0].rect.x = 96.0;
        game.enemies[0].rect.y = 360.0;
        let hp_before = game.enemies[0].hp;
        game.update(1.0 / 60.0, InputState { skill: true, ..InputState::default() });
        assert_eq!(game.enemies[0].hp, hp_before - 1);
        assert!(game.player.skill_cd > 0.0);
    }

    #[test]
    fn the_six_stalls_sit_shoulder_to_shoulder() {
        // 营地收成两屏、摊位中心距收到 148 px：六家摊像霓虹深渊的据点
        // 那样挨着排，走到旁边就能谈下一家，不再隔着大段空地。
        assert!(HUB_WORLD_W <= 1280.0);
        assert!(HUB_STALL_GAP <= 160.0);
        for i in 0..HUB_STATIONS.len() - 1 {
            let gap = hub_stall_x(i + 1) - hub_stall_x(i);
            assert!((gap - HUB_STALL_GAP).abs() < 0.01);
            // 两家背板各宽 80 px，之间仍要留出过道。
            assert!(gap > 80.0, "stall boards overlap");
        }
        // 篝火、第一家、最后一家与右端帐篷依次排开，互不压住。
        assert!(HUB_FIRE_X + 20.0 < hub_stall_x(0) - 40.0);
        let last = hub_stall_x(HUB_STATIONS.len() - 1) + 40.0;
        assert!(last < HUB_TENT_X - 116.0, "the tent sits on the last stall");
        assert!(HUB_TENT_X + 116.0 < HUB_WORLD_W, "the tent hangs off the camp");
    }

    #[test]
    fn landing_from_a_jump_squashes_then_recovers() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(0, NodeKind::Combat);
        game.enemies.clear();
        for _ in 0..30 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert!(game.player.on_ground, "the hero never settled on the floor");

        game.update(
            1.0 / 60.0,
            InputState {
                jump: true,
                ..InputState::default()
            },
        );
        assert!(!game.player.on_ground);
        assert_eq!(game.player.land_time, 0.0, "takeoff must not squash");

        let mut frames = 0;
        while !game.player.on_ground && frames < 240 {
            game.update(1.0 / 60.0, InputState::default());
            frames += 1;
        }
        assert!(frames > 1, "the jump should carry the hero off the ground");
        assert!(game.player.on_ground, "the hero never landed");
        assert!(
            game.player.land_time > 0.0,
            "landing from a jump should start the squash"
        );
        // 站着走两步不会重新触发落地压缩。
        let land = game.player.land_time;
        for _ in 0..4 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert!(game.player.land_time < land);
        for _ in 0..40 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert_eq!(game.player.land_time, 0.0, "the squash should ease back out");
    }

    #[test]
    fn sustained_fire_runs_one_attack_cycle_at_a_time() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.gun = Roll::stock(WeaponKind::Pulse);
        game.player.fire_cd = 0.0;
        let mut shots = 0;
        let mut restarts = 0;
        let mut prev = game.player.attack_time;
        for _ in 0..45 {
            let before = game.player.fire_cd;
            game.update(
                1.0 / 60.0,
                InputState {
                    fire: true,
                    ..InputState::default()
                },
            );
            if game.player.fire_cd > before + 0.1 {
                shots += 1;
            }
            if game.player.attack_time > prev + 0.001 {
                restarts += 1;
            }
            prev = game.player.attack_time;
        }
        assert!(shots >= 2, "holding the trigger only fired {shots} shots");
        assert!(
            restarts < shots,
            "attack animation restarted on every shot ({restarts}/{shots})"
        );
        assert!(restarts >= 1, "a sustained burst should still cycle the attack");
    }

    #[test]
    fn the_hub_is_a_free_roaming_camp() {
        let mut game = Game::new(SaveData::default());
        game.scene = Scene::Station;
        game.enter_hub();
        let start = game.hub_x;

        // 推一半摇杆：角色按半速连续走过去，而不是一格一格跳。
        for _ in 0..40 {
            game.update(
                1.0 / 60.0,
                InputState {
                    stick: (0.5, 0.0),
                    ..InputState::default()
                },
            );
        }
        assert!(
            game.hub_x > start + 30.0 && game.hub_x < hub_stall_x(1) - HUB_REACH,
            "half stick walks at half pace and does not snap to a slot: {}",
            game.hub_x
        );
        // 走在两个摊位之间时没有人可交谈，按 A 不会弹任何面板。
        assert_eq!(game.hub_near_stall(), None);
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.panel, Panel::None);

        // 走到角色摊位跟前，摊主才招呼，按 A 打开的是这一家的终端。
        let mut frames = 0;
        while game.hub_near_stall() != Some(1) && frames < 400 {
            game.update(
                1.0 / 60.0,
                InputState {
                    right: true,
                    ..InputState::default()
                },
            );
            frames += 1;
        }
        assert_eq!(game.hub_near_stall(), Some(1));
        assert_eq!(game.hub_focus, 1);
        assert!(game.hub_greet_t > 0.0, "walking up starts the keeper's bow");
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.panel, Panel::Roster);
        game.close_panel();

        // 松手就停下，不会自己滑到下一个摊位。
        let rest = game.hub_x;
        for _ in 0..60 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert!((game.hub_x - rest).abs() < 20.0);

        // 营地两头有边界：能走到最右端，但走不出木板地；镜头跟着滚并停住。
        for _ in 0..1200 {
            game.update(
                1.0 / 60.0,
                InputState {
                    right: true,
                    ..InputState::default()
                },
            );
        }
        assert!((game.hub_x - (HUB_WORLD_W - HUB_MARGIN)).abs() < 0.01);
        assert!((game.hub_cam() - (HUB_WORLD_W - 640.0)).abs() < 0.01);
        for _ in 0..1200 {
            game.update(
                1.0 / 60.0,
                InputState {
                    left: true,
                    ..InputState::default()
                },
            );
        }
        assert!((game.hub_x - HUB_MARGIN).abs() < 0.01);
        assert_eq!(game.hub_cam(), 0.0);
    }

    #[test]
    fn a_release_takes_the_gun_but_a_jump_does_not() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let kind = game.gun_pool[0];
        let roll = Roll::generate(kind, 3, 1.0, 424242);
        let cx = game.player.rect.x + game.player.rect.w * 0.5;
        game.pickups
            .push(Pickup::new(roll, cx - 15.0, FLOOR_Y - 34.0));
        let kept = game.gun.kind;

        // A is jump now, so standing on a gun and pressing it must not swap:
        // the same press would lift the hero off the floor every time.
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                jump: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.gun.kind, kept, "A still took the gun");
        assert!(game.pickups[0].active);
        assert!(game.near_pickup.is_some());

        // R1 is the take key.
        game.update(
            1.0 / 60.0,
            InputState {
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.gun.kind, kind);
        assert!(!game.pickups[0].active);
    }

    #[test]
    fn the_gate_opens_on_r1_and_ignores_a() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.gate_open = true;
        game.player.rect.x = gate_rect().x + 4.0;
        game.player.rect.y = FLOOR_Y - game.player.rect.h;
        let before = game.room_index;

        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                jump: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.room_index, before, "A walked through the gate");

        game.update(
            1.0 / 60.0,
            InputState {
                interact: true,
                ..InputState::default()
            },
        );
        assert_ne!(game.room_index, before, "R1 did not take the gate");
    }

    #[test]
    fn the_left_stick_walks_and_turns_the_hero() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // Hold the stick right for a few frames: the hero gathers speed to the
        // right and turns to face it.
        for _ in 0..12 {
            game.update(
                1.0 / 60.0,
                InputState {
                    stick: (0.6, 0.0),
                    ..InputState::default()
                },
            );
        }
        assert!(game.player.vx > 40.0, "stick right never moved: {}", game.player.vx);
        assert_eq!(game.player.facing, 1.0);
        let x_right = game.player.rect.x;

        // And back the other way.
        for _ in 0..30 {
            game.update(
                1.0 / 60.0,
                InputState {
                    stick: (-1.0, 0.0),
                    ..InputState::default()
                },
            );
        }
        assert!(game.player.rect.x < x_right);
        assert_eq!(game.player.facing, -1.0);
    }

    #[test]
    fn a_half_pushed_stick_walks_slower_than_a_full_one() {
        let mut half = Game::new(SaveData::default());
        half.start_run();
        let mut full = Game::new(SaveData::default());
        full.start_run();
        for _ in 0..20 {
            half.update(
                1.0 / 60.0,
                InputState {
                    stick: (0.5, 0.0),
                    ..InputState::default()
                },
            );
            full.update(
                1.0 / 60.0,
                InputState {
                    stick: (1.0, 0.0),
                    ..InputState::default()
                },
            );
        }
        assert!(
            full.player.vx > half.player.vx + 20.0,
            "half {} vs full {}",
            half.player.vx,
            full.player.vx
        );
    }

    #[test]
    fn the_stick_aims_up_and_down_like_the_dpad() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.update(
            1.0 / 60.0,
            InputState {
                stick: (0.0, -0.9),
                ..InputState::default()
            },
        );
        assert_eq!(game.player.aim_y, -1.0);
        assert_eq!(game.player.aim_x, 0.0);
        game.update(
            1.0 / 60.0,
            InputState {
                stick: (0.0, 0.9),
                ..InputState::default()
            },
        );
        assert_eq!(game.player.aim_y, 1.0);
    }

    #[test]
    fn pickup_changes_weapon() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // Guns are no longer laid out in the room, so the test drops one the
        // same way a body would.
        let kind = game.gun_pool[0];
        let roll = Roll::generate(kind, 3, 1.0, 424242);
        let cx = game.player.rect.x + game.player.rect.w * 0.5;
        game.pickups
            .push(Pickup::new(roll, cx - 15.0, FLOOR_Y - 34.0));

        // Standing over a gun is not picking it up: the hero may want to keep
        // the weapon they already have, so the swap waits for a press.
        let kept = game.gun;
        game.update(1.0 / 60.0, InputState::default());
        assert_eq!(game.near_pickup, Some(0), "the prompt never armed");
        assert!(game.pickups[0].active, "a gun was taken without a press");
        assert_eq!(game.gun.kind, kept.kind);

        game.update(
            1.0 / 60.0,
            InputState { interact: true, ..InputState::default() },
        );
        assert_eq!(game.gun.kind, kind);
        assert_eq!(game.gun.rarity, roll.rarity, "the roll was lost on pickup");
        assert!(!game.pickups[0].active);
        assert_eq!(game.near_pickup, None);
    }

    #[test]
    fn weapon_table_matches_enum_order() {
        for (i, kind) in WeaponKind::ALL.iter().enumerate() {
            assert_eq!(kind.index(), i, "index table drifted from WeaponKind");
            assert_eq!(kind.spec().style as usize, i, "style tag must be unique");
            assert!(!kind.label().is_empty());
            assert!(!kind.offsets().is_empty());
        }
    }

    /// A gun built to order, so the affix tests do not depend on a roll.
    fn gun_with(kind: WeaponKind, rows: &[(crate::loadout::Affix, u8)]) -> Roll {
        let mut roll = Roll::stock(kind);
        roll.count = rows.len() as u8;
        for (slot, (affix, value)) in rows.iter().enumerate() {
            roll.affixes[slot] = crate::loadout::AffixRoll {
                kind: *affix,
                value: *value,
            };
        }
        roll.rarity = match rows.len() {
            0 => Rarity::Stock,
            1 => Rarity::Tuned,
            2 => Rarity::Rare,
            _ => Rarity::Prototype,
        };
        roll
    }

    #[test]
    fn servo_affix_shortens_the_cooldown() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.player.fire_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState { fire: true, ..InputState::default() },
        );
        let plain = game.player.fire_cd;
        assert!(plain > 0.1, "the plain gun never went on cooldown: {plain}");

        game.gun = gun_with(WeaponKind::Pulse, &[(crate::loadout::Affix::Servo, 20)]);
        game.player.fire_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState { fire: true, ..InputState::default() },
        );
        let fast = game.player.fire_cd;
        assert!(
            fast < plain * 0.85,
            "伺服击发 20% left the cooldown at {fast:.3} vs {plain:.3}"
        );
    }

    #[test]
    fn overcharge_affix_shows_up_in_the_damage() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let plain = game.shot_base();
        game.gun = gun_with(WeaponKind::Pulse, &[(crate::loadout::Affix::Overcharge, 25)]);
        let hot = game.shot_base();
        assert_eq!(hot, (plain as f32 * 1.25).round() as i32);
        // The HUD reads `shot_base`, so the number on screen is the number the
        // bullet carries.
        assert_eq!(hot, game.roll_damage(&game.gun));
    }

    #[test]
    fn chamber_affix_fires_extra_pellets() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.gun = Roll::stock(WeaponKind::Pulse);
        game.player.fire_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState { fire: true, ..InputState::default() },
        );
        let plain = game.bullets.iter().filter(|b| b.active).count();

        game.bullets.clear();
        game.bullets.shrink_to_fit();
        game.gun = gun_with(WeaponKind::Pulse, &[(crate::loadout::Affix::Chamber, 2)]);
        game.player.fire_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState { fire: true, ..InputState::default() },
        );
        let wide = game.bullets.iter().filter(|b| b.active).count();
        assert_eq!(wide, plain + 2, "并联弹膛 did not add both pellets");
    }

    #[test]
    fn drill_and_optics_reach_the_bullet() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.gun = gun_with(
            WeaponKind::Pulse,
            &[
                (crate::loadout::Affix::Drill, 2),
                (crate::loadout::Affix::Optics, 14),
            ],
        );
        game.player.fire_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState { fire: true, ..InputState::default() },
        );
        let shot = game.bullets.iter().find(|b| b.active).expect("no shot");
        assert_eq!(shot.pierce, 2, "穿甲弹芯 never reached the bullet");
    }

    #[test]
    fn siphon_affix_heals_on_its_own_count() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.gun = gun_with(WeaponKind::Pulse, &[(crate::loadout::Affix::Siphon, 3)]);
        game.player.hp = 2;
        for _ in 0..2 {
            game.register_kill(200.0, 300.0, false, None);
        }
        assert_eq!(game.player.hp, 2, "the gun healed before its third kill");
        game.register_kill(200.0, 300.0, false, None);
        assert_eq!(game.player.hp, 3, "the third kill never paid out");
    }

    #[test]
    fn reforge_upgrades_a_stock_gun_and_keeps_a_rare_one() {
        let mut gun = Roll::stock(WeaponKind::Scatter);
        gun.reforge(99);
        assert_eq!(gun.rarity, Rarity::Tuned, "改装台 did not tune a stock gun");
        assert_eq!(gun.count, 1);
        assert_eq!(gun.kind, WeaponKind::Scatter, "the model changed");

        let mut rare = gun_with(WeaponKind::Scatter, &[(crate::loadout::Affix::Rail, 20), (crate::loadout::Affix::Chamber, 1)]);
        rare.reforge(12345);
        assert_eq!(rare.rarity, Rarity::Rare);
        assert_eq!(rare.count, 2);
        assert_eq!(rare.kind, WeaponKind::Scatter);
    }

    #[test]
    fn weapon_rooms_never_offer_junk() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(4, NodeKind::Weapon);
        let mut models = Vec::new();
        let mut best = Rarity::Stock;
        for roll in game.weapon_choices.iter() {
            assert!(
                roll.rarity.index() >= Rarity::Tuned.index(),
                "a 武器房 offered a 制式 gun"
            );
            assert!(!models.contains(&roll.kind), "the same model was offered twice");
            if roll.rarity.index() > best.index() {
                best = roll.rarity;
            }
            models.push(roll.kind);
        }
        assert!(
            best.index() >= Rarity::Rare.index(),
            "a shelf of three 调校 guns is not worth the room"
        );
    }

    #[test]
    fn reforge_row_tunes_the_gun_in_hand() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(3, NodeKind::Shop);
        game.coins = 100;
        game.gun = Roll::stock(WeaponKind::Pulse);
        let row = game
            .shop
            .iter()
            .position(|entry| entry.item == ShopItem::Reforge)
            .expect("the stall never stocked 改装台");
        game.shop_cursor = row;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.coins, 100 - ShopItem::Reforge.price());
        assert_eq!(game.gun.rarity, Rarity::Tuned, "改装台 left a 制式 gun alone");
        assert_eq!(game.gun.kind, WeaponKind::Pulse, "the model changed");
        assert_eq!(game.gun.count, 1);
        assert!(game.shop[row].sold);
    }

    #[test]
    fn every_weapon_is_in_some_room_pool() {
        let mut found: Vec<WeaponKind> = vec![WeaponKind::Pulse];
        for room in 0..ROOM_COUNT {
            for kind in room_def(room).weapon_pool {
                if !found.contains(kind) {
                    found.push(*kind);
                }
            }
        }
        for kind in WeaponKind::ALL {
            assert!(found.contains(&kind), "{} never drops", kind.label());
        }
    }

    #[test]
    fn unused_guns_expire() {
        // A gun nobody picks up should not stay on the floor for the rest of
        // the run; twenty seconds is roughly one fight in this room.
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let kind = game.gun_pool[0];
        let cx = game.player.rect.x + game.player.rect.w * 0.5;
        game.pickups
            .push(Pickup::new(Roll::stock(kind), cx - 15.0, FLOOR_Y - 34.0));

        game.update(1.0 / 60.0, InputState::default());
        let left = game.pickups[0].life;
        assert!(
            left < PICKUP_LIFE && left > PICKUP_LIFE - 0.1,
            "the floor clock did not tick: {left:.2}"
        );

        let kept = game.gun.kind;
        game.pickups[0].life = 0.005;
        game.update(1.0 / 60.0, InputState::default());
        assert!(!game.pickups[0].active, "an expired gun stayed on the floor");
        assert_eq!(game.near_pickup, None, "the prompt outlived the gun");
        assert_eq!(game.gun.kind, kept, "an expired gun still changed the weapon");
    }








    #[test]
    fn waves_never_open_on_the_hero() {
        // Walking into a room and finding a body at your shoulder is a cheap
        // hit.  Whichever way the hero faces, the deal has to leave their back
        // and their feet clear.
        for (start_x, facing) in [(40.0f32, 1.0f32), (WORLD_W - 80.0, -1.0)] {
            let mut game = Game::new(SaveData::default());
            game.start_run();
            game.player.rect.x = start_x;
            game.player.facing = facing;
            game.enemies.clear();
            // 钉住波次：末波会多搭一只精英，这个测试量的是"有没有人在背
            // 后"，不是末波阵容。
            game.wave = 0;
            game.wave_total = MAX_WAVES;
            game.start_wave();

            let pc = game.player.rect.x + game.player.rect.w / 2.0;
            assert_eq!(game.enemies.len(), WAVE_SIZE);
            for enemy in &game.enemies {
                let ex = enemy.rect.x + enemy.rect.w / 2.0;
                assert!(
                    (ex - pc).abs() >= QUIET_AHEAD - 1.0,
                    "a body landed {:.0} px from the hero at facing {facing}",
                    (ex - pc).abs()
                );
            }
            // The slide must not pile bodies on the far edge either.
            let mut xs: Vec<f32> = game
                .enemies
                .iter()
                .map(|e| e.rect.x + e.rect.w / 2.0)
                .collect();
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in xs.windows(2) {
                assert!(pair[1] - pair[0] > 30.0, "two bodies stacked on {:.0}", pair[0]);
            }
        }
    }

    #[test]
    fn standing_still_breathes_at_the_idle_rate() {
        // 站着不动一秒，动画时钟该推进 IDLE_RATE 秒 —— 菜单里的角色也用
        // 同一个数，所以标题页和局内是同一条呼吸曲线。
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(0, NodeKind::Combat);
        game.enemies.clear();
        for _ in 0..30 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert!(game.player.on_ground, "the hero never landed");
        let before = game.player.anim;
        for _ in 0..60 {
            game.update(1.0 / 60.0, InputState::default());
        }
        let idle = game.player.anim - before;
        assert!(
            (idle - IDLE_RATE).abs() < 0.05,
            "one second of standing advanced {idle:.2}s of animation"
        );
        assert!(IDLE_RATE <= 0.4, "the idle breath went back to being busy");
    }

    #[test]
    fn the_run_cycle_plays_at_sheet_speed() {
        // One second of running must advance about one second of animation.
        // The clock used to advance 13 s per real second, which flipped the
        // four-frame run cycle 182 times a second — the character vibrated
        // instead of running.
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let before = game.player.anim;
        for _ in 0..60 {
            game.update(
                1.0 / 60.0,
                InputState {
                    right: true,
                    ..InputState::default()
                },
            );
        }
        let advanced = game.player.anim - before;
        assert!(
            (0.6..1.8).contains(&advanced),
            "a second of running advanced {advanced:.2} s of animation"
        );
    }

    #[test]
    fn guns_come_off_bodies() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // A fresh room carries nothing: every item in a run is dropped.
        assert!(game.pickups.is_empty(), "a fresh room pre-placed a gun");
        assert!(game.drops.is_empty(), "a fresh room pre-placed loot");
        assert!(!game.gun_pool.is_empty(), "the room has no guns to drop");

        // An elite always leaves one, and it comes from this room's pool.
        for _ in 0..10 {
            game.pickups.clear();
            game.register_kill(640.0, 400.0, true, None);
            assert_eq!(game.pickups.len(), 1, "an elite did not leave a gun");
            assert!(
                game.gun_pool.contains(&game.pickups[0].roll.kind),
                "a gun dropped outside the room's pool"
            );
        }
    }

    #[test]
    fn every_weapon_has_its_own_silhouette_and_a_known_icon() {
        let mut styles: Vec<u8> = WeaponKind::ALL.iter().map(|k| k.style()).collect();
        styles.sort_unstable();
        styles.dedup();
        assert_eq!(styles.len(), WeaponKind::ALL.len(), "two guns share a style");
        for kind in WeaponKind::ALL {
            assert!(kind.icon() < 10, "{} points at a missing sprite", kind.label());
            assert!(kind.label().chars().count() <= 5, "{} is too long for the HUD", kind.label());
        }
    }

    #[test]
    fn bullets_carry_their_style() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.gun = Roll::stock(WeaponKind::Ring);
        game.player.fire_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState {
                fire: true,
                ..InputState::default()
            },
        );
        let shot = game
            .bullets
            .iter()
            .find(|b| b.active && b.friendly)
            .expect("expected a bullet");
        assert_eq!(shot.style, WeaponKind::Ring.style());
    }

    /// 一间只有主题 0 的房间：霓虹街巷，怕电、抗冰。
    fn elemental_room() -> Game {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.room_index = 0;
        game.pickups.clear();
        game
    }

    /// 一具站桩的靶子，扳机按住不发，免得测试里多出敌方子弹。
    fn training_dummy(game: &mut Game, kind: EnemyKind, x: f32) -> usize {
        let theme = game.room_theme();
        let mut enemy = Enemy::new(kind, x, FLOOR_Y, theme);
        enemy.hp = 100;
        enemy.max_hp = 100;
        enemy.fire_timer = 999.0;
        enemy.spawn_fx = 0.0;
        game.enemies.push(enemy);
        game.enemies.len() - 1
    }

    fn element_shot(game: &mut Game, x: f32, y: f32, damage: i32, element: Element) {
        game.bullets.push(Bullet {
            active: true,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            life: 4.0,
            friendly: true,
            damage,
            style: 0,
            pierce: 0,
            element,
            potency: 20,
        });
    }

    #[test]
    fn a_weakness_multiplies_the_shot() {
        let mut game = elemental_room();
        let index = training_dummy(&mut game, EnemyKind::Maw, 300.0);
        let body = game.enemies[index].rect;
        let (cx, cy) = (body.x + body.w * 0.5, body.y + body.h * 0.5);
        element_shot(&mut game, cx, cy, 10, Element::Shock);
        game.update_bullets(1.0 / 60.0);
        assert_eq!(
            game.enemies[index].hp, 85,
            "a 10-damage shock round should land 15 on a body weak to it"
        );

        let index = training_dummy(&mut game, EnemyKind::Maw, 420.0);
        let body = game.enemies[index].rect;
        let (cx, cy) = (body.x + body.w * 0.5, body.y + body.h * 0.5);
        element_shot(&mut game, cx, cy, 10, Element::Cryo);
        game.update_bullets(1.0 / 60.0);
        assert_eq!(
            game.enemies[index].hp, 94,
            "a 10-damage cryo round should land 6 on a body warded against it"
        );
    }

    #[test]
    fn a_plain_round_ignores_affinity() {
        let mut game = elemental_room();
        let index = training_dummy(&mut game, EnemyKind::Maw, 300.0);
        let body = game.enemies[index].rect;
        element_shot(&mut game, body.x + body.w * 0.5, body.y + body.h * 0.5, 10, Element::None);
        game.update_bullets(1.0 / 60.0);
        assert_eq!(game.enemies[index].hp, 90);
        assert!(!game.enemies[index].status.frozen());
        assert_eq!(game.enemies[index].status.burn_t, 0.0);
    }

    #[test]
    fn a_burn_finishes_what_the_shot_started() {
        let mut game = elemental_room();
        let index = training_dummy(&mut game, EnemyKind::Maw, 300.0);
        let body = game.enemies[index].rect;
        element_shot(&mut game, body.x + body.w * 0.5, body.y + body.h * 0.5, 10, Element::Thermal);
        game.update_bullets(1.0 / 60.0);
        let after_hit = game.enemies[index].hp;
        assert!(after_hit < 100);
        // The body does not get shot again: the fire has to finish the job.
        for _ in 0..(60 * 4) {
            game.update_enemies(1.0 / 60.0);
        }
        assert!(
            game.enemies[index].hp < after_hit,
            "the burn never paid out after the shot"
        );
    }

    #[test]
    fn a_burn_can_be_the_killing_blow() {
        let mut game = elemental_room();
        let index = training_dummy(&mut game, EnemyKind::Maw, 300.0);
        game.enemies[index].hp = 2;
        // The fire is already on the body; no further hit lands.  The kill has
        // to come out of the burn tick and pay out through `resolve_kill`.
        game.enemies[index].status.apply(Element::Thermal, 12, 20, 1.0, false);
        let kills = game.kills;
        for _ in 0..(60 * 5) {
            game.update_enemies(1.0 / 60.0);
        }
        assert!(
            game.kills > kills,
            "a body left burning at two cells never died to the fire"
        );
    }

    #[test]
    fn a_frozen_body_does_not_walk() {
        let mut game = elemental_room();
        game.player.rect.x = 100.0;
        let index = training_dummy(&mut game, EnemyKind::Cleaner, 420.0);
        game.enemies[index].status.freeze = 0.4;
        let before = game.enemies[index].rect.x;
        game.update_enemies(0.1);
        assert_eq!(
            game.enemies[index].rect.x, before,
            "an enemy walked while frozen solid"
        );
        // Once the ice runs out it moves again on the next frame.
        for _ in 0..8 {
            game.update_enemies(0.1);
        }
        assert!(
            game.enemies[index].rect.x != before,
            "the body never thawed"
        );
    }

    #[test]
    fn chill_slows_the_walk_without_stopping_it() {
        let mut game = elemental_room();
        game.player.rect.x = 100.0;
        let fast = training_dummy(&mut game, EnemyKind::Cleaner, 620.0);
        let chilled = training_dummy(&mut game, EnemyKind::Cleaner, 700.0);
        game.enemies[chilled].status.chill = 1.0;
        let start_fast = game.enemies[fast].rect.x;
        let start_slow = game.enemies[chilled].rect.x;
        game.update_enemies(0.1);
        let moved_fast = start_fast - game.enemies[fast].rect.x;
        let moved_slow = start_slow - game.enemies[chilled].rect.x;
        assert!(moved_fast > 0.0 && moved_slow > 0.0);
        assert!(
            moved_slow < moved_fast,
            "chill did not slow the walk: {moved_slow} vs {moved_fast}"
        );
    }

    #[test]
    fn shock_arcs_to_a_neighbour_once() {
        let mut game = elemental_room();
        let first = training_dummy(&mut game, EnemyKind::Maw, 300.0);
        let second = training_dummy(&mut game, EnemyKind::Maw, 360.0);
        let body = game.enemies[first].rect;
        element_shot(&mut game, body.x + body.w * 0.5, body.y + body.h * 0.5, 12, Element::Shock);
        game.update_bullets(1.0 / 60.0);
        assert!(
            game.enemies[second].hp < 100,
            "the arc never reached the body standing next to the target"
        );
    }

    #[test]
    fn a_warded_body_grounds_the_arc() {
        let mut game = elemental_room();
        // Theme 1 (缓存废区) is warded against 弧光: the same pair of bodies
        // should take the direct hit and nothing else.
        game.room_index = 1;
        let first = training_dummy(&mut game, EnemyKind::Maw, 300.0);
        let second = training_dummy(&mut game, EnemyKind::Maw, 360.0);
        let body = game.enemies[first].rect;
        element_shot(&mut game, body.x + body.w * 0.5, body.y + body.h * 0.5, 12, Element::Shock);
        game.update_bullets(1.0 / 60.0);
        assert_eq!(
            game.enemies[second].hp, 100,
            "an arc jumped inside a room that grounds it"
        );
    }

    #[test]
    fn the_room_reports_what_it_is_weak_to() {
        let mut game = elemental_room();
        assert_eq!(game.room_affinity().weak, Element::Shock);
        assert!(game.room_affinity().note().contains("弱点"));
        // The room's answer has to follow the room number, not the enemy.
        game.room_index = 2;
        assert_eq!(game.room_affinity().weak, Element::Cryo);
        assert_eq!(game.room_affinity().ward, Element::Thermal);
        // Two districts may share physics (both are wet), but two stops in a
        // row never may: the player would fight the same answer twice.
        for a in 0..THEME_COUNT {
            let b = (a + 1) % THEME_COUNT;
            let first = Affinity::of_theme(a);
            let second = Affinity::of_theme(b);
            assert!(
                first.weak != second.weak || first.ward != second.ward,
                "themes {a} and {b} are the same fight"
            );
        }
    }

    #[test]
    fn every_monster_has_a_home() {
        for kind in EnemyKind::ALL {
            assert!(!kind.label().is_empty());
            assert!(kind.stats().0 > 0.0 && kind.stats().1 > 0.0);
            let listed = (0..ROOM_COUNT).any(|room| room_def(room).cast.contains(&kind));
            assert!(listed, "{} never appears in any room", kind.label());
        }
        assert_eq!(crate::actor_frames::ENEMY_NAMES.len(), crate::actor_frames::ENEMY_COUNT);
    }

    #[test]
    fn wave_rolls_between_two_and_five() {
        let mut save = SaveData::default();
        save.runs = 0;
        for _ in 0..40 {
            let game = Game::new(save.clone());
            assert!((MIN_WAVES..=MAX_WAVES).contains(&game.wave_total));
            assert_eq!(game.wave, 1);
            assert_eq!(game.enemies.len(), WAVE_SIZE);
        }
    }

    #[test]
    fn each_room_keeps_its_own_line_up() {
        for theme in 0..crate::backgrounds::BG_COUNT {
            let cast = theme_roster(theme).cast;
            assert!(
                cast.len() < EnemyKind::ALL.len(),
                "theme {theme} fields the whole bestiary"
            );
            assert!(cast.len() <= 3, "theme {theme} fields {} kinds", cast.len());
            // The same theme always answers with the same list: no dice roll.
            assert_eq!(cast, theme_roster(theme).cast);
        }
    }

    #[test]
    fn a_wave_only_fields_its_own_room() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let cast = room_def(game.room_index).cast;

        game.enemies.clear();
        game.wave = 0;
        game.start_wave();
        for enemy in &game.enemies {
            assert!(
                cast.contains(&enemy.kind),
                "{} walked into a room it does not live in",
                enemy.kind.label()
            );
        }
        let first: Vec<EnemyKind> = game.enemies.iter().map(|enemy| enemy.kind).collect();

        // Same wave, dealt again: same bodies in the same order.
        game.enemies.clear();
        game.wave = 0;
        game.start_wave();
        let second: Vec<EnemyKind> = game.enemies.iter().map(|enemy| enemy.kind).collect();
        assert_eq!(first, second, "a wave must deal the same line-up every time");

        // Ten slots, ten distinct stalls.
        for (index, one) in game.enemies.iter().enumerate() {
            for other in game.enemies.iter().skip(index + 1) {
                let apart = (one.rect.x - other.rect.x).abs() > 1.0
                    || (one.rect.y - other.rect.y).abs() > 1.0;
                assert!(apart, "two bodies spawned on the same spot");
            }
        }
    }

    #[test]
    fn player_shots_bend_toward_a_body_ahead() {
        let mut shot = Bullet {
            active: true,
            x: 100.0,
            y: 200.0,
            vx: 300.0,
            vy: 0.0,
            life: 1.0,
            friendly: true,
            damage: 1,
            style: 0,
            pierce: 0,
            element: Element::None,
            potency: 0,
        };
        // A body ahead and above: the heading leans up, the speed holds.
        bend_toward(&mut shot, &[(200.0, 260.0)], 1.0 / 60.0);
        assert!(shot.vy > 0.0, "the shot did not lean toward the body");
        assert!(
            (shot.vx.hypot(shot.vy) - 300.0).abs() < 0.01,
            "aim assist changed the shot's speed"
        );

        // A body behind the muzzle is ignored: no shot turns around.
        let mut behind = Bullet {
            active: true,
            x: 100.0,
            y: 200.0,
            vx: 300.0,
            vy: 0.0,
            life: 1.0,
            friendly: true,
            damage: 1,
            style: 0,
            pierce: 0,
            element: Element::None,
            potency: 0,
        };
        bend_toward(&mut behind, &[(-40.0, 200.0)], 1.0 / 60.0);
        assert!(behind.vx > 0.0 && behind.vy.abs() < 0.01);
    }

    #[test]
    fn last_wave_adds_an_elite_escort() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.wave = game.wave_total - 1;
        game.start_wave();
        assert_eq!(game.wave, game.wave_total);
        assert_eq!(game.enemies.len(), WAVE_SIZE + ELITES_IN_LAST_WAVE);
        assert_eq!(game.enemies.iter().filter(|e| e.elite).count(), ELITES_IN_LAST_WAVE);
        for enemy in &game.enemies {
            assert!(enemy.rect.w > 0.0 && enemy.rect.h > 0.0);
            // Nothing may spawn off the screen.
            assert!(enemy.rect.x >= 0.0 && enemy.rect.x + enemy.rect.w <= WORLD_W);
            assert!(enemy.rect.y >= 0.0);
        }
    }

    #[test]
    fn a_monster_fires_only_once_it_is_close() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();

        // Across the room the trigger stays cold: nothing arrives from the
        // half of the level the camera is not showing.
        let px = game.player.rect.x;
        let far_x = if px < WORLD_W * 0.5 { WORLD_W - 90.0 } else { 30.0 };
        let mut far = Enemy::new(EnemyKind::Drone, far_x, 300.0, 0);
        far.fire_timer = 0.01;
        game.enemies.push(far);
        // Step the enemy AI alone: a full `update` would notice the emptied
        // room and deal the next wave on top of this test.
        for _ in 0..30 {
            game.update_enemies(1.0 / 60.0);
        }
        assert!(
            !game.bullets.iter().any(|bullet| bullet.active && !bullet.friendly),
            "a monster opened fire from outside {} px",
            FIRE_RANGE
        );

        // Up close the same monster is a threat, and its first shot comes
        // after a short tell rather than on the frame it enters range.
        game.enemies.clear();
        game.bullets.clear();
        let near_x = (px + 110.0).min(WORLD_W - 40.0);
        let mut near = Enemy::new(EnemyKind::Drone, near_x, 300.0, 0);
        near.fire_timer = 0.01;
        game.enemies.push(near);
        let mut fired = false;
        for _ in 0..40 {
            game.update_enemies(1.0 / 60.0);
            if game.bullets.iter().any(|bullet| bullet.active && !bullet.friendly) {
                fired = true;
                break;
            }
        }
        assert!(fired, "a monster in range never fired");
    }

    #[test]
    fn kill_chain_builds_and_expires() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        for _ in 0..3 {
            game.register_kill(120.0, 400.0, false, None);
        }
        assert_eq!(game.combo, 3);
        assert_eq!(game.best_combo, 3);
        assert!(game.combo_timer > 0.0);
        // A chain dies if nothing is killed inside the 1.8 s window.
        for _ in 0..130 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert_eq!(game.combo, 0, "chain never expired");
        assert_eq!(game.best_combo, 3, "best chain must survive the reset");
    }

    #[test]
    fn clearing_waves_and_rooms_pays_echoes() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let start = game.bonus_echoes;
        let mut guard = 0;
        while !game.room_cleared && guard < 400 {
            for enemy in &mut game.enemies {
                enemy.hp = 0;
            }
            game.update(1.0 / 30.0, InputState::default());
            guard += 1;
        }
        assert!(game.room_cleared);
        // One payout per wave plus the room bonus.
        assert!(game.bonus_echoes >= start + WAVE_CLEAR_BONUS + ROOM_CLEAR_BONUS);
    }

    #[test]
    fn rank_rewards_clean_runs() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.kills = 20;
        game.rooms_cleared = MAX_ROOMS_PER_RUN as usize;
        game.best_combo = 12;
        game.no_hit = true;
        assert_eq!(game.rank(), "A");
        game.no_hit = false;
        assert_eq!(game.rank(), "B");
        game.kills = 60;
        game.best_combo = 40;
        game.no_hit = true;
        assert_eq!(game.rank(), "S");
    }

    #[test]
    fn nearby_loot_is_pulled_in() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.drops.clear();
        let px = game.player.rect.x + game.player.rect.w / 2.0;
        game.drops.push(Drop::new(DropKind::Shard, px + 34.0, 380.0));
        let before = game.drops[0].rect.x;
        game.update(1.0 / 60.0, InputState::default());
        assert!(
            game.drops[0].rect.x < before,
            "loot inside the magnet radius must slide toward the player"
        );
    }

    #[test]
    fn every_drop_has_a_home() {
        for kind in DropKind::ALL {
            assert!(!kind.label().is_empty());
            let listed = NORMAL_DROPS.contains(&kind) || ELITE_DROPS.contains(&kind);
            assert!(listed, "{} never drops from anything", kind.label());
        }
        assert_eq!(crate::actor_frames::ENEMY_NAMES.len(), crate::actor_frames::ENEMY_COUNT);
    }

    #[test]
    fn drops_apply_their_effect_once() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();

        // Medkit heals, but never past the cap.
        game.player.hp = 1;
        game.apply_drop(DropKind::Medkit, 100.0, 400.0);
        assert_eq!(game.player.hp, 3);
        game.apply_drop(DropKind::Medkit, 100.0, 400.0);
        assert_eq!(game.player.hp, game.player.max_hp);

        // Shard pays echoes, card pays damage, cell pays shield.
        let echoes = game.echoes_gained;
        game.apply_drop(DropKind::Shard, 100.0, 400.0);
        assert_eq!(game.echoes_gained, echoes + 3);
        let damage = game.player.damage;
        game.apply_drop(DropKind::Card, 100.0, 400.0);
        assert_eq!(game.player.damage, damage + 1);
        let shield = game.player.shield;
        game.apply_drop(DropKind::Cell, 100.0, 400.0);
        assert_eq!(game.player.shield, shield + 2);

        // Pad clears both cooldowns.
        game.player.skill_cd = 5.0;
        game.player.dash_cd = 3.0;
        game.apply_drop(DropKind::Pad, 100.0, 400.0);
        assert_eq!(game.player.skill_cd, 0.0);
        assert_eq!(game.player.dash_cd, 0.0);

        // Meltdown hurts the room.
        game.start_wave();
        let before: Vec<i32> = game.enemies.iter().map(|e| e.hp).collect();
        game.apply_drop(DropKind::Meltdown, 100.0, 400.0);
        for (enemy, hp) in game.enemies.iter().zip(before) {
            assert_eq!(enemy.hp, hp - 2);
        }
    }

    #[test]
    fn drops_are_capped_on_the_floor() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.drops.clear();
        // Force the roll to always succeed by asking for elites repeatedly.
        for i in 0..40 {
            game.roll_drop(200.0 + i as f32, 300.0, true);
        }
        let live = game.drops.iter().filter(|d| d.active).count();
        assert!(live <= MAX_DROPS, "floor littered with {} drops", live);
        assert!(live > 0, "elites must always pay out");
    }

    #[test]
    fn rect_overlap_is_symmetric() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert!(a.overlaps(b) && b.overlaps(a));
    }

    #[test]
    fn sixty_cards_are_all_cards_have_text_and_cover_every_family() {
        assert_eq!(BoonKind::ALL.len(), 60);
        for (index, kind) in BoonKind::ALL.iter().enumerate() {
            assert_eq!(kind.index(), index, "table drifted at {}", index);
            let spec = kind.spec();
            assert!(!spec.label.is_empty(), "card {} has no label", index);
            assert!(!spec.detail.is_empty(), "card {} has no rule line", index);
            assert!(!spec.flavour.is_empty(), "card {} has no flavour", index);
            assert!(spec.potency > 0.0, "card {} has no effect", index);
            assert!(spec.max >= 2, "card {} cannot stack", index);
        }
        for family in [
            BoonFamily::Power,
            BoonFamily::Rapid,
            BoonFamily::Split,
            BoonFamily::Pierce,
            BoonFamily::Crit,
            BoonFamily::Leech,
            BoonFamily::Aegis,
            BoonFamily::Sprint,
        ] {
            let count = BOONS.iter().filter(|spec| spec.family == family).count();
            assert!(count >= 6, "family has only {} cards", count);
        }
    }

    #[test]
    fn family_points_follow_each_cards_potency() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        for kind in &BoonKind::ALL {
            game.boons[kind.index()] = 0;
        }
        assert_eq!(game.boon_family(BoonFamily::Power), 0.0);
        // 弹芯超载: 1 point per level, 钨钢弹芯: half a point per level.
        game.boons[BoonKind::Overcharge.index()] = 2;
        game.boons[BoonKind::Tungsten.index()] = 3;
        assert_eq!(game.boon_family(BoonFamily::Power), 3.5);
        assert_eq!(game.boon_family(BoonFamily::Rapid), 0.0);
    }

    #[test]
    fn a_weak_card_and_a_strong_card_are_not_the_same_buff() {
        let mut weak = Game::new(SaveData::default());
        weak.start_run();
        weak.boons = [0; BOON_COUNT];
        weak.boons[BoonKind::Tungsten.index()] = 4;
        let mut strong = Game::new(SaveData::default());
        strong.start_run();
        strong.boons = [0; BOON_COUNT];
        strong.boons[BoonKind::Shaped.index()] = 2;
        assert_eq!(weak.boon_family(BoonFamily::Power), 2.0);
        assert_eq!(strong.boon_family(BoonFamily::Power), 4.0);
    }

    #[test]
    fn every_card_can_be_offered() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let mut seen = vec![false; BOON_COUNT];
        // The offer pool has no weights, so repeated rolls must eventually
        // surface every card unless one is stuck at max.
        for _ in 0..900 {
            game.roll_boons();
            for kind in &game.boon_choices {
                seen[kind.index()] = true;
            }
        }
        for (index, found) in seen.iter().enumerate() {
            assert!(*found, "card {} can never be offered", index);
        }
    }

    #[test]
    fn boot_hands_over_to_the_title_on_its_own() {
        let mut game = Game::new(SaveData::default());
        assert_eq!(game.scene, Scene::Boot);
        let step = 1.0 / 60.0;
        for _ in 0..((BOOT_LEN / step) as usize + 8) {
            game.update(step, InputState::default());
        }
        assert_eq!(game.scene, Scene::Title);
    }

    #[test]
    fn confirm_skips_the_boot_animation() {
        let mut game = Game::new(SaveData::default());
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Title);
    }

    #[test]
    fn title_opens_the_shelter_and_the_save_board() {
        let confirm = InputState {
            confirm: true,
            interact: true,
            ..InputState::default()
        };
        let mut game = Game::new(SaveData::default());
        game.scene = Scene::Title;
        game.title_cursor = 0;
        game.update(1.0 / 60.0, confirm);
        assert_eq!(game.scene, Scene::Station);
        assert_eq!(game.panel, Panel::None);

        game.scene = Scene::Title;
        game.title_cursor = 1;
        game.update(1.0 / 60.0, confirm);
        assert_eq!(game.panel, Panel::Save);
        assert_eq!(game.panel_origin, Scene::Title);

        // Back closes the board and leaves the title underneath untouched.
        game.update(
            1.0 / 60.0,
            InputState {
                pause: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.panel, Panel::None);
        assert_eq!(game.scene, Scene::Title);
    }

    #[test]
    fn shelter_stalls_open_their_own_terminals() {
        let confirm = InputState {
            confirm: true,
            interact: true,
            ..InputState::default()
        };
        let mut game = Game::new(SaveData::default());
        game.scene = Scene::Station;
        for (focus, panel) in [
            (0, Panel::Map),
            (1, Panel::Roster),
            (2, Panel::Talents),
            (3, Panel::Market),
            (4, Panel::Save),
            (5, Panel::Options),
        ] {
            // 走到这一家柜台前再按 A；站在别处按 A 已经由自由走动那条测试
            // 证明不会弹出任何东西。
            game.hub_x = hub_stall_spot(focus);
            game.hub_vx = 0.0;
            game.update(1.0 / 60.0, confirm);
            assert_eq!(game.panel, panel, "stall {focus}");
            assert_eq!(game.panel_origin, Scene::Station);
            game.close_panel();
        }
        // The hub is reached from the title, and Start walks back out to it.
        game.update(
            1.0 / 60.0,
            InputState {
                pause: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Title);
    }

    #[test]
    fn a_keeper_bows_once_when_the_hero_walks_up() {
        let mut game = Game::new(SaveData::default());
        game.scene = Scene::Title;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Station);
        assert_eq!(game.hub_near_stall(), Some(0));
        assert!(game.hub_greet_t > 0.0, "arriving starts the first bow");

        // 走到下一家摊位跟前，那家的摊主才起身行礼；路上经过的摊位不算。
        game.hub_greet_t = 0.0;
        let mut frames = 0;
        while game.hub_near_stall() != Some(1) && frames < 400 {
            game.update(
                1.0 / 60.0,
                InputState {
                    right: true,
                    ..InputState::default()
                },
            );
            frames += 1;
        }
        assert_eq!(game.hub_near_stall(), Some(1));
        assert_eq!(game.hub_focus, 1);
        assert!(game.hub_greet_t > 0.0, "a new stall bows again");

        // And it ends on its own: standing still must not loop the bow.
        for _ in 0..(HUB_GREET_LEN * 60.0) as usize + 2 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert_eq!(game.hub_greet_t, 0.0);
    }

    #[test]
    fn shelter_kits_are_spent_at_the_start_of_a_run() {
        let mut save = SaveData::default();
        save.kit_shield = 1;
        save.kit_coins = 2;
        save.kit_health = 1;
        let mut game = Game::new(save);
        game.scene = Scene::Station;
        game.hub_x = hub_stall_spot(0);
        let confirm = InputState {
            confirm: true,
            interact: true,
            ..InputState::default()
        };
        game.update(1.0 / 60.0, confirm); // opens 地图
        assert_eq!(game.panel, Panel::Map);
        let cap = game.player.shield_cap;
        game.update(1.0 / 60.0, confirm); // 出发
        assert_eq!(game.scene, Scene::Combat);
        assert_eq!(game.player.shield_cap, cap + 1);
        assert_eq!(game.coins, 30);
        assert_eq!(game.save.kit_shield, 0);
        assert_eq!(game.save.kit_coins, 0);
        assert_eq!(game.save.kit_health, 0);
        assert!(game.save_dirty);
    }

    #[test]
    fn market_stock_stops_at_the_cap_and_charges_echoes() {
        let mut save = SaveData::default();
        save.echoes = 500;
        let mut game = Game::new(save);
        for _ in 0..5 {
            game.buy_kit(0);
        }
        assert_eq!(game.save.kit_shield, KIT_STOCK_MAX);
        assert_eq!(game.save.echoes, 500 - kit_cost(0) * KIT_STOCK_MAX);
        assert!(game.toast_timer > 0.0);
    }

    #[test]
    fn machine_settings_survive_a_progress_wipe() {
        let mut save = SaveData::default();
        save.echoes = 40;
        save.vitality = 2;
        let mut game = Game::new(save);
        game.cycle_fps();
        game.toggle_shake();
        game.toggle_weather();
        assert_eq!(game.save.fps, 120);
        assert!(!game.save.shake);
        assert!(!game.save.weather);

        game.reset_progress();
        assert_eq!(game.save.echoes, 0);
        assert_eq!(game.save.vitality, 0);
        assert_eq!(game.save.fps, 120);
        assert!(!game.save.shake);
        assert!(!game.save.weather);
        assert_eq!(game.player.max_hp, 5);
    }

    #[test]
    fn every_stall_is_answered_by_a_vendor() {
        use crate::vendor_frames::{VENDORS, VENDOR_COUNT, VENDOR_NAMES};
        // One keeper per counter: the hub offers six faces, not six signs.
        assert_eq!(VENDOR_COUNT, HUB_STATIONS.len());
        assert_eq!(VENDOR_NAMES.len(), VENDOR_COUNT);
        for sheet in VENDORS.iter() {
            assert!(sheet.frame_w > 0.0 && sheet.frame_h > 0.0);
            assert!(sheet.anchor_y > 0.0 && sheet.anchor_y <= sheet.frame_h);
            // Idle while the hero is away, greeting while the hero stands here.
            assert_eq!(sheet.track("idle").count, 4);
            assert_eq!(sheet.track("greet").count, 4);
            // Tracks must tile the sheet from frame zero, or the frame table
            // in vendor_frames.rs and the packed PNG drift apart.
            let mut cursor = 0u16;
            for track in sheet.tracks {
                assert_eq!(track.start, cursor);
                cursor += track.count;
            }
        }
    }
    /// An elite with a affix, placed on the floor and ready to act.
    fn affixed(kind: EnemyKind, affix: EliteAffix, x: f32) -> Enemy {
        let mut enemy = Enemy::new(kind, x, FLOOR_Y, 0);
        enemy.make_elite(affix);
        enemy.spawn_fx = 0.0;
        enemy
    }

    #[test]
    fn an_elite_pack_deals_every_affix_once() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.node_kind = NodeKind::Elite;
        game.enemies.clear();
        game.spawn_elite_pack();
        let affixes: Vec<EliteAffix> = game
            .enemies
            .iter()
            .filter(|enemy| enemy.elite)
            .filter_map(|enemy| enemy.affix)
            .collect();
        assert_eq!(
            affixes.len(),
            ELITE_PACK,
            "every elite in the pack is affixed"
        );
        for (i, affix) in affixes.iter().enumerate() {
            assert!(
                !affixes[..i].contains(affix),
                "a pack must not deal the same affix twice"
            );
        }
    }

    #[test]
    fn aegis_cells_eat_whole_hits_until_they_break() {
        let mut guard = affixed(EnemyKind::Cleaner, EliteAffix::Aegis, 100.0);
        let full = guard.hp;
        for _ in 0..AFFIX_GUARD_CELLS {
            guard.take_hit(3);
        }
        assert_eq!(guard.hp, full, "a guarded hit must not reach the body");
        assert_eq!(guard.affix_guard, 0);
        // The next hit lands in full, so the guard is a delay, not armour.
        guard.take_hit(3);
        assert_eq!(guard.hp, full - 3);
    }

    #[test]
    fn an_aegis_cell_grows_back_after_a_pause() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let mut elite = affixed(EnemyKind::Cleaner, EliteAffix::Aegis, 200.0);
        elite.take_hit(1);
        assert_eq!(elite.affix_guard, AFFIX_GUARD_CELLS - 1);
        game.enemies = vec![elite];
        game.update_enemies(AFFIX_GUARD_REGEN + 0.1);
        assert_eq!(game.enemies[0].affix_guard, AFFIX_GUARD_CELLS);
    }

    #[test]
    fn a_split_elite_leaves_two_children() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        let elite = affixed(EnemyKind::Cleaner, EliteAffix::Split, 300.0);
        let parent = elite.max_hp;
        game.resolve_kill(&elite);
        let children: Vec<&Enemy> = game.enemies.iter().filter(|enemy| !enemy.elite).collect();
        assert_eq!(children.len(), 2, "one body becomes two");
        for child in children {
            assert!(child.max_hp < parent, "a child is smaller than its parent");
            assert!(child.max_hp > 1);
            assert_eq!(child.affix, None);
        }
    }

    #[test]
    fn a_burst_elite_leaves_a_ring_of_shots() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.bullets.clear();
        let elite = affixed(EnemyKind::Maw, EliteAffix::Burst, 300.0);
        game.resolve_kill(&elite);
        let hostile = game
            .bullets
            .iter()
            .filter(|bullet| bullet.active && !bullet.friendly)
            .count();
        assert!(
            hostile >= AFFIX_BURST_SHOTS,
            "the ring should land as live shots, got {hostile}"
        );
    }

    #[test]
    fn a_caller_elite_brings_in_help() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let mut elite = affixed(EnemyKind::Orb, EliteAffix::Caller, 250.0);
        elite.affix_timer = 0.01;
        game.enemies = vec![elite];
        let before = game.enemies.len();
        game.update_enemies(0.05);
        assert!(game.enemies.len() > before, "the caller should have summoned");
        assert!(
            game.enemies.iter().any(|enemy| !enemy.elite),
            "what it calls in is an ordinary monster"
        );
    }

    #[test]
    fn an_affixed_elite_pays_more_than_a_plain_one() {
        let mut plain = Game::new(SaveData::default());
        plain.start_run();
        plain.coins = 0;
        plain.register_kill(100.0, 400.0, true, None);
        let mut affixed_kill = Game::new(SaveData::default());
        affixed_kill.start_run();
        affixed_kill.coins = 0;
        affixed_kill.register_kill(100.0, 400.0, true, Some(EliteAffix::Aegis));
        assert_eq!(plain.coins, ELITE_COINS);
        assert_eq!(affixed_kill.coins, ELITE_COINS + AFFIX_COINS);
    }

    #[test]
    fn a_finished_run_lights_the_first_lamp() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        assert!(!game.lamp_lit(0));
        game.finish_run(true);
        assert!(game.lamp_lit(0), "完成一局就该点亮初灯");
        assert_eq!(game.save.lamps & LAMPS[0].bit, LAMPS[0].bit);
    }

    #[test]
    fn lamps_read_the_run_that_earned_them() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.run_swaps = 8;
        game.best_combo = 20;
        game.bosses_beaten = 3;
        game.echoes_gained = 800;
        game.sync_lamps();
        for i in [3, 4, 5, 6] {
            assert!(game.lamp_lit(i), "灯 {} 该亮", i);
        }
        // 条件不满足的位不会被顺手写进去。
        assert!(!game.lamp_lit(1));
    }

    #[test]
    fn the_cabinet_lights_its_long_lamps_from_the_save() {
        let mut save = SaveData::default();
        save.archives = (1u32 << NODE_COUNT) - 1;
        save.endings = ENDING_SEAL | ENDING_TAKE | ENDING_WALKER;
        let mut game = Game::new(save);
        game.sync_lamps();
        assert!(game.lamp_lit(1), "七章齐");
        assert!(game.lamp_lit(2), "三答齐");
        assert!(game.lamp_lit(7), "行者");
        assert_eq!(game.save.lamps.count_ones(), 3);
    }

    #[test]
    fn a_lit_lamp_stays_lit_across_runs() {
        let mut save = SaveData::default();
        save.lamps = LAMPS[5].bit;
        let mut game = Game::new(save);
        game.start_run();
        assert!(game.lamp_lit(5), "开一局不会把灯吹灭");
        assert_eq!(game.run_swaps, 0, "换枪计数按局清零");
    }

    #[test]
    fn the_cabinet_has_a_row_for_each_page() {
        let mut game = Game::new(SaveData::default());
        game.open_panel(Panel::Save, Scene::Station);
        assert_eq!(game.panel_rows(), NODE_COUNT);
        game.panel_page = 1;
        assert_eq!(game.panel_rows(), LAMP_COUNT);
        game.panel_page = 2;
        assert_eq!(game.panel_rows(), 2);
    }

    #[test]
    fn squad_marks_name_each_affix_once_in_table_order() {
        let marks = squad_marks(&[
            affixed(EnemyKind::Orb, EliteAffix::Burst, 100.0),
            affixed(EnemyKind::Maw, EliteAffix::Aegis, 200.0),
            affixed(EnemyKind::Drone, EliteAffix::Aegis, 300.0),
        ]);
        assert_eq!(marks, "护壁/爆裂");
        assert_eq!(squad_marks(&[]), "");
    }

    #[test]
    fn the_shelter_board_promises_the_run_it_hands_over() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // Back at the shelter, which is where the next run is planned.
        game.scene = Scene::Settlement;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Station);
        // 基地的板上只承诺三件事：终章的区主、它的配色、精英房的词缀。
        // 房间图是进门才长的，所以没有"这条路线"可答应。
        let promised = (game.boss, game.boss_variant, game.elite_marks);
        game.start_run();
        assert_eq!(game.boss, promised.0, "the board named the wrong boss");
        assert_eq!(game.boss_variant, promised.1, "the board named the wrong palette");
        assert_eq!(game.elite_marks, promised.2);
    }

    #[test]
    fn walking_out_to_the_title_does_not_reroll_the_plan() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.scene = Scene::Settlement;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        let boss = game.boss;
        let marks = game.elite_marks;
        // Shelter -> title -> shelter, which must not be a free reroll.
        game.update(
            1.0 / 60.0,
            InputState {
                pause: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Title);
        game.title_cursor = 0;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Station);
        assert_eq!(game.boss, boss);
        assert_eq!(game.elite_marks, marks);
    }

    #[test]
    fn a_second_run_grows_a_fresh_floor() {
        // 每一局都从一张新长出来的第一层开始：走完一局回基地再出发，
        // 手里的地图不能还是上一趟那张。
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let first_rooms = game.map.cells.iter().flatten().count();
        // 在图上走两步，把这一局的第一层走旧。
        clear_to_the_exit(&mut game);
        use_any_door(&mut game);
        game.scene = Scene::Settlement;
        game.update(
            1.0 / 60.0,
            InputState {
                confirm: true,
                interact: true,
                ..InputState::default()
            },
        );
        assert_eq!(game.scene, Scene::Station);
        game.start_run();
        assert_eq!(game.node_index, 0, "a new run starts on the first floor");
        assert_eq!(game.cell, game.map.start);
        assert!(
            game.map.cells.iter().flatten().count() >= 1,
            "the new run did not grow a floor"
        );
        assert!(first_rooms >= 1);
    }

    fn boss_game() -> Game {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        // Pin the script: the omen tests measure cadence, and 霜刃 teleports
        // the anchor around, which would drown the numbers they assert on.
        game.boss = BossKind::Bell;
        game.load_floor(NODE_COUNT - 1, NodeKind::Boss);
        game.enemies.retain(|enemy| enemy.is_boss());
        if let Some(boss) = game.enemies.first_mut() {
            boss.spawn_fx = 0.0;
        }
        game.bullets.clear();
        game
    }

    #[test]
    fn the_boss_roars_once_when_it_reaches_half_health() {
        let mut game = boss_game();
        let full = game.enemies[0].max_hp;
        game.enemies[0].hp = full / 2;
        game.update_enemies(1.0 / 60.0);
        assert!(game.enemies[0].boss_broken, "half health has to be announced");
        assert!(game.enemies[0].boss_break > 0.0);
        assert!(game.enemies[0].boss_timer > 0.0, "the roar holds the cast pose");

        game.update_enemies(BOSS_BREAK_TIME + 0.05);
        assert!(game.enemies[0].boss_break <= 0.0);
        assert_eq!(game.enemies[0].hp, full / 2, "the roar is not a damage phase");

        // Dropping further must not roll the beat again.
        game.enemies[0].hp = 3;
        game.update_enemies(1.0 / 60.0);
        assert!(game.enemies[0].boss_break <= 0.0, "the roar happens once");
    }

    #[test]
    fn the_boss_roar_clears_the_field_and_calls_help() {
        let mut game = boss_game();
        let boss_max = game.enemies[0].max_hp;
        for k in 0..12 {
            game.spawn_bullet(
                300.0 + k as f32 * 4.0,
                220.0,
                0.0,
                0.0,
                false,
                1,
                ENEMY_STYLE,
                0,
            );
        }
        game.enemies[0].hp = boss_max / 2;
        game.update_enemies(1.0 / 60.0);
        assert!(
            game.bullets.iter().all(|bullet| bullet.friendly || !bullet.active),
            "the roar clears the wall the player was dodging"
        );
        let help = game.enemies.iter().filter(|enemy| !enemy.is_boss()).count();
        assert_eq!(help, 2, "and calls two bodies in while the screen resets");
    }

    #[test]
    fn the_boss_waits_out_its_roar_before_firing_again() {
        let mut game = boss_game();
        let boss_max = game.enemies[0].max_hp;
        game.enemies[0].hp = boss_max / 2;
        game.enemies[0].fire_timer = 0.01;
        game.update_enemies(1.0 / 60.0);
        // The pattern that was about to land is cancelled by the roar.
        assert!(game.enemies[0].boss_break > 0.0);
        assert_eq!(game.enemies[0].boss_timer, game.enemies[0].boss_break);
        game.update_enemies(BOSS_BREAK_TIME + 0.02);
        assert!(
            (game.enemies[0].fire_timer - BOSS_BREAK_RECOVER).abs() < 0.05,
            "the second half opens with the grace window, got {}",
            game.enemies[0].fire_timer
        );
    }

    fn boss_with(omen: BossOmen) -> Game {
        let mut game = boss_game();
        game.boss_omen = omen;
        game
    }

    /// Walk the boss up to the release of its first pattern.
    fn first_volley(game: &mut Game) {
        game.enemies[0].fire_timer = 0.01;
        game.update_enemies(0.02);
        game.update_enemies(1.0);
    }

    fn hostile_shots(game: &Game) -> usize {
        game.bullets
            .iter()
            .filter(|bullet| bullet.active && !bullet.friendly)
            .count()
    }

    #[test]
    fn every_omen_is_dealt_with_the_plan_and_survives_the_start() {
        let mut game = Game::new(SaveData::default());
        let mut seen = [false; BossOmen::ALL.len()];
        for _ in 0..200 {
            game.plan_run();
            let planned = game.boss_omen;
            game.start_run();
            assert_eq!(game.boss_omen, planned, "the plan is what the run walks");
            let slot = BossOmen::ALL.iter().position(|omen| *omen == planned);
            seen[slot.expect("a dealt omen is always in the table")] = true;
        }
        assert!(
            seen.iter().all(|&hit| hit),
            "all four omens have to come up: {seen:?}"
        );
    }

    #[test]
    fn the_boss_door_names_the_omen_it_will_play() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.load_floor(NODE_COUNT - 1, NodeKind::Boss);
        assert!(
            game.toast.contains(game.boss_omen.label()),
            "the door has to say which omen is on: {}",
            game.toast
        );
        assert!(game.toast.contains(game.boss_omen.note()));
    }

    #[test]
    fn swift_omen_brings_the_pattern_around_sooner() {
        let mut game = boss_with(BossOmen::Swift);
        first_volley(&mut game);
        let swift = game.enemies[0].fire_timer;
        assert!(
            (swift - 1.75 * OMEN_SWIFT).abs() < 0.02,
            "the gap has to shrink by the omen factor, got {swift}"
        );

        let mut plain = boss_with(BossOmen::Roam);
        first_volley(&mut plain);
        assert!(
            swift < plain.enemies[0].fire_timer - 0.2,
            "swift {} is not faster than plain {}",
            swift,
            plain.enemies[0].fire_timer
        );
    }

    #[test]
    fn echo_omen_owes_a_second_volley() {
        let mut game = boss_with(BossOmen::Echo);
        first_volley(&mut game);
        let first = hostile_shots(&game);
        assert!(first > 0);
        assert!(
            (game.enemies[0].boss_timer - OMEN_ECHO_DELAY).abs() < 0.001,
            "the second volley is queued, not simultaneous"
        );

        game.update_enemies(OMEN_ECHO_DELAY + 0.01);
        let second = hostile_shots(&game);
        assert!(
            second > first,
            "the same pattern lands twice: {first} then {second}"
        );
        assert!(!game.enemies[0].echo_wait, "one echo per pattern, not a loop");
        assert!(
            game.enemies[0].fire_timer > 0.0,
            "the cycle only resumes after the echo"
        );
    }

    #[test]
    fn swarm_omen_walks_a_body_in_on_its_own_timer() {
        let mut game = boss_with(BossOmen::Swarm);
        assert_eq!(game.enemies.len(), 1);
        game.update_enemies(OMEN_SWARM_FIRST - 0.2);
        assert_eq!(game.enemies.len(), 1, "the first body is not instant");
        game.update_enemies(0.3);
        assert_eq!(
            game.enemies.iter().filter(|enemy| !enemy.is_boss()).count(),
            1
        );
        game.update_enemies(OMEN_SWARM_PERIOD + 0.1);
        assert_eq!(
            game.enemies.iter().filter(|enemy| !enemy.is_boss()).count(),
            2,
            "the clock is independent of the script"
        );
    }

    #[test]
    fn roam_omen_takes_the_anchor_away() {
        let mut game = boss_with(BossOmen::Roam);
        let anchor = game.enemies[0].home_x;
        game.player.rect.x = 80.0;
        for _ in 0..60 {
            game.update_enemies(1.0 / 60.0);
        }
        assert!(
            game.enemies[0].home_x < anchor - 20.0,
            "the boss should walk after the player: {} from {}",
            game.enemies[0].home_x,
            anchor
        );

        // A boss without the omen keeps its patch no matter where the player
        // stands; the omen has to be the only thing moving the anchor.
        let mut still = boss_with(BossOmen::Swift);
        let anchor = still.enemies[0].home_x;
        still.player.rect.x = 80.0;
        for _ in 0..60 {
            still.update_enemies(1.0 / 60.0);
        }
        assert!((still.enemies[0].home_x - anchor).abs() < 1.0);
    }

    #[test]
    fn the_elite_bounty_deals_three_different_affixes() {
        for _ in 0..24 {
            let mut game = Game::new(SaveData::default());
            game.start_run();
            let marks = game.elite_marks;
            for (index, affix) in marks.iter().enumerate() {
                assert!(
                    !marks[..index].contains(affix),
                    "a pack is three different questions, got {:?}",
                    marks
                );
            }
        }
    }

    #[test]
    fn the_elite_node_fields_exactly_the_bounty_it_advertised() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let mut promised = game.elite_marks.to_vec();
        game.load_floor(NODE_COUNT - 2, NodeKind::Elite);
        let mut fielded: Vec<EliteAffix> = game
            .enemies
            .iter()
            .filter(|enemy| enemy.elite)
            .filter_map(|enemy| enemy.affix)
            .collect();
        assert_eq!(fielded.len(), ELITE_PACK);
        promised.sort_by_key(|affix| affix.index());
        fielded.sort_by_key(|affix| affix.index());
        assert_eq!(fielded, promised, "the room delivers what the card sold");
    }

    // ---- 增幅族里程碑 ----

    #[test]
    fn a_family_opens_its_two_tiers_at_three_and_seven_points() {
        let mut game = Game::new(SaveData::default());
        assert_eq!(game.family_tier(BoonFamily::Power), 0);
        // 弹芯超载 is worth one point a level.
        game.boons[BoonKind::Overcharge.index()] = 2;
        assert_eq!(game.family_tier(BoonFamily::Power), 0, "two points is short");
        assert_eq!(game.family_next(BoonFamily::Power).unwrap().0.need, 3);

        game.boons[BoonKind::Overcharge.index()] = 3;
        assert_eq!(game.family_tier(BoonFamily::Power), 1);

        // 钨钢弹芯 pays half a point, so five levels on top of a maxed 弹芯超载
        // finish the second step.
        game.boons[BoonKind::Overcharge.index()] = 5;
        game.boons[BoonKind::Tungsten.index()] = 4;
        assert_eq!(game.family_tier(BoonFamily::Power), 2);
        assert!(game.family_next(BoonFamily::Power).is_none());
    }

    #[test]
    fn every_family_has_two_milestones_in_order() {
        for family in BoonFamily::ALL {
            let steps = family.milestones();
            assert_eq!(steps[0].need, FAMILY_STEPS[0]);
            assert_eq!(steps[1].need, FAMILY_STEPS[1]);
            assert!(!family.label().is_empty());
            assert!(!steps[0].label.is_empty() && !steps[1].label.is_empty());
            assert_ne!(steps[0].label, steps[1].label);
        }
    }

    #[test]
    fn split_tier_fires_one_more_round() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        game.player.fire_cd = 0.0;
        game.fire_weapon(InputState {
            fire: true,
            right: true,
            ..InputState::default()
        });
        let plain = game.bullets.iter().filter(|bullet| bullet.active).count();
        assert_eq!(plain, 1, "a pulse pistol fires one round");

        game.bullets.clear();
        // 分裂矩阵: three levels, one point each — that is both the three points
        // of spread and the tier that adds one more body.
        game.boons[BoonKind::SplitMatrix.index()] = 3;
        game.player.fire_cd = 0.0;
        game.fire_weapon(InputState {
            fire: true,
            right: true,
            ..InputState::default()
        });
        let split = game.bullets.iter().filter(|bullet| bullet.active).count();
        assert_eq!(
            split,
            plain + 3 /* points */ + 1, /* 多膛并联 */
            "多膛并联 adds a body on top of what the points already buy"
        );
    }

    #[test]
    fn pierce_tier_buys_an_extra_body() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.bullets.clear();
        game.boons[BoonKind::PierceProtocol.index()] = 3;
        game.player.fire_cd = 0.0;
        game.fire_weapon(InputState {
            fire: true,
            right: true,
            ..InputState::default()
        });
        let shot = game.bullets.iter().find(|bullet| bullet.active).unwrap();
        assert_eq!(shot.pierce, 4, "three points of pierce, plus the tier");
    }

    #[test]
    fn power_tier_shoves_the_body_it_hits() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.bullets.clear();
        // Seven points: both 火力 steps are open.
        game.boons[BoonKind::Overcharge.index()] = 5;
        game.boons[BoonKind::Tungsten.index()] = 4;
        game.enemies.push(Enemy::new(EnemyKind::Cleaner, 300.0, FLOOR_Y, 0));
        let before = game.enemies[0].rect.x;
        // Aim from the hero's left so the shot travels right and the body is
        // pushed away from the hero, not toward it.
        game.spawn_bullet(230.0, game.enemies[0].rect.y + 10.0, 420.0, 0.0, true, 1, 0, 0);
        for _ in 0..10 {
            game.update(1.0 / 60.0, InputState::default());
        }
        assert!(
            game.enemies[0].rect.x > before,
            "震爆弹头 should push the body away, {} -> {}",
            before,
            game.enemies[0].rect.x
        );
    }

    #[test]
    fn aegis_tier_regrows_one_cell_every_nine_seconds() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.boons[BoonKind::ShieldMatrix.index()] = 4;
        game.boons[BoonKind::EnergyBarrier.index()] = 3;
        assert_eq!(game.family_tier(BoonFamily::Aegis), 2, "seven points");
        game.player.shield = 0;
        game.player.hp = game.player.max_hp;
        for _ in 0..600 {
            // Keep the room empty: this test is about the clock, not a fight.
            game.enemies.clear();
            game.update(1.0 / 60.0, InputState::default());
        }
        assert_eq!(game.player.shield, 1, "ten seconds, one cell back");
    }

    #[test]
    fn aegis_tier_clears_the_volley_when_the_shield_breaks() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.enemies.clear();
        game.boons[BoonKind::ShieldMatrix.index()] = 3;
        game.player.shield = 1;
        game.player.invuln = 0.0;
        // One round about to land, well inside the 160 px sweep.
        game.bullets.clear();
        game.spawn_bullet(
            game.player.rect.x + 30.0,
            game.player.rect.y + 10.0,
            -80.0,
            0.0,
            false,
            1,
            0,
            0,
        );
        game.damage_player(1);
        assert_eq!(game.player.shield, 0);
        assert!(
            !game.bullets.iter().any(|bullet| bullet.active && !bullet.friendly),
            "应激立场 should have swept the incoming fire"
        );
    }

    #[test]
    fn sprint_tier_cuts_the_dash_cooldown() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        let base = game.player.dash_cd_max;
        game.boons[BoonKind::SprintFrame.index()] = 3;
        game.player.dash_cd = 0.0;
        game.update(
            1.0 / 60.0,
            InputState {
                dash: true,
                right: true,
                ..InputState::default()
            },
        );
        let set = game.player.dash_cd + 1.0 / 60.0;
        assert!(
            (set - base * 0.75).abs() < 0.02,
            "轻量骨架 should set {} instead of {}",
            base * 0.75,
            set
        );
    }

    #[test]
    fn crossing_a_threshold_announces_the_milestone() {
        let mut game = Game::new(SaveData::default());
        game.start_run();
        game.apply_boon(BoonKind::Overcharge);
        game.apply_boon(BoonKind::Overcharge);
        assert!(game.toast.contains("增幅"), "two points is a normal level");
        game.apply_boon(BoonKind::Overcharge);
        assert!(
            game.toast.contains("火力 套装"),
            "the third point unlocks 淬火弹芯, got {:?}",
            game.toast
        );
        assert!(game.toast.contains("淬火弹芯"));
    }

    /// Boot a run as a specific character.  Every character is open here: the
    /// shop gate is a meta rule, not something a mechanic test should fight.
    fn run_as(hero: usize) -> Game {
        let mut game = Game::new(SaveData::default());
        game.save.unlocked = u32::MAX;
        game.save.hero = hero;
        game.hero = hero;
        game.start_run();
        game
    }

    #[test]
    fn the_seven_heroes_do_not_share_a_sheet() {
        let mut kinds: Vec<SkillKind> = Vec::new();
        for (i, spec) in HEROES.iter().enumerate() {
            assert_eq!(spec.id, i, "sheet order is the index");
            assert!(spec.cd >= 10.0, "{} has a real cooldown", spec.skill);
            assert!(!spec.passive.is_empty() && !spec.passive_desc.is_empty());
            assert!(!spec.skill.is_empty() && !spec.skill_desc.is_empty());
            assert!(
                !kinds.contains(&spec.kind),
                "{} reuses another hero's skill",
                spec.skill
            );
            kinds.push(spec.kind);
        }
        let free = HEROES.iter().filter(|spec| spec.unlock == 0).count();
        assert_eq!(free, 2, "two characters are open from the first boot");
    }

    #[test]
    fn a_character_is_bought_once_and_only_with_echoes() {
        let mut game = Game::new(SaveData::default());
        assert!(game.hero_unlocked(0) && game.hero_unlocked(1));
        assert!(!game.hero_unlocked(2));

        game.save.echoes = 10;
        game.unlock_hero(2);
        assert!(!game.hero_unlocked(2), "10 echoes cannot buy a 90 echo slot");
        assert_eq!(game.save.echoes, 10);

        game.save.echoes = 200;
        game.unlock_hero(2);
        assert!(game.hero_unlocked(2));
        assert_eq!(game.save.echoes, 110);
    }

    #[test]
    fn the_roster_keeps_the_pick_that_was_confirmed() {
        let mut game = Game::new(SaveData::default());
        game.save.unlocked = u32::MAX;
        game.panel = Panel::Roster;
        game.hero = 5;
        game.close_panel();
        assert_eq!(game.hero, game.save.hero, "browsing is not picking");
    }

    #[test]
    fn the_bulwark_shaves_a_point_off_every_hit() {
        let mut game = run_as(3);
        game.player.shield = 0;
        game.player.hp = 5;
        game.player.invuln = 0.0;
        game.damage_player(3);
        assert_eq!(game.player.hp, 3, "义体重甲 turns three into two");
    }

    #[test]
    fn the_ghost_survives_the_first_killing_blow_once() {
        let mut game = run_as(2);
        game.player.shield = 0;
        game.player.hp = 2;
        game.player.invuln = 0.0;
        game.damage_player(9);
        assert_eq!(game.player.hp, 1, "数字虚化 leaves one cell");
        assert!(game.phantom_used);
        assert_eq!(game.scene, Scene::Combat);

        game.player.invuln = 0.0;
        game.damage_player(9);
        assert_eq!(game.scene, Scene::Settlement, "it only pays once");
    }

    #[test]
    fn the_siphon_brings_the_loot_home() {
        let mut game = run_as(1);
        game.drops.clear();
        game.drops.push(Drop::new(DropKind::Shard, 900.0, 300.0));
        game.update(
            1.0 / 60.0,
            InputState { skill: true, ..InputState::default() },
        );
        assert!(game.haste_t > 0.0, "碎片虹吸 buys a sprint");
        assert!(
            game.drops.iter().all(|drop| !drop.active || drop.rect.x < 300.0),
            "a drop 900 px away must not still be out there"
        );
    }

    #[test]
    fn the_blink_carries_the_hero_and_opens_a_window() {
        let mut game = run_as(6);
        let before = game.player.rect.x;
        game.update(
            1.0 / 60.0,
            InputState { skill: true, right: true, ..InputState::default() },
        );
        assert!(
            game.player.rect.x > before + 100.0,
            "裂隙折跃 should clear a screen third"
        );
        assert!(game.empower_t > 0.0);
    }

    #[test]
    fn the_surge_pays_its_bill_on_the_way_out() {
        let mut game = run_as(4);
        let max_before = game.player.max_hp;
        game.player.invuln = 90.0;
        game.update(
            1.0 / 60.0,
            InputState { skill: true, ..InputState::default() },
        );
        assert!(game.surge_t > 7.0);
        for _ in 0..600 {
            game.enemies.clear();
            game.update(1.0 / 30.0, InputState::default());
        }
        assert_eq!(game.surge_t, 0.0);
        assert_eq!(game.player.max_hp, max_before - 1);
    }

    #[test]
    fn the_hunter_grows_with_the_room_and_loses_it_at_the_door() {
        let shoot = |streak: u32| {
            let mut game = run_as(5);
            game.enemies.clear();
            game.bullets.clear();
            game.kill_streak = streak;
            game.player.fire_cd = 0.0;
            game.fire_weapon(InputState {
                fire: true,
                right: true,
                ..InputState::default()
            });
            game.bullets
                .iter()
                .find(|bullet| bullet.active)
                .map(|bullet| bullet.damage)
                .unwrap_or(0)
        };
        let cold = shoot(0);
        let hot = shoot(16);
        assert!(cold > 0);
        assert_eq!(hot, cold + 2, "每 8 次击杀 is one point of damage");

        let mut game = run_as(5);
        game.kill_streak = 9;
        game.load_floor(1, NodeKind::Combat);
        assert_eq!(game.kill_streak, 0, "轮回记忆 resets at the gate");
    }

    #[test]
    fn the_scavenger_is_paid_better_for_the_same_body() {
        // The bonus lands as an extra coin on roughly two bodies in five, so
        // the check has to look at a room's worth of kills, not one.
        let haul = |hero: usize| {
            let mut game = run_as(hero);
            for _ in 0..200 {
                game.register_kill(200.0, 300.0, false, None);
            }
            game.coins
        };
        let plain = haul(0);
        let rich = haul(1);
        assert_eq!(plain, 200, "one coin a body before the bonus");
        assert!(
            rich > plain + 40,
            "数据掠夺 pays {} against {}",
            rich,
            plain
        );
    }
}
