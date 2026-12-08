//! 残响天赋盘。
//!
//! 旧版只有三条直线（生命 / 伤害 / 闪避），各五级，一共十五个格子，玩到
//! 第三天就没了去处。这里把它换成一张**生成的盘**：五条支系，每支四十层，
//! 每层五个候补，一共一千个节点。
//!
//! 一千条不写在代码里。每个节点由 `(支系, 层, 位)` 三个数哈希出效果、数值
//! 与名字，因此整张盘可以在任何机器上复现，而存档只需要记住"这一层我选了
//! 哪一个"——五支各四十字节，两百字节就装下了整张盘。
//!
//! 规则刻意做窄：
//! - 同一层只能选一个，选完这一层的其余四张作废；
//! - 层必须按顺序推进，不能跳着买最深的那一层；
//! - 越深的层效果越强，价格也越贵，所以残响永远有下一个目标。

use crate::save::SaveData;

/// 支系条数。
pub const BRANCHES: usize = 5;
/// 每支的层数。
pub const LAYERS: usize = 40;
/// 每层的候补数。
pub const SLOTS: usize = 5;
/// 整张盘的节点数，写进 UI 与文档。
pub const NODE_TOTAL: usize = BRANCHES * LAYERS * SLOTS;
/// 存档里"这一层没选"的标记。
pub const UNSET: u8 = 0xFF;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    Body,
    Force,
    Motion,
    Resonance,
    Rift,
}

impl Branch {
    pub const ALL: [Branch; BRANCHES] = [
        Branch::Body,
        Branch::Force,
        Branch::Motion,
        Branch::Resonance,
        Branch::Rift,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Branch::Body => "躯体",
            Branch::Force => "火力",
            Branch::Motion => "机动",
            Branch::Resonance => "共鸣",
            Branch::Rift => "裂隙",
        }
    }

    /// One line, shown under the branch strip so the five are not just names.
    pub fn motto(self) -> &'static str {
        match self {
            Branch::Body => "血与壳，站得住才打得下去",
            Branch::Force => "把每一发都变得更要紧",
            Branch::Motion => "用脚躲开，用节奏压住",
            Branch::Resonance => "让装药在敌人身上继续工作",
            Branch::Rift => "从裂隙里多捞一点回来",
        }
    }

    pub fn color(self) -> (u8, u8, u8) {
        match self {
            Branch::Body => (255, 122, 122),
            Branch::Force => (255, 176, 92),
            Branch::Motion => (150, 255, 180),
            Branch::Resonance => (150, 190, 255),
            Branch::Rift => (206, 150, 255),
        }
    }

    /// The five effects this branch can offer.  One layer always shows five
    /// *different* kinds — a shelf with two copies of 生命上限 on it reads as
    /// a bug, not as luck — and the hash only decides their order.
    fn kinds(self) -> [Kind; SLOTS] {
        match self {
            Branch::Body => [
                Kind::MaxHp,
                Kind::ShieldCap,
                Kind::Damage,
                Kind::MoveSpeed,
                Kind::DashCd,
            ],
            Branch::Force => [
                Kind::Damage,
                Kind::CritChance,
                Kind::CritMult,
                Kind::FireRate,
                Kind::Luck,
            ],
            Branch::Motion => [
                Kind::MoveSpeed,
                Kind::DashCd,
                Kind::FireRate,
                Kind::CritChance,
                Kind::ShieldCap,
            ],
            Branch::Resonance => [
                Kind::BurnPower,
                Kind::ChillPower,
                Kind::ChainJump,
                Kind::Damage,
                Kind::EchoGain,
            ],
            Branch::Rift => [
                Kind::EchoGain,
                Kind::Luck,
                Kind::ShieldCap,
                Kind::MaxHp,
                Kind::ChainJump,
            ],
        }
    }
}

