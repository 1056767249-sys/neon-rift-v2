//! 元素弹头：灼热 / 弧光 / 冰结。
//!
//! The affixes in `loadout` are numbers; these three are *behaviour*.  A gun
//! loaded with 灼热 keeps hurting the body after the bullet is gone, 弧光
//! interrupts whatever that body was about to do and jumps to its neighbours,
//! and 冰结 buys the player room by slowing a body down until it freezes solid.
//!
//! Every room's production line has its own heat, insulation and coolant, so
//! each of the eight themes is weak to one element and warded against another.
//! That table is the whole reason to carry a second gun: the same 霰弹 is a
//! different weapon one floor down, and the card in the 武器房 says so before
//! the player commits.
//!
//! Nothing here draws.  `game` reads the numbers once per hit and once per
//! frame; `sprites` only reads `Status` to tint a body.

/// Seconds between burn payouts.  Long enough that the ticks read as separate
/// hits of damage, short enough that a body dies while still visibly burning.
pub const BURN_TICK: f32 = 0.45;
/// Base burn duration before a body's own resistance is applied.
pub const BURN_TIME: f32 = 3.0;
/// Chill added per hit; four hits freeze a neutral body.
pub const CHILL_PER_HIT: f32 = 0.27;
/// Chill bleeds off while nothing is landing, so a slow trickle never freezes.
pub const CHILL_DECAY: f32 = 0.34;
/// How long a neutral body stays locked after the chill fills up.
pub const FREEZE_TIME: f32 = 1.05;
/// How far the trigger is pushed back by a shock, before resistance.
pub const SHOCK_HOLD: f32 = 0.55;
/// Arc reach and how many neighbours one arc may touch.
pub const CHAIN_RADIUS: f32 = 118.0;
pub const CHAIN_TARGETS: usize = 2;
/// Share of the original hit that the arc carries to each neighbour.
pub const CHAIN_SHARE: f32 = 0.42;

/// 元素之间的反应。 三种装药不是三条互不相干的直线：冻住的身体是脆的，
/// 冻住又浇上灼热会炸开，烧着的身体再通电会引燃。 这条规则让"一把枪一种
/// 装药"仍然有组合可打，而不是三选一之后就只剩数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    None,
    /// 冰壳被非灼热的弹打碎：脆化，并向周围溅冰。
    Shatter,
    /// 冻结的身体浇上灼热：蒸汽爆开，伤害最高、溅得最远。
    Steam,
    /// 已经烧起来的身体被弧光点着：这一下更疼。
    Ignite,
}

/// 反应对当次命中的伤害倍率。
pub const SHATTER_HIT: f32 = 1.30;
pub const STEAM_HIT: f32 = 1.75;
pub const IGNITE_HIT: f32 = 1.20;
/// 碎裂与蒸汽对周围身体的分摊比例。
pub const SHATTER_SPLASH: f32 = 0.35;
pub const STEAM_SPLASH: f32 = 0.50;
/// 燃烧在尸体之间蔓延时，接过来的那份 dps 与时长。
pub const BURN_SPREAD_SHARE: f32 = 0.70;
pub const BURN_SPREAD_TIME: f32 = 2.5;

/// What a hit does to a body that is already carrying a status.  Pure, so the
/// table can be read and tested without a live room.
pub fn react(element: Element, frozen: bool, burning: bool) -> (Reaction, f32) {
    if frozen {
        return if element == Element::Thermal {
            (Reaction::Steam, STEAM_HIT)
        } else if element.is_none() {
            // A plain round on ice still cracks it: the shell is the opening,
            // not a reward for owning a particular gun.
            (Reaction::Shatter, SHATTER_HIT)
        } else {
            (Reaction::Shatter, SHATTER_HIT)
        };
    }
    if burning && element == Element::Shock {
        return (Reaction::Ignite, IGNITE_HIT);
    }
    (Reaction::None, 1.0)
}

impl Reaction {
    /// How much of the hit the surrounding bodies take, and whether the hit
    /// itself clears the ice.
    pub fn splash(self) -> f32 {
        match self {
            Reaction::Shatter => SHATTER_SPLASH,
            Reaction::Steam => STEAM_SPLASH,
            Reaction::Ignite | Reaction::None => 0.0,
        }
    }

    pub fn thaws(self) -> bool {
        matches!(self, Reaction::Shatter | Reaction::Steam)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Element {
    /// A plain round: no status, no affinity, no halo on the shot.
    None = 0,
    /// 灼热: burns after the hit.
    Thermal = 1,
    /// 弧光: interrupts and chains.
    Shock = 2,
    /// 冰结: slows, then freezes.
    Cryo = 3,
}

impl Element {
    #[allow(dead_code)]
    pub const ALL: [Element; 3] = [Element::Thermal, Element::Shock, Element::Cryo];

    #[allow(dead_code)]
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Element::None => "无",
            Element::Thermal => "灼热",
            Element::Shock => "弧光",
            Element::Cryo => "冰结",
        }
    }

