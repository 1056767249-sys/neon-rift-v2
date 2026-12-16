//! 宠物蛋与战斗宠物 —— 霓虹深渊那套「捡蛋 → 清房孵化 → 宠物陪打 → 升级进化」。
//!
//! 这一模块只放数据和纯逻辑：蛋会不会孵、宠物几级、跟着玩家站哪里、能力多强。
//! 子弹、伤害、掉落这些要动 `Game` 的事留在 `game.rs`，美术留在 `sprites.rs`。
//! 这样孵化概率和数值都能单测，不用起窗口。

use crate::game::{BoonFamily, Rect, SCREEN_H, WORLD_W};

/// 六种宠物，每种占一个战斗职责。跟着蛋一起roll出来，孵化时揭晓。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetKind {
    /// 追踪萤：自动向最近的敌人发射跟踪弹。
    Homing,
    /// 壁垒虫：体积更大，替玩家挡下更多子弹。
    Bulwark,
    /// 拾荒蛾：拉长拾取磁吸范围。
    Magnet,
    /// 血蛭：每若干次击杀回一点血。
    Leech,
    /// 电弧精：周期性电击身边最近的敌人。
    Spark,
    /// 哨戒炮：朝玩家朝向补一发直射。
    Sentry,
}

impl PetKind {
    pub const ALL: [PetKind; 6] = [
        PetKind::Homing,
        PetKind::Bulwark,
        PetKind::Magnet,
        PetKind::Leech,
        PetKind::Spark,
        PetKind::Sentry,
    ];
    pub const COUNT: usize = 6;

    pub fn index(self) -> usize {
        match self {
            PetKind::Homing => 0,
            PetKind::Bulwark => 1,
            PetKind::Magnet => 2,
            PetKind::Leech => 3,
            PetKind::Spark => 4,
            PetKind::Sentry => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PetKind::Homing => "追踪萤",
            PetKind::Bulwark => "壁垒虫",
            PetKind::Magnet => "拾荒蛾",
            PetKind::Leech => "血蛭",
            PetKind::Spark => "电弧精",
            PetKind::Sentry => "哨戒炮",
        }
    }

    /// 孵化卡片上那行小字，说清它到底做什么。
    pub fn skill(self) -> &'static str {
        match self {
            PetKind::Homing => "自动锁定最近的敌人开火",
            PetKind::Bulwark => "加宽身体，替你吃掉更多弹幕",
            PetKind::Magnet => "放宽掉落磁吸半径",
            PetKind::Leech => "击杀攒够就回一格血",
            PetKind::Spark => "定期电击身边的敌人",
            PetKind::Sentry => "跟着你的朝向补一发直射",
        }
    }

    /// 霓虹深渊的精髓是道具无上限叠加。这里让宠物和同族的增幅咬合：
    /// 每一档增幅家族都会把自己的效果喂给对应的宠物。
    pub fn affinity(self) -> BoonFamily {
        match self {
            PetKind::Homing => BoonFamily::Split,
            PetKind::Bulwark => BoonFamily::Aegis,
            PetKind::Magnet => BoonFamily::Leech,
            PetKind::Leech => BoonFamily::Leech,
            PetKind::Spark => BoonFamily::Crit,
            PetKind::Sentry => BoonFamily::Power,
        }
    }

    pub fn affinity_hint(self) -> &'static str {
        match self {
            PetKind::Homing => "分裂",
            PetKind::Bulwark => "护盾",
            PetKind::Magnet => "虹吸",
            PetKind::Leech => "虹吸",
            PetKind::Spark => "暴击",
            PetKind::Sentry => "火力",
        }
    }

    pub fn color(self) -> (u8, u8, u8) {
        match self {
            PetKind::Homing => (120, 236, 255),
            PetKind::Bulwark => (92, 178, 255),
            PetKind::Magnet => (255, 206, 92),
            PetKind::Leech => (255, 118, 156),
            PetKind::Spark => (198, 132, 255),
            PetKind::Sentry => (124, 240, 172),
        }
    }
}

/// 蛋：拾取后跟在玩家身后，每次清房都有机会孵化。失败不会消失，
/// 而是攒一次「不甘心」，下一次更容易破壳 —— 免得运气差的整局都抱着蛋。
#[derive(Clone, Debug)]
pub struct Egg {
    pub kind: PetKind,
    pub phase: f32,
    pub misses: u8,
}

impl Egg {
    pub fn new(kind: PetKind) -> Self {
        Self {
            kind,
            phase: 0.0,
            misses: 0,
        }
    }