/// What one node does.  Deliberately a small vocabulary: every kind here is
/// already a number the game reads somewhere, so a generated node can never
/// promise something the combat code does not implement.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    MaxHp,
    ShieldCap,
    Damage,
    CritChance,
    CritMult,
    FireRate,
    DashCd,
    MoveSpeed,
    BurnPower,
    ChillPower,
    ChainJump,
    EchoGain,
    Luck,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::MaxHp => "生命上限",
            Kind::ShieldCap => "护盾上限",
            Kind::Damage => "伤害",
            Kind::CritChance => "暴击率",
            Kind::CritMult => "暴击伤害",
            Kind::FireRate => "射速",
            Kind::DashCd => "闪避冷却",
            Kind::MoveSpeed => "移动速度",
            Kind::BurnPower => "灼热强度",
            Kind::ChillPower => "冰结积累",
            Kind::ChainJump => "弧光连锁",
            Kind::EchoGain => "残响获取",
            Kind::Luck => "掉落运气",
        }
    }

    /// Value of one node of this kind, before the depth multiplier.
    fn base(self) -> f32 {
        match self {
            Kind::MaxHp => 1.0,
            Kind::ShieldCap => 1.0,
            Kind::Damage => 1.0,
            Kind::CritChance => 0.02,
            Kind::CritMult => 0.06,
            Kind::FireRate => 0.03,
            Kind::DashCd => 0.025,
            Kind::MoveSpeed => 0.02,
            Kind::BurnPower => 0.06,
            Kind::ChillPower => 0.06,
            Kind::ChainJump => 1.0,
            Kind::EchoGain => 0.05,
            Kind::Luck => 0.03,
        }
    }

    /// Percent effects print as `+12%`, flat ones as `+3`.
    pub fn is_percent(self) -> bool {
        !matches!(self, Kind::MaxHp | Kind::ShieldCap | Kind::Damage | Kind::ChainJump)
    }

    /// Some kinds would runaway if they scaled with depth the same way the
    /// flat ones do: a 40th-layer arc that jumps nine bodies is not a perk.
    fn depth_scale(self) -> f32 {
        match self {
            Kind::ChainJump => 0.35,
            Kind::CritChance | Kind::CritMult => 0.6,
            Kind::DashCd => 0.7,
            _ => 1.0,
        }
    }

    fn names(self) -> &'static [&'static str; 3] {
        match self {
            Kind::MaxHp => &["钢化骨架", "冗余脏器", "加固髓腔"],
            Kind::ShieldCap => &["双层镀层", "锚固外壳", "叠装甲片"],
            Kind::Damage => &["淬火枪膛", "重芯弹头", "过压击锤"],
            Kind::CritChance => &["鹰眼校准", "弱侧标记", "锁心瞄具"],
            Kind::CritMult => &["致命收割", "断口锯", "碎裂弹道"],
            Kind::FireRate => &["循环短接", "快反扳机", "并联线圈"],
            Kind::DashCd => &["轻量骨架", "破风跟腱", "回弹缓冲"],
            Kind::MoveSpeed => &["弹力肌腱", "低阻护板", "轻装跑鞋"],
            Kind::BurnPower => &["残火助燃", "焦痕引信", "余烬加压"],
            Kind::ChillPower => &["晶格引晶", "低温载液", "霜核"],
            Kind::ChainJump => &["跳弧电极", "串联接地", "扩散线圈"],
            Kind::EchoGain => &["残响拾取器", "回声增幅", "裂隙漏斗"],
            Kind::Luck => &["拾荒直觉", "好货眼", "赌徒手套"],
        }
    }

    fn icons(self) -> &'static [&'static str; 3] {
        match self {
            Kind::MaxHp => &["心", "血", "命"],
            Kind::ShieldCap => &["盾", "壳", "甲"],
            Kind::Damage => &["伤", "弹", "锤"],
            Kind::CritChance => &["准", "眼", "心"],
            Kind::CritMult => &["暴", "割", "裂"],
            Kind::FireRate => &["速", "扳", "线"],
            Kind::DashCd => &["闪", "风", "弹"],
            Kind::MoveSpeed => &["跑", "腿", "鞋"],
            Kind::BurnPower => &["燃", "焦", "压"],
            Kind::ChillPower => &["冰", "霜", "晶"],
            Kind::ChainJump => &["弧", "联", "扩"],
            Kind::EchoGain => &["响", "幅", "斗"],
            Kind::Luck => &["运", "眼", "手"],
        }
    }
}

/// One generated node.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub kind: Kind,
    pub amount: f32,
    pub name: &'static str,
    pub icon: &'static str,
    pub cost: u32,
}

