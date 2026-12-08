//! 枪械改装：地上那把枪不只是一个型号。
//!
//! The thirty-six guns in `WEAPONS` are *models*, not objects.  Every gun that
//! falls out of a body is a `Roll`: the model, a rarity, and up to three
//! affixes rolled on the floor.  Two 脉冲手枪 picked up in the same run are
//! therefore different guns, and the choice a 武器房 asks is a real comparison
//! instead of a fixed table lookup.
//!
//! Nothing here draws.  The numbers are read once per shot in `fire_weapon`,
//! once per kill for 虹吸导管, and once per EMP press for 脉冲电容, so an affix
//! can never disagree with what the HUD promises.

use crate::elements::Element;
use crate::game::WeaponKind;

/// A gun never carries more than three affixes, which is also the width of the
/// card in the 武器房.
pub const MAX_AFFIX: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rarity {
    /// 制式: the model as it came off the line.  No affixes.
    Stock = 0,
    /// 调校: one affix.
    Tuned = 1,
    /// 稀有: two affixes.
    Rare = 2,
    /// 原型: three affixes, only really common in the deep floors.
    Prototype = 3,
}

impl Rarity {
    #[allow(dead_code)]
    pub const ALL: [Rarity; 4] = [
        Rarity::Stock,
        Rarity::Tuned,
        Rarity::Rare,
        Rarity::Prototype,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Rarity::Stock => "制式",
            Rarity::Tuned => "调校",
            Rarity::Rare => "稀有",
            Rarity::Prototype => "原型",
        }
    }

    /// The halo colour on the floor and the name colour in the HUD.  Rarity is
    /// the first thing the eye should catch, so it owns the ring; the gun's own
    /// accent still paints the icon.
    pub fn color(self) -> (u8, u8, u8) {
        match self {
            Rarity::Stock => (168, 180, 198),
            Rarity::Tuned => (64, 208, 255),
            Rarity::Rare => (186, 120, 255),
            Rarity::Prototype => (255, 206, 88),
        }
    }

    pub fn affix_count(self) -> usize {
        match self {
            Rarity::Stock => 0,
            Rarity::Tuned => 1,
            Rarity::Rare => 2,
            Rarity::Prototype => 3,
        }
    }
}

/// The eleven things a gun can be modified with.  Six are multipliers read in
/// `fire_weapon`, two touch the kill and the EMP, and the last three load the
/// gun with an element that keeps working after the shot lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Affix {
    /// 过载核心: damage up, in percent.
    Overcharge = 0,
    /// 伺服击发: cooldown down, in percent.
    Servo = 1,
    /// 磁轨膛线: projectile speed up, in percent.
    Rail = 2,
    /// 并联弹膛: one or two extra pellets per trigger pull.
    Chamber = 3,
    /// 穿甲弹芯: extra bodies a shot passes through.
    Drill = 4,
    /// 校准瞄具: crit chance up, in percentage points.
    Optics = 5,
    /// 虹吸导管: one health back every N kills.
    Siphon = 6,
    /// 脉冲电容: EMP cooldown down, in percent.
    Capacitor = 7,
    /// 灼热弹头: the hit keeps burning.
    Thermal = 8,
    /// 弧光弹头: the hit interrupts and arcs to neighbours.
    Shock = 9,
    /// 冰结弹头: the hit slows, then freezes.
    Cryo = 10,
}

/// How many affixes exist.  Kept next to the table because the roll pool is a
/// fixed array, and a forgotten entry here would silently shrink the pool.
pub const AFFIX_TOTAL: usize = 11;

impl Affix {
    pub const ALL: [Affix; AFFIX_TOTAL] = [
        Affix::Overcharge,
        Affix::Servo,
        Affix::Rail,
        Affix::Chamber,
        Affix::Drill,
        Affix::Optics,
        Affix::Siphon,
        Affix::Capacitor,
        Affix::Thermal,
        Affix::Shock,
        Affix::Cryo,
    ];