    /// 基础 45%，每失败一次 +20%，第四次必中。
    pub fn hatch_chance(misses: u8) -> f32 {
        (0.45 + misses as f32 * 0.2).min(0.95)
    }
}

/// 宠物：有血、有等级，能被打死。等级靠全队共享的击杀经验涨。
#[derive(Clone, Debug)]
pub struct Pet {
    pub kind: PetKind,
    pub level: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub cooldown: f32,
    pub phase: f32,
    pub slot: usize,
}

///  companions 共同升级的经验门槛：10 杀到 2 级，30 杀到 3 级（进化）。
pub const LEVEL_XP: [u32; 3] = [0, 10, 30];
pub const MAX_LEVEL: u8 = 3;
/// 屏内最多四只宠物、四颗蛋：一行跟得下，也压得住绘制开销。
pub const MAX_PETS: usize = 4;
pub const MAX_EGGS: usize = 4;

impl Pet {
    pub fn new(kind: PetKind, slot: usize) -> Self {
        let max_hp = Self::max_hp(kind, 1);
        Self {
            kind,
            level: 1,
            hp: max_hp,
            max_hp,
            cooldown: 0.4,
            phase: slot as f32 * 0.9,
            slot,
        }
    }

    pub fn max_hp(kind: PetKind, level: u8) -> i32 {
        let base = match kind {
            PetKind::Bulwark => 4,
            PetKind::Leech => 3,
            _ => 2,
        };
        base + level as i32 - 1
    }

    /// 能力周期：等级越高出手越快，进化后明显提速。
    pub fn period(kind: PetKind, level: u8) -> f32 {
        let base = match kind {
            PetKind::Homing => 1.7,
            PetKind::Spark => 2.1,
            PetKind::Sentry => 1.9,
            _ => 3.0,
        };
        (base - (level - 1) as f32 * 0.35).max(0.6)
    }

    /// 主动能力的威力；被动（壁垒 / 磁吸 / 血蛭）读 `aura`。
    pub fn power(kind: PetKind, level: u8) -> i32 {
        let base = match kind {
            PetKind::Homing => 2,
            PetKind::Spark => 1,
            PetKind::Sentry => 2,
            _ => 1,
        };
        base + (level - 1) as i32
    }

    /// 被动强度：壁垒的挡弹半径、磁吸的额外范围、血蛭的回血门槛。
    pub fn aura(kind: PetKind, level: u8) -> f32 {
        match kind {
            PetKind::Bulwark => 13.0 + level as f32 * 5.0,
            PetKind::Magnet => 26.0 + level as f32 * 18.0,
            PetKind::Leech => (9 - (level - 1) * 2) as f32,
            _ => 0.0,
        }
    }

    pub fn level_for_xp(xp: u32) -> u8 {
        if xp >= LEVEL_XP[2] {
            3
        } else if xp >= LEVEL_XP[1] {
            2
        } else {
            1
        }
    }

    /// 涨经验后把等级补到该有的档位，返回升了几级（0 表示没动）。
    pub fn set_level(&mut self, level: u8) -> u8 {
        let level = level.min(MAX_LEVEL);
        if level <= self.level {
            return 0;
        }
        let gained = level - self.level;
        self.level = level;
        self.max_hp = Self::max_hp(self.kind, level);
        self.hp = self.max_hp;
        gained
    }

    /// 跟着玩家排在身后。facing 为 -1 时翻到另一侧；屏幕边界夹住，
    /// 免得贴着房间最左边时宠物跑到世界坐标负值里去。
    pub fn follow_rect(&self, px: f32, py: f32, facing: f32, time: f32) -> Rect {
        let back = if facing >= 0.0 { -1.0 } else { 1.0 };
        let bob = (time * 3.1 + self.phase).sin() * 2.5;
        let x = (px + back * (24.0 + self.slot as f32 * 22.0) - 11.0)
            .clamp(8.0, WORLD_W - 30.0);
        let y = (py - 16.0 + bob + self.slot as f32 * 3.0).clamp(52.0, SCREEN_H as f32 - 50.0);
        Rect::new(x, y, 22.0, 22.0)
    }

    pub fn evolved(&self) -> bool {
        self.level >= MAX_LEVEL
    }
}