impl Node {
    /// `+2` or `+12%`, already rounded for the card.
    pub fn value(&self) -> String {
        // 闪避冷却 goes down, so it prints as a minus even though it is stored
        // as a positive amount; a "+2%" next to 冷却 would read as slower.
        if self.kind == Kind::DashCd {
            format!("-{:.0}%", self.amount * 100.0)
        } else if self.kind.is_percent() {
            format!("+{:.0}%", self.amount * 100.0)
        } else {
            format!("+{:.0}", self.amount)
        }
    }
}

/// A cheap integer hash.  Same answer on every machine, which is all the盘
/// needs — it is a lookup table that happens to be computed.
fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}

/// The node sitting at `(branch, layer, slot)`.
pub fn node(branch: Branch, layer: usize, slot: usize) -> Node {
    let layer = layer.min(LAYERS - 1);
    let slot = slot.min(SLOTS - 1);
    // The layer's own hash decides the rotation, so all five slots share it
    // and are guaranteed to land on five different kinds.  Mixing the slot in
    // first would let two cards on one layer collide on the same kind.
    let cell = mix(
        0x9E37_79B9u32
            .wrapping_add(branch.index() as u32 * 7919)
            .wrapping_add(layer as u32 * 131),
    );
    let seed = mix(cell.wrapping_add(slot as u32 * 17));
    let kinds = branch.kinds();
    let rotate = (cell >> 4) as usize % SLOTS;
    let kind = kinds[(slot + rotate) % SLOTS];
    // Depth 0 is the base value, depth 39 is about 3.3x of it.
    let depth = 1.0 + layer as f32 * 0.06;
    let raw = kind.base() * depth * kind.depth_scale();
    // Flat effects stay whole numbers; percentages keep two decimals so a
    // tenth-layer card does not print the same +12% as the first.
    let amount = if kind.is_percent() {
        (raw * 100.0).round() / 100.0
    } else {
        raw.round()
    };
    let name = kind.names()[(seed >> 8) as usize % 3];
    let icon = kind.icons()[(seed >> 16) as usize % 3];
    let cost = cost(branch, layer);
    Node {
        kind,
        amount,
        name,
        icon,
        cost,
    }
}

/// Price of the node on a given layer.  Layer 0 is cheap enough to buy after a
/// first run; layer 39 is a long-term target rather than a shopping trip.
pub fn cost(_branch: Branch, layer: usize) -> u32 {
    let layer = layer.min(LAYERS - 1) as u32;
    26 + layer * 24
}

/// Everything a full盘 adds up to.  `Player::from_save` applies the flat ones;
/// combat reads the rest where it already reads the matching boon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bonus {
    pub max_hp: i32,
    pub shield_cap: i32,
    pub damage: i32,
    pub crit: f32,
    pub crit_mult: f32,
    pub rate: f32,
    pub dash: f32,
    pub speed: f32,
    pub burn: f32,
    pub chill: f32,
    pub chain: i32,
    pub echo: f32,
    pub luck: f32,
}

impl Bonus {
    fn add(&mut self, node: &Node) {
        match node.kind {
            Kind::MaxHp => self.max_hp += node.amount as i32,
            Kind::ShieldCap => self.shield_cap += node.amount as i32,
            Kind::Damage => self.damage += node.amount as i32,
            Kind::CritChance => self.crit += node.amount,
            Kind::CritMult => self.crit_mult += node.amount,
            Kind::FireRate => self.rate += node.amount,
            Kind::DashCd => self.dash += node.amount,
            Kind::MoveSpeed => self.speed += node.amount,
            Kind::BurnPower => self.burn += node.amount,
            Kind::ChillPower => self.chill += node.amount,
            Kind::ChainJump => self.chain += node.amount as i32,
            Kind::EchoGain => self.echo += node.amount,
            Kind::Luck => self.luck += node.amount,
        }
    }

    /// Clamped so a fully maxed盘 cannot make the game trivial.  The caps are
    /// deliberately far above what a normal run reaches.
    fn clamp(&mut self) {
        self.crit = self.crit.min(0.60);
        self.crit_mult = self.crit_mult.min(1.40);
        self.rate = self.rate.min(0.80);
        self.dash = self.dash.min(0.60);
        self.speed = self.speed.min(0.50);
        self.burn = self.burn.min(1.50);
        self.chill = self.chill.min(1.50);
        self.chain = self.chain.min(3);
        self.echo = self.echo.min(1.00);
        self.luck = self.luck.min(0.60);
    }
}