    /// Two characters, used as the gun-name prefix: 灼热·霓虹霰弹.
    pub fn prefix(self) -> &'static str {
        self.label()
    }

    /// Bullet halo, status particles and the HUD tag all share this colour, so
    /// one glance tells the player which load is in the gun.
    pub fn color(self) -> (u8, u8, u8) {
        match self {
            Element::None => (196, 206, 224),
            Element::Thermal => (255, 122, 58),
            Element::Shock => (170, 132, 255),
            Element::Cryo => (110, 214, 255),
        }
    }

    pub fn is_none(self) -> bool {
        self == Element::None
    }
}

/// What one production line is weak to and what it is warded against.  Both
/// are always present: a room with no weakness would be a room where the
/// element system silently does nothing, and the player would never learn it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Affinity {
    pub weak: Element,
    pub ward: Element,
}

impl Affinity {
    #[allow(dead_code)]
    pub const NONE: Affinity = Affinity {
        weak: Element::None,
        ward: Element::None,
    };

    /// 0 霓虹街巷 / 1 缓存废区 / 2 欲望熔炉 / 3 记忆坟场 /
    /// 4 静电码头 / 5 广告塔内 / 6 排水数渠 / 7 裂隙外围.
    ///
    /// The reasoning is the theme, not a balance spreadsheet: rain conducts,
    /// crystal insulates, the furnace is already hot, the graveyard is dry and
    /// cold, the docks are salt and sea wind, the ad tower is a server room,
    /// the drains run water, and the rift is outside every rule.
    pub fn of_theme(theme: usize) -> Self {
        THEME_AFFINITY[theme % THEME_AFFINITY.len()]
    }

    /// Damage multiplier.  A ward is a real penalty (0.60), not a soft nudge —
    /// otherwise the card's "被抗" tag would be decoration.
    pub fn damage(self, element: Element) -> f32 {
        match element {
            Element::None => 1.0,
            e if e == self.weak => 1.5,
            e if e == self.ward => 0.6,
            _ => 1.0,
        }
    }

    /// How long a status lasts, as a share of its base duration.
    pub fn status_scale(self, element: Element) -> f32 {
        match element {
            Element::None => 0.0,
            e if e == self.weak => 1.6,
            e if e == self.ward => 0.3,
            _ => 1.0,
        }
    }

    /// A body built against this element grounds the arc: 弧光 dies at the
    /// shell instead of jumping.  The one exception the player can learn.
    pub fn grounded(self, element: Element) -> bool {
        element != Element::None && element == self.ward
    }

    /// One-line readout for the pause sheet and the boss gauge.
    pub fn note(self) -> String {
        format!("弱点 {} · 抗性 {}", self.weak.label(), self.ward.label())
    }

    /// Short tag for the weapon card: 克制 / 被抗 / nothing.
    pub fn tag(self, element: Element) -> &'static str {
        if element == Element::None {
            return "";
        }
        if element == self.weak {
            "克制"
        } else if element == self.ward {
            "被抗"
        } else {
            ""
        }
    }
}

pub const THEME_AFFINITY: [Affinity; 8] = [
    Affinity {
        weak: Element::Shock,
        ward: Element::Cryo,
    },
    Affinity {
        weak: Element::Thermal,
        ward: Element::Shock,
    },
    Affinity {
        weak: Element::Cryo,
        ward: Element::Thermal,
    },
    Affinity {
        weak: Element::Cryo,
        ward: Element::Shock,
    },
    Affinity {
        weak: Element::Shock,
        ward: Element::Thermal,
    },
    Affinity {
        weak: Element::Thermal,
        ward: Element::Cryo,
    },
    Affinity {
        weak: Element::Shock,
        ward: Element::Cryo,
    },
    Affinity {
        weak: Element::Cryo,
        ward: Element::Thermal,
    },
];

/// Live elemental state on one body.  Bosses carry the same struct; only the
/// freeze duration is shortened for them, because a two-second lock on a 380
/// HP keeper is a different game than a two-second lock on a drone.
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    /// Seconds of burn left, and the damage per second it pays.
    pub burn_t: f32,
    pub burn_dps: f32,
    /// Fractional damage carried between ticks so a 0.4 dps burn still lands
    /// its full total instead of rounding to nothing every tick.
    burn_debt: f32,
    /// Time until the next payout.
    burn_acc: f32,
    /// 0..1 chill; fills to a freeze.
    pub chill: f32,
    /// Seconds locked in ice.
    pub freeze: f32,
    /// Visual arc timer for 弧光.
    pub shock: f32,
}