/// 给蛋排一个不会全挤在一起的跟随位置。
pub fn egg_rect(egg: &Egg, px: f32, py: f32, facing: f32, slot: usize, time: f32) -> Rect {
    let back = if facing >= 0.0 { -1.0 } else { 1.0 };
    let bob = (time * 2.4 + egg.phase).sin() * 2.0;
    let x = (px + back * (22.0 + slot as f32 * 20.0) - 9.0).clamp(8.0, WORLD_W - 26.0);
    let y = (py - 12.0 + bob).clamp(52.0, SCREEN_H as f32 - 50.0);
    Rect::new(x, y, 18.0, 18.0)
}

/// 一档增幅喂给对应宠物的加成倍率：一档 1.15，二档 1.3。
/// 叠加是有上限的（宠物就这么多），但足以让 build 改变宠物的手感。
pub fn synergy(family_tier: u8) -> f32 {
    match family_tier {
        0 => 1.0,
        1 => 1.15,
        _ => 1.3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_kinds_have_distinct_names_and_skills() {
        assert_eq!(PetKind::ALL.len(), PetKind::COUNT);
        let mut names = std::collections::HashSet::new();
        for kind in PetKind::ALL {
            assert!(names.insert(kind.label()));
            assert!(!kind.skill().is_empty());
            assert_eq!(PetKind::ALL[kind.index()], kind);
        }
    }

    #[test]
    fn eggs_hatch_better_after_failures_and_always_eventually() {
        let a = Egg::hatch_chance(0);
        let b = Egg::hatch_chance(1);
        let c = Egg::hatch_chance(2);
        assert!(a < b && b < c, "失败越多越容易孵出来");
        assert!(Egg::hatch_chance(10) <= 0.95);
        assert!(a > 0.4 && a < 0.5);
    }

    #[test]
    fn pets_gain_hp_and_speed_when_leveling() {
        let pet = Pet::new(PetKind::Bulwark, 0);
        let slow = Pet::period(PetKind::Homing, 1);
        let fast = Pet::period(PetKind::Homing, 3);
        assert!(fast < slow);
        assert!(Pet::power(PetKind::Sentry, 3) > Pet::power(PetKind::Sentry, 1));
        assert_eq!(pet.max_hp, Pet::max_hp(PetKind::Bulwark, 1));
    }

    #[test]
    fn level_thresholds_are_monotonic() {
        assert_eq!(Pet::level_for_xp(0), 1);
        assert_eq!(Pet::level_for_xp(9), 1);
        assert_eq!(Pet::level_for_xp(10), 2);
        assert_eq!(Pet::level_for_xp(29), 2);
        assert_eq!(Pet::level_for_xp(30), 3);
        assert_eq!(Pet::level_for_xp(9999), MAX_LEVEL);
    }

    #[test]
    fn leveling_up_refills_the_pet() {
        let mut pet = Pet::new(PetKind::Leech, 0);
        pet.hp = 1;
        let gained = pet.set_level(2);
        assert_eq!(gained, 1);
        assert_eq!(pet.hp, pet.max_hp);
        assert_eq!(pet.set_level(2), 0, "同级不重复升级");
        assert!(pet.set_level(9) <= 1, "等级封顶在 MAX_LEVEL");
    }

    #[test]
    fn followers_stay_inside_the_world() {
        for facing in [-1.0, 1.0] {
            for slot in 0..MAX_PETS {
                let pet = Pet::new(PetKind::Homing, slot);
                let r = pet.follow_rect(4.0, 60.0, facing, 0.0);
                assert!(r.x >= 8.0 && r.x + r.w <= WORLD_W);
                assert!(r.y >= 52.0 && r.y + r.h <= SCREEN_H as f32);
            }
        }
    }

    #[test]
    fn families_feed_their_matching_pet() {
        assert_eq!(PetKind::Sentry.affinity(), BoonFamily::Power);
        assert_eq!(PetKind::Bulwark.affinity(), BoonFamily::Aegis);
        assert_eq!(synergy(0), 1.0);
        assert!(synergy(1) > synergy(0) && synergy(2) > synergy(1));
    }

    #[test]
    fn passive_auras_scale_with_level() {
        assert!(Pet::aura(PetKind::Bulwark, 3) > Pet::aura(PetKind::Bulwark, 1));
        assert!(Pet::aura(PetKind::Magnet, 3) > Pet::aura(PetKind::Magnet, 1));
        assert!(Pet::aura(PetKind::Leech, 3) < Pet::aura(PetKind::Leech, 1));
        assert_eq!(Pet::aura(PetKind::Spark, 3), 0.0);
    }
}