/// The player's picks: five branches, forty layers each, `UNSET` where the
/// layer has not been bought.
#[derive(Clone, Debug)]
pub struct Talents {
    picks: Vec<u8>,
}

impl Talents {
    /// A fresh盘, every layer unset.
    pub fn new() -> Self {
        Self {
            picks: vec![UNSET; BRANCHES * LAYERS],
        }
    }

    /// Rebuild from a save field, padding a short vector and dropping a long
    /// one — a save written by an older build must not shift the whole盘.
    pub fn from_save(picks: &[u8]) -> Self {
        let mut t = Self::new();
        let n = picks.len().min(t.picks.len());
        t.picks[..n].copy_from_slice(&picks[..n]);
        // A picked value outside the five slots is treated as unset.
        for p in t.picks.iter_mut() {
            if *p != UNSET && *p as usize >= SLOTS {
                *p = UNSET;
            }
        }
        t
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.picks
    }

    fn at(&self, branch: Branch, layer: usize) -> usize {
        branch.index() * LAYERS + layer
    }

    /// How many layers of this branch are done.  Stops at the first gap, so a
    /// hand-edited save cannot skip ahead.
    pub fn level(&self, branch: Branch) -> usize {
        (0..LAYERS)
            .take_while(|&layer| self.picks[self.at(branch, layer)] != UNSET)
            .count()
    }

    /// The slot bought on a finished layer, for the small history strip.
    pub fn pick(&self, branch: Branch, layer: usize) -> Option<usize> {
        let value = self.picks[self.at(branch, layer)];
        (value != UNSET).then_some(value as usize)
    }

    /// Which layer is on offer right now, if the branch is not finished.
    pub fn offer(&self, branch: Branch) -> Option<usize> {
        let level = self.level(branch);
        (level < LAYERS).then_some(level)
    }

    /// The five candidates on offer.
    pub fn offer_nodes(&self, branch: Branch) -> [Node; SLOTS] {
        let layer = self.offer(branch).unwrap_or(LAYERS - 1);
        core::array::from_fn(|slot| node(branch, layer, slot))
    }

    /// Buy `slot` on the branch's current layer.  Returns the cost paid, or
    /// `None` when the branch is finished or that slot is not on offer.
    pub fn install(&mut self, branch: Branch, slot: usize) -> Option<u32> {
        let layer = self.offer(branch)?;
        if slot >= SLOTS {
            return None;
        }
        let at = self.at(branch, layer);
        self.picks[at] = slot as u8;
        Some(node(branch, layer, slot).cost)
    }

    /// Walk every finished layer and add it up.
    pub fn bonus(&self) -> Bonus {
        let mut bonus = Bonus::default();
        for branch in Branch::ALL {
            for layer in 0..LAYERS {
                if let Some(slot) = self.pick(branch, layer) {
                    bonus.add(&node(branch, layer, slot));
                }
            }
        }
        bonus.clamp();
        bonus
    }

    /// Total layers bought across the five branches.
    pub fn total(&self) -> u32 {
        Branch::ALL
            .iter()
            .map(|b| self.level(*b) as u32)
            .sum()
    }
}

impl Default for Talents {
    fn default() -> Self {
        Self::new()
    }
}