    /// Two characters: the gun-name prefix (过载·霓虹霰弹) and the card line
    /// label.  The four-character names were on the 武器房 cards first and
    /// ran out of the 170 px frame, so the short form is the only one kept.
    pub fn prefix(self) -> &'static str {
        match self {
            Affix::Overcharge => "过载",
            Affix::Servo => "伺服",
            Affix::Rail => "磁轨",
            Affix::Chamber => "并联",
            Affix::Drill => "穿甲",
            Affix::Optics => "校准",
            Affix::Siphon => "虹吸",
            Affix::Capacitor => "脉冲",
            Affix::Thermal => "灼热",
            Affix::Shock => "弧光",
            Affix::Cryo => "冰结",
        }
    }

    /// What a roll of this affix is worth, before rounding.  Counts are whole
    /// numbers; the percent affixes stay in a band narrow enough that a good
    /// roll is felt but never doubles a gun on its own.
    fn range(self) -> (u8, u8) {
        match self {
            Affix::Overcharge => (8, 26),
            Affix::Servo => (6, 18),
            Affix::Rail => (10, 28),
            Affix::Chamber => (1, 2),
            Affix::Drill => (1, 2),
            Affix::Optics => (5, 14),
            Affix::Siphon => (4, 9),
            Affix::Capacitor => (8, 20),
            // Elements spend their line on behaviour instead of a number, so
            // the roll sets how hard the behaviour bites.
            Affix::Thermal => (10, 26),
            Affix::Shock => (10, 26),
            Affix::Cryo => (10, 26),
        }
    }

    /// The element this affix loads into the gun, if any.
    pub fn element(self) -> Element {
        match self {
            Affix::Thermal => Element::Thermal,
            Affix::Shock => Element::Shock,
            Affix::Cryo => Element::Cryo,
            _ => Element::None,
        }
    }

    pub fn is_element(self) -> bool {
        !self.element().is_none()
    }

    /// The card line for a rolled value.  Written with the two-character name:
    /// the 武器房 cards are 172 px wide and the full 四字 name plus a number
    /// runs straight out of the frame at 12 px.
    pub fn detail(self, value: u8) -> String {
        match self {
            Affix::Overcharge => format!("{} +{}% 伤害", self.prefix(), value),
            Affix::Servo => format!("{} +{}% 射速", self.prefix(), value),
            Affix::Rail => format!("{} +{}% 弹速", self.prefix(), value),
            Affix::Chamber => format!("{} +{} 弹丸", self.prefix(), value),
            Affix::Drill => format!("{} +{} 穿透", self.prefix(), value),
            Affix::Optics => format!("{} +{}% 暴击", self.prefix(), value),
            Affix::Siphon => format!("{} {}杀回1血", self.prefix(), value),
            Affix::Capacitor => format!("{} -{}% 冷却", self.prefix(), value),
            Affix::Thermal => format!("{} 燃烧{}%/秒", self.prefix(), value),
            Affix::Shock => format!("{} 中断+跳2具", self.prefix()),
            Affix::Cryo => format!("{} 减速→冻结", self.prefix()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AffixRoll {
    pub kind: Affix,
    pub value: u8,
}

/// Placeholder kept in the unused slots of `Roll::affixes` so the array is
/// cheap to copy and needs no `Option`.
pub const EMPTY_AFFIX: AffixRoll = AffixRoll {
    kind: Affix::Overcharge,
    value: 0,
};

#[derive(Clone, Copy, Debug)]
pub struct Roll {
    pub kind: WeaponKind,
    pub rarity: Rarity,
    pub affixes: [AffixRoll; MAX_AFFIX],
    /// How many entries of `affixes` are real.  Matches the rarity, but stored
    /// so a display loop never has to re-derive it.
    pub count: u8,
}

impl Roll {
    /// A gun with nothing bolted on.  The starting pistol and the test rigs
    /// both use this, so no code path has to invent affixes.
    pub fn stock(kind: WeaponKind) -> Self {
        Self {
            kind,
            rarity: Rarity::Stock,
            affixes: [EMPTY_AFFIX; MAX_AFFIX],
            count: 0,
        }
    }

    /// A model rolled for a body on `floor`, with the hero's luck leaning the
    /// table.  Seeded rather than drawn from the game RNG so the roll can be
    /// reproduced in a test.
    pub fn generate(kind: WeaponKind, floor: usize, luck: f32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let rarity = Self::pick_rarity(floor, luck, &mut rng);
        Self::with_rarity(kind, rarity, &mut rng)
    }

    /// The same gun with a floor on its rarity: elites and boss rooms always
    /// hand over something worth the fight.
    pub fn generate_at_least(kind: WeaponKind, floor: usize, luck: f32, seed: u32, floor_rarity: Rarity) -> Self {
        let rolled = Self::generate(kind, floor, luck, seed);
        if rolled.rarity.index() >= floor_rarity.index() {
            return rolled;
        }
        let mut rng = Rng::new(seed ^ 0x9E37_79B9);
        Self::with_rarity(kind, floor_rarity, &mut rng)
    }

    fn pick_rarity(floor: usize, luck: f32, rng: &mut Rng) -> Rarity {
        // Depth is the whole curve: a floor-1 body drops mostly line guns, and
        // by the seventh floor the 原型 tier is common enough to plan around.
        let depth = floor.min(6) as f32;
        let luck = luck.max(0.4);
        let w_stock = (54.0 - depth * 8.0).max(6.0);
        let w_tuned = 30.0 + depth * 1.0;
        let w_rare = (12.0 + depth * 4.5) * luck.max(0.8);
        let w_proto = (2.0 + depth * 2.4) * luck.max(0.8);
        let total = w_stock + w_tuned + w_rare + w_proto;
        let pick = rng.next() * total;
        if pick < w_stock {
            Rarity::Stock
        } else if pick < w_stock + w_tuned {
            Rarity::Tuned
        } else if pick < w_stock + w_tuned + w_rare {
            Rarity::Rare
        } else {
            Rarity::Prototype
        }
    }

    fn with_rarity(kind: WeaponKind, rarity: Rarity, rng: &mut Rng) -> Self {
        let count = rarity.affix_count();
        let mut affixes = [EMPTY_AFFIX; MAX_AFFIX];
        // A pool draw without replacement: three of the same affix would read
        // as one big number and waste two card lines.
        let mut pool: [usize; AFFIX_TOTAL] = core::array::from_fn(|i| i);
        let mut len = AFFIX_TOTAL;
        for slot in 0..count {
            let pick = (rng.next() * len as f32) as usize % len;
            let index = pool[pick];
            len -= 1;
            pool[pick] = pool[len];
            let kind_affix = Affix::ALL[index];
            let (low, high) = kind_affix.range();
            let span = (high - low) as f32;
            let value = low + (rng.next() * (span + 1.0)) as u8;
            affixes[slot] = AffixRoll {
                kind: kind_affix,
                value: value.min(high),
            };
            // 三种元素弹头互斥：一把枪只认一种装药。 Otherwise a 原型 card
            // would list 灼热 / 弧光 / 冰结 at once and the player would have
            // to guess which one the shot actually carries.
            if kind_affix.is_element() {
                let element = kind_affix.element();
                let mut i = 0;
                while i < len {
                    let other = Affix::ALL[pool[i]].element();
                    if !other.is_none() && other != element {
                        len -= 1;
                        pool[i] = pool[len];
                    } else {
                        i += 1;
                    }
                }
            }
        }
        Self {
            kind,
            rarity,
            affixes,
            count: count as u8,
        }
    }

    /// Reroll the gun: a 制式 model comes back 调校 with one affix, anything
    /// better keeps its rarity and rerolls every line.  The shop's 改装台 sells
    /// this, so the model is the only thing that never changes.
    pub fn reforge(&mut self, seed: u32) {
        let rarity = if self.rarity == Rarity::Stock {
            Rarity::Tuned
        } else {
            self.rarity
        };
        let mut rng = Rng::new(seed);
        let mut next = Self::with_rarity(self.kind, rarity, &mut rng);
        next.kind = self.kind;
        *self = next;
    }

    /// The load in this gun, if it carries one.  The potency is the affix's
    /// rolled value: it decides burn strength here, and the shot's halo in
    /// `bullets`.
    pub fn element(&self) -> Option<(Element, u8)> {
        for i in 0..self.count as usize {
            let affix = self.affixes[i];
            if affix.kind.is_element() {
                return Some((affix.kind.element(), affix.value));
            }
        }
        None
    }

    #[allow(dead_code)]
    pub fn element_or_none(&self) -> Element {
        self.element().map(|(e, _)| e).unwrap_or(Element::None)
    }

    pub fn affix(&self, index: usize) -> Option<AffixRoll> {
        if index < self.count as usize {
            Some(self.affixes[index])
        } else {
            None
        }
    }

    fn sum(&self, kind: Affix) -> u8 {
        let mut total = 0u8;
        for i in 0..self.count as usize {
            if self.affixes[i].kind == kind {
                total = total.saturating_add(self.affixes[i].value);
            }
        }
        total
    }

    /// 过载·霓虹霰弹 / 原型·脉冲手枪.  Short enough for the HUD's 202 px
    /// weapon cell, and the rarity colour carries the rest of the information.
    pub fn name(&self) -> String {
        let base = self.kind.label();
        match self.rarity {
            Rarity::Stock => base.to_string(),
            Rarity::Tuned => format!("调校·{base}"),
            Rarity::Rare => {
                // The element is the gun's identity once it has one: two
                // 霓虹霰弹 with different loads should not share a name.
                let prefix = self
                    .element()
                    .map(|(e, _)| e.prefix())
                    .or_else(|| self.affix(0).map(|a| a.kind.prefix()))
                    .unwrap_or("改装");
                format!("{prefix}·{base}")
            }
            Rarity::Prototype => format!("原型·{base}"),
        }
    }

    pub fn accent(&self) -> (u8, u8, u8) {
        self.kind.accent()
    }

    pub fn rarity_color(&self) -> (u8, u8, u8) {
        self.rarity.color()
    }

    // ---- numbers read by the fight ------------------------------------------

    pub fn damage_mult(&self) -> f32 {
        1.0 + self.sum(Affix::Overcharge) as f32 / 100.0
    }

    pub fn cooldown_mult(&self) -> f32 {
        (1.0 - self.sum(Affix::Servo) as f32 / 100.0).clamp(0.55, 1.0)
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + self.sum(Affix::Rail) as f32 / 100.0
    }

    pub fn extra_shots(&self) -> u32 {
        self.sum(Affix::Chamber) as u32
    }

    pub fn extra_pierce(&self) -> u8 {
        self.sum(Affix::Drill)
    }

    pub fn crit_bonus(&self) -> f32 {
        self.sum(Affix::Optics) as f32 / 100.0
    }

    /// Kills per point of health; zero means the gun does not siphon.
    pub fn siphon_need(&self) -> u32 {
        self.sum(Affix::Siphon) as u32
    }

    pub fn emp_mult(&self) -> f32 {
        (1.0 - self.sum(Affix::Capacitor) as f32 / 100.0).clamp(0.6, 1.0)
    }
}

/// Tiny xorshift used only for rolls, kept local so a shop reroll never
/// disturbs the run's RNG (which drives spawns and the boss script).
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xFFFF) as f32 / 65535.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rarity_decides_affix_count() {
        for r in Rarity::ALL {
            assert_eq!(roll_of(r).count as usize, r.affix_count());
            for i in 0..MAX_AFFIX {
                assert_eq!(roll_of(r).affix(i).is_some(), i < r.affix_count());
            }
        }
    }

    fn roll_of(rarity: Rarity) -> Roll {
        let mut rng = Rng::new(7);
        Roll::with_rarity(WeaponKind::Pulse, rarity, &mut rng)
    }

    #[test]
    fn affixes_never_repeat_on_one_gun() {
        for seed in 1..400 {
            for rarity in [Rarity::Rare, Rarity::Prototype] {
                let mut rng = Rng::new(seed);
                let roll = Roll::with_rarity(WeaponKind::Scatter, rarity, &mut rng);
                for i in 0..roll.count as usize {
                    for j in (i + 1)..roll.count as usize {
                        assert_ne!(
                            roll.affixes[i].kind, roll.affixes[j].kind,
                            "seed {seed} rolled a duplicate affix"
                        );
                    }
                    assert!(roll.affixes[i].value > 0, "seed {seed} rolled a zero");
                }
            }
        }
    }

    #[test]
    fn percent_affixes_stay_inside_their_band() {
        for kind in Affix::ALL {
            let (low, high) = kind.range();
            assert!(low > 0 && low <= high, "{} has a bad band", kind.prefix());
        }
    }

    #[test]
    fn rarity_rises_with_depth() {
        let mut shallow = 0;
        let mut deep = 0;
        for seed in 1..800 {
            if Roll::generate(WeaponKind::Pulse, 0, 1.0, seed).rarity.index() >= 2 {
                shallow += 1;
            }
            if Roll::generate(WeaponKind::Pulse, 6, 1.0, seed).rarity.index() >= 2 {
                deep += 1;
            }
        }
        assert!(
            deep > shallow * 2,
            "the seventh floor should be far richer: {deep} vs {shallow}"
        );
    }

    #[test]
    fn generated_names_stay_short() {
        for seed in 1..200 {
            for kind in WeaponKind::ALL {
                let roll = Roll::generate(kind, 3, 1.0, seed);
                let name = roll.name();
                assert!(!name.is_empty());
                // Two idioms plus a three-character model; anything longer
                // would clip the HUD cell.
                assert!(
                    name.chars().count() <= 11,
                    "{name} is too long for the HUD"
                );
            }
        }
    }

    #[test]
    fn a_gun_carries_at_most_one_element() {
        let mut seen = 0;
        for seed in 1..900 {
            let mut rng = Rng::new(seed);
            let roll = Roll::with_rarity(WeaponKind::Scatter, Rarity::Prototype, &mut rng);
            let mut elements = 0;
            for i in 0..roll.count as usize {
                if roll.affixes[i].kind.is_element() {
                    elements += 1;
                }
            }
            assert!(elements <= 1, "seed {seed} loaded two elements");
            if elements == 1 {
                seen += 1;
                assert!(roll.element().is_some());
                assert_eq!(roll.element().unwrap().0, roll.element_or_none());
                // The name must follow the load, not the slot order.
                // 稀有 names lead with the load; 原型 names lead with the
                // tier, so only the 稀有 tier has to spell the element out.
                if roll.rarity == Rarity::Rare {
                    assert!(
                        roll.name().starts_with(roll.element().unwrap().0.prefix()),
                        "{} hid its element",
                        roll.name()
                    );
                }
            }
        }
        assert!(seen > 20, "elements almost never rolled: {seen}");
    }

    #[test]
    fn stock_guns_have_no_element() {
        let roll = Roll::stock(WeaponKind::Pulse);
        assert_eq!(roll.element_or_none(), Element::None);
        assert!(roll.element().is_none());
    }

    #[test]
    fn affixes_feed_the_numbers() {
        let mut roll = Roll::stock(WeaponKind::Pulse);
        assert!((roll.damage_mult() - 1.0).abs() < 1e-6);
        assert_eq!(roll.extra_shots(), 0);
        roll.rarity = Rarity::Prototype;
        roll.count = 3;
        roll.affixes = [
            AffixRoll { kind: Affix::Overcharge, value: 20 },
            AffixRoll { kind: Affix::Servo, value: 10 },
            AffixRoll { kind: Affix::Chamber, value: 1 },
        ];
        assert!((roll.damage_mult() - 1.2).abs() < 1e-5);
        assert!((roll.cooldown_mult() - 0.9).abs() < 1e-5);
        assert_eq!(roll.extra_shots(), 1);
    }
}