impl Status {
    /// Apply one elemental hit.  Returns true on the frame the chill filled up,
    /// which is where the game plays the freeze burst.
    pub fn apply(
        &mut self,
        element: Element,
        damage: i32,
        potency: u8,
        scale: f32,
        boss: bool,
    ) -> bool {
        self.apply_scaled(element, damage, potency, scale, boss, 1.0, 1.0)
    }

    /// Same, with the 共鸣 branch's multipliers folded in.  Kept as a separate
    /// entry point so the dozen call sites that only need the plain version do
    /// not have to pass two `1.0`s.
    pub fn apply_scaled(
        &mut self,
        element: Element,
        damage: i32,
        potency: u8,
        scale: f32,
        boss: bool,
        burn_boost: f32,
        chill_boost: f32,
    ) -> bool {
        let scale = scale.max(0.0);
        match element {
            Element::None => false,
            Element::Thermal => {
                // 19% of the hit per second at the bottom of the roll, 27% at
                // the top: a full burn is worth about 60-80% of one shot, so
                // the line pays for itself without replacing a second hit.
                let share = 0.14 + potency as f32 * 0.005;
                let dps = damage.max(1) as f32 * share * burn_boost.max(0.0);
                self.burn_dps = self.burn_dps.max(dps);
                self.burn_t = self.burn_t.max(BURN_TIME * scale);
                false
            }
            Element::Shock => {
                self.shock = self.shock.max(SHOCK_HOLD * scale);
                false
            }
            Element::Cryo => {
                if self.freeze > 0.0 {
                    return false;
                }
                self.chill += CHILL_PER_HIT * scale * chill_boost.max(0.0);
                if self.chill >= 1.0 {
                    self.chill = 0.0;
                    // A keeper cannot be locked for a full second: the room
                    // needs its telegraphs to keep beating.
                    self.freeze = FREEZE_TIME * scale * if boss { 0.45 } else { 1.0 };
                    return true;
                }
                false
            }
        }
    }

    /// Burn payout for this frame, in whole points.  Also ages the chill and
    /// the arc timer; the freeze countdown is owned by the movement pass so a
    /// frozen body can skip its own update without losing the clock.
    pub fn tick(&mut self, dt: f32) -> i32 {
        self.shock = (self.shock - dt).max(0.0);
        self.chill = (self.chill - CHILL_DECAY * dt).max(0.0);
        if self.burn_t <= 0.0 {
            return 0;
        }
        self.burn_t -= dt;
        self.burn_acc += dt;
        let mut paid = 0.0;
        while self.burn_acc >= BURN_TICK && self.burn_t > 0.0 {
            self.burn_acc -= BURN_TICK;
            paid += self.burn_dps * BURN_TICK;
        }
        if self.burn_t <= 0.0 {
            // The tail of the burn pays whatever the last partial tick earned,
            // so the total always matches dps * duration.
            paid += self.burn_dps * self.burn_acc.min(BURN_TICK);
            self.burn_acc = 0.0;
            self.burn_dps = 0.0;
        }
        self.burn_debt += paid;
        let whole = self.burn_debt.floor();
        self.burn_debt -= whole;
        whole as i32
    }

    /// Movement and trigger speed.  Chill slows, ice stops; the multiplier is
    /// applied to the enemy's whole update so the walk and the shot stay in
    /// step instead of the body walking slowly and firing on time.
    pub fn pace(&self) -> f32 {
        1.0 - 0.38 * self.chill.clamp(0.0, 1.0)
    }

    pub fn frozen(&self) -> bool {
        self.freeze > 0.0
    }