/// The盘 for a save.  Kept here so callers never rebuild it by hand.
pub fn of(save: &SaveData) -> Talents {
    Talents::from_save(&save.talents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_has_a_thousand_nodes() {
        assert_eq!(NODE_TOTAL, 1000);
    }

    #[test]
    fn generation_is_stable_across_calls() {
        let a = node(Branch::Force, 12, 3);
        let b = node(Branch::Force, 12, 3);
        assert_eq!(a.name, b.name);
        assert_eq!(a.amount, b.amount);
        assert_eq!(a.cost, b.cost);
        assert_eq!(a.kind, b.kind);
    }

    #[test]
    fn every_node_comes_from_its_own_branch_pool() {
        for branch in Branch::ALL {
            for layer in 0..LAYERS {
                for slot in 0..SLOTS {
                    let n = node(branch, layer, slot);
                    assert!(
                        branch.kinds().contains(&n.kind),
                        "{:?} offers {:?}",
                        branch,
                        n.kind
                    );
                }
            }
        }
    }

    #[test]
    fn every_layer_offers_five_different_kinds() {
        for branch in Branch::ALL {
            for layer in 0..LAYERS {
                let mut seen = Vec::new();
                for slot in 0..SLOTS {
                    let kind = node(branch, layer, slot).kind;
                    assert!(!seen.contains(&kind), "{:?} layer {} repeats a card", branch, layer);
                    seen.push(kind);
                }
                assert_eq!(seen.len(), SLOTS);
            }
        }
    }

    #[test]
    fn deeper_layers_cost_more_and_give_more() {
        let first = node(Branch::Body, 0, 0);
        let deep = node(Branch::Body, 39, 0);
        assert!(deep.cost > first.cost);
        // Same kind on both ends: the deep one must not be weaker.
        let a = node(Branch::Body, 0, 0);
        let same_kind = (0..SLOTS)
            .map(|s| node(Branch::Body, 39, s))
            .find(|n| n.kind == a.kind);
        if let Some(deep_same) = same_kind {
            assert!(deep_same.amount >= a.amount);
        }
    }

    #[test]
    fn a_fresh_board_offers_layer_zero() {
        let t = Talents::new();
        assert_eq!(t.level(Branch::Body), 0);
        assert_eq!(t.offer(Branch::Body), Some(0));
        assert_eq!(t.total(), 0);
        assert_eq!(t.bonus(), Bonus::default());
    }

    #[test]
    fn installing_advances_only_that_branch() {
        let mut t = Talents::new();
        let paid = t.install(Branch::Force, 2).unwrap();
        assert_eq!(paid, cost(Branch::Force, 0));
        assert_eq!(t.level(Branch::Force), 1);
        assert_eq!(t.level(Branch::Body), 0);
        assert_eq!(t.pick(Branch::Force, 0), Some(2));
        assert_eq!(t.total(), 1);
    }

    #[test]
    fn a_layer_cannot_be_bought_twice() {
        let mut t = Talents::new();
        t.install(Branch::Rift, 0).unwrap();
        // The second install lands on the *next* layer, not the same one.
        t.install(Branch::Rift, 1).unwrap();
        assert_eq!(t.level(Branch::Rift), 2);
        assert_eq!(t.pick(Branch::Rift, 0), Some(0));
        assert_eq!(t.pick(Branch::Rift, 1), Some(1));
    }

    #[test]
    fn bonus_adds_up_across_branches() {
        let mut t = Talents::new();
        t.install(Branch::Body, 0).unwrap();
        t.install(Branch::Force, 0).unwrap();
        let bonus = t.bonus();
        // Two purchases must move the total away from zero; which field moves
        // depends on the hash, so the test only insists that something did.
        assert_ne!(bonus, Bonus::default());
    }

    #[test]
    fn short_saves_are_padded_not_shifted() {
        let mut raw = vec![UNSET; BRANCHES * LAYERS];
        // Force's first two layers picked, everything else unset.
        raw[Branch::Force.index() * LAYERS] = 1;
        raw[Branch::Force.index() * LAYERS + 1] = 4;
        let t = Talents::from_save(&raw[..3]);
        assert_eq!(t.level(Branch::Body), 0);
        assert_eq!(t.level(Branch::Force), 0);
        let full = Talents::from_save(&raw);
        assert_eq!(full.level(Branch::Force), 2);
    }

    #[test]
    fn out_of_range_picks_read_as_unset() {
        let mut t = Talents::new();
        t.picks[0] = 9;
        let t = Talents::from_save(&t.picks);
        assert_eq!(t.level(Branch::Body), 0);
    }

    #[test]
    fn a_finished_branch_offers_nothing() {
        let mut t = Talents::new();
        for _ in 0..LAYERS {
            assert!(t.install(Branch::Motion, 0).is_some());
        }
        assert_eq!(t.level(Branch::Motion), LAYERS);
        assert_eq!(t.offer(Branch::Motion), None);
        assert_eq!(t.install(Branch::Motion, 0), None);
    }
}