    /// Ice clears the moment it breaks.  The chill bar starts empty too, so a
    /// shattered body cannot be re-frozen by the very next pellet.
    pub fn thaw(&mut self) {
        self.freeze = 0.0;
        self.chill = 0.0;
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaction_table_reads_like_the_design() {
        assert_eq!(react(Element::Thermal, true, false).0, Reaction::Steam);
        assert_eq!(react(Element::Shock, true, false).0, Reaction::Shatter);
        assert_eq!(react(Element::Cryo, false, false).0, Reaction::None);
        assert_eq!(react(Element::Shock, false, true).0, Reaction::Ignite);
        // Steam must hurt more than a plain shatter, or the frozen+thermal
        // setup has no payoff over any other element.
        assert!(react(Element::Thermal, true, false).1 > react(Element::Shock, true, false).1);
        assert!(react(Element::Thermal, false, false).1 == 1.0);
    }

    #[test]
    fn thaw_empties_the_bar() {
        use crate::elements::{Status, CHILL_PER_HIT};
        let mut s = Status::default();
        s.chill = 0.9;
        s.freeze = 0.5;
        s.thaw();
        assert!(!s.frozen());
        assert_eq!(s.chill, 0.0);
        assert!(CHILL_PER_HIT > 0.0);
    }

    #[test]
    fn every_theme_has_one_weakness_and_one_ward() {
        for (index, affinity) in THEME_AFFINITY.iter().enumerate() {
            assert!(affinity.weak != Element::None, "theme {index} has no weakness");
            assert!(affinity.ward != Element::None, "theme {index} has no ward");
            assert_ne!(
                affinity.weak, affinity.ward,
                "theme {index} is weak to what it resists"
            );
            // Both tags must be reachable in a room, or the card lies.
            assert_eq!(affinity.tag(affinity.weak), "克制");
            assert_eq!(affinity.tag(affinity.ward), "被抗");
        }
    }

    #[test]
    fn affinity_table_stays_balanced() {
        for element in Element::ALL {
            let weak = THEME_AFFINITY.iter().filter(|a| a.weak == element).count();
            let ward = THEME_AFFINITY.iter().filter(|a| a.ward == element).count();
            assert!(
                (2..=3).contains(&weak),
                "{} is the weakness of {weak} themes",
                element.label()
            );
            assert!(
                (2..=3).contains(&ward),
                "{} is warded in {ward} themes",
                element.label()
            );
        }
    }

    #[test]
    fn neighbouring_themes_never_share_a_table() {
        // Six ordered (weak, ward) pairs exist for eight themes, so two repeats
        // are unavoidable — they are the two wet districts.  What must never
        // happen is two stops in a row with the same answer.
        for a in 0..THEME_AFFINITY.len() {
            let b = (a + 1) % THEME_AFFINITY.len();
            assert!(
                THEME_AFFINITY[a].weak != THEME_AFFINITY[b].weak
                    || THEME_AFFINITY[a].ward != THEME_AFFINITY[b].ward,
                "themes {a} and {b} are the same fight"
            );
        }
    }

    #[test]
    fn burns_pay_their_whole_total() {
        let mut status = Status::default();
        status.apply(Element::Thermal, 10, 16, 1.0, false);
        let dps = status.burn_dps;
        let mut total = 0;
        // Step finer than a tick so the payouts land on real frame times.
        for _ in 0..(60 * 6) {
            total += status.tick(1.0 / 60.0);
        }
        let expected = (dps * BURN_TIME).round() as i32;
        assert!(
            (total - expected).abs() <= 1,
            "burn paid {total}, expected about {expected}"
        );
        assert_eq!(status.tick(1.0 / 60.0), 0, "the burn outlived its timer");
    }

    #[test]
    fn burn_does_not_round_away() {
        let mut status = Status::default();
        // A 1-damage hit at the bottom of the roll is under 1 dps; it must
        // still deal its total over the full burn instead of flooring to zero.
        status.apply(Element::Thermal, 3, 8, 1.0, false);
        let mut total = 0;
        for _ in 0..(60 * 5) {
            total += status.tick(1.0 / 60.0);
        }
        assert!(total >= 1, "a low-roll burn paid nothing at all");
    }

    #[test]
    fn chill_fills_and_freezes_once() {
        let mut status = Status::default();
        let mut froze = 0;
        for _ in 0..20 {
            if status.apply(Element::Cryo, 4, 12, 1.0, false) {
                froze += 1;
            }
        }
        assert_eq!(froze, 1, "chill filled more than once in one burst");
        assert!(status.freeze > 0.0);
        assert!(status.frozen());
    }

    #[test]
    fn chill_bleeds_off_when_the_hits_stop() {
        let mut status = Status::default();
        status.apply(Element::Cryo, 4, 12, 1.0, false);
        let before = status.chill;
        status.tick(0.5);
        assert!(status.chill < before);
        for _ in 0..120 {
            status.tick(1.0 / 60.0);
        }
        assert_eq!(status.chill, 0.0);
    }

    #[test]
    fn a_ward_cuts_status_and_damage_together() {
        let neutral = Affinity::NONE;
        let warded = Affinity {
            weak: Element::Thermal,
            ward: Element::Cryo,
        };
        assert!((warded.damage(Element::Cryo) - 0.6).abs() < 1e-6);
        assert!((warded.status_scale(Element::Cryo) - 0.3).abs() < 1e-6);
        assert!(warded.grounded(Element::Cryo));
        assert!(!warded.grounded(Element::Shock));
        assert!((neutral.damage(Element::Cryo) - 1.0).abs() < 1e-6);
        assert!((warded.damage(Element::Thermal) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn bosses_are_locked_for_a_shorter_beat() {
        let mut normal = Status::default();
        let mut boss = Status::default();
        for _ in 0..20 {
            normal.apply(Element::Cryo, 4, 12, 1.0, false);
            boss.apply(Element::Cryo, 4, 12, 1.0, true);
        }
        assert!(boss.freeze > 0.0);
        assert!(boss.freeze < normal.freeze);
    }
}
