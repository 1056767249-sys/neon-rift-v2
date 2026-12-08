//! 一层的房间图：格子上长了什么、门开在哪、哪一间是终点。
//!
//! 一局不是"七格直线"，而是七个楼层，每层一张九乘七的网格。房间从入口
//! 随机游走长出来，四向门双向连通；玩家清完一间才能走进下一间，也可以
//! 退回去走已经清过的房。终点的门在最远的一格上。
//!
//! 这里只放数据和生成，不碰渲染也不碰 `Game`——`Game` 拿着一张 `FloorMap`
//! 决定进门之后刷什么。

use crate::game::NodeKind;

pub const MAP_W: usize = 9;
pub const MAP_H: usize = 7;
pub const CELLS: usize = MAP_W * MAP_H;

/// 门位：左 / 右 / 上 / 下。
pub const DOOR_W: u8 = 1 << 0;
pub const DOOR_E: u8 = 1 << 1;
pub const DOOR_N: u8 = 1 << 2;
pub const DOOR_S: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub x: usize,
    pub y: usize,
}

impl Pos {
    pub const fn new(x: usize, y: usize) -> Self {
        Self { x, y }
    }

    pub fn index(self) -> usize {
        self.y * MAP_W + self.x
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub kind: NodeKind,
    /// 888 池里的房号。特别房也用这间房的背景与材质，只是规矩不同。
    pub room: usize,
    /// 特别房在 128 池里的编号；普通房没有。
    pub special: Option<u8>,
    pub doors: u8,
    pub visited: bool,
    pub cleared: bool,
}

impl Cell {
    pub fn has(&self, door: u8) -> bool {
        self.doors & door != 0
    }
}

/// 四向：dx, dy, 从这边出去的门位, 对面房间接上的门位。
const DIRS: [(i32, i32, u8, u8); 4] = [
    (-1, 0, DOOR_W, DOOR_E),
    (1, 0, DOOR_E, DOOR_W),
    (0, -1, DOOR_N, DOOR_S),
    (0, 1, DOOR_S, DOOR_N),
];

#[allow(dead_code)] // `boss` 只在测试里带路，`count` 留给读数的将来用处
pub struct FloorMap {
    pub cells: [Option<Cell>; CELLS],
    pub start: Pos,
    pub boss: Pos,
    /// 这一层实际长出来的房间数。
    pub count: usize,
}

impl FloorMap {
    /// 还没生成过的一层：只有入口那一格，给 `Game` 的构造用。
    pub fn empty() -> Self {
        let start = Pos::new(MAP_W / 2, MAP_H / 2);
        let mut cells: [Option<Cell>; CELLS] = [None; CELLS];
        cells[start.index()] = Some(Cell {
            kind: NodeKind::Combat,
            room: 0,
            special: None,
            doors: 0,
            visited: true,
            cleared: false,
        });
        Self {
            cells,
            start,
            boss: start,
            count: 1,
        }
    }

    pub fn at(&self, pos: Pos) -> Option<&Cell> {
        self.cells.get(pos.index()).and_then(|cell| cell.as_ref())
    }

    pub fn at_mut(&mut self, pos: Pos) -> Option<&mut Cell> {
        self.cells.get_mut(pos.index()).and_then(|cell| cell.as_mut())
    }

    /// 从 `pos` 沿门走到相邻格，前提是两边都认这扇门。
    pub fn step(&self, pos: Pos, door: u8) -> Option<Pos> {
        let cell = self.at(pos)?;
        if !cell.has(door) {
            return None;
        }
        let (dx, dy, _, far) = DIRS.iter().find(|(_, _, near, _)| *near == door)?;
        let nx = pos.x as i32 + dx;
        let ny = pos.y as i32 + dy;
        if nx < 0 || ny < 0 || nx >= MAP_W as i32 || ny >= MAP_H as i32 {
            return None;
        }
        let next = Pos::new(nx as usize, ny as usize);
        let other = self.at(next)?;
        other.has(*far).then_some(next)
    }

    /// 从 `from` 走到 `to` 的第一步该走哪扇门。BFS，给测试带路：一层的
    /// 房间图有分支，测试不该靠"先试右门"这种运气。
    #[cfg(test)]
    pub fn first_step(&self, from: Pos, to: Pos) -> Option<u8> {
        if from == to {
            return None;
        }
        let mut prev: [Option<(usize, u8)>; CELLS] = [None; CELLS];
        let mut seen = [false; CELLS];
        seen[from.index()] = true;
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(from);
        while let Some(pos) = queue.pop_front() {
            if pos == to {
                break;
            }
            for door in [DOOR_W, DOOR_E, DOOR_N, DOOR_S] {
                if let Some(next) = self.step(pos, door) {
                    if !seen[next.index()] {
                        seen[next.index()] = true;
                        prev[next.index()] = Some((pos.index(), door));
                        queue.push_back(next);
                    }
                }
            }
        }
        let mut cur = to;
        while cur != from {
            let (parent, door) = prev[cur.index()]?;
            if parent == from.index() {
                return Some(door);
            }
            cur = Pos::new(parent % MAP_W, parent / MAP_W);
        }
        None
    }

    /// 这一层还剩几间没清。
    pub fn remaining(&self) -> usize {
        self.cells
            .iter()
            .flatten()
            .filter(|cell| !cell.cleared && cell.kind.is_combat())
            .count()
    }
}

/// 一层的房间数：序章短，中段最长，终章直奔核心。
pub fn rooms_for_floor(floor: usize) -> usize {
    match floor {
        0 => 5,
        1 | 2 => 9,
        3 | 4 => 11,
        5 => 12,
        _ => 6,
    }
}

/// 长出一层。
///
/// 从中心那格开始，每次从已有房间随机挑一间、随机挑一个还没用过的方向，
/// 在那儿接一间新的。这样长出来的图没有孤岛，也不会有走不回去的死路。
pub fn generate(rng: &mut impl FnMut() -> f32, floor: usize) -> FloorMap {
    let start = Pos::new(MAP_W / 2, MAP_H / 2);
    let mut cells: [Option<Cell>; CELLS] = [None; CELLS];
    cells[start.index()] = Some(Cell {
        kind: NodeKind::Combat,
        room: 0,
        special: None,
        doors: 0,
        visited: true,
        cleared: false,
    });
    let target = rooms_for_floor(floor).min(CELLS - 1);
    let mut grown = vec![start];
    let mut guard = 0;
    while grown.len() < target && guard < 4000 {
        guard += 1;
        let pick = (rng() * grown.len() as f32) as usize % grown.len();
        let from = grown[pick];
        let dir = (rng() * 4.0) as usize % 4;
        let (dx, dy, near, far) = DIRS[dir];
        let nx = from.x as i32 + dx;
        let ny = from.y as i32 + dy;
        if nx < 0 || ny < 0 || nx >= MAP_W as i32 || ny >= MAP_H as i32 {
            continue;
        }
        let to = Pos::new(nx as usize, ny as usize);
        if cells[to.index()].is_some() {
            continue;
        }
        // 接上两头：出发的房间开一扇朝这个方向的门，新房间开对面的门。
        if let Some(cell) = cells[from.index()].as_mut() {
            cell.doors |= near;
        }
        cells[to.index()] = Some(Cell {
            kind: NodeKind::Combat,
            room: 0,
            special: None,
            doors: far,
            visited: false,
            cleared: false,
        });
        grown.push(to);
    }

    // 终点：离入口最远、只连一条路的那一间，找不到就退而求其次取最远。
    let boss = farthest_leaf(&cells, start, &grown);

    // 每层一个主题，房号从这个主题的一百一十一套变体里抽；楼层越深，
    // 抽到的深度越深。
    let theme = floor % crate::game::THEME_COUNT;
    let mut map = FloorMap {
        cells,
        start,
        boss,
        count: grown.len(),
    };
    for pos in &grown {
        let roll = rng();
        let special_roll = rng();
        let kind = if *pos == start {
            NodeKind::Combat
        } else if *pos == boss {
            NodeKind::Boss
        } else {
            roll_kind(roll, floor, floor >= 4)
        };
        // 楼层深度与房间深度必须对上：第 0 层只该抽浅层段，不然暂停页会
        // 在序章写着「核层」。每档深度是 9 副骨架 × 4 种词缀 = 36 套，
        // 最后一档再加上三间只挂在最深骨架上的核层房。
        let depth = floor.min(crate::game::DEPTH_COUNT - 1);
        let base = depth * 9 * 4;
        let span = if depth + 1 >= crate::game::DEPTH_COUNT {
            crate::game::VARIANTS_PER_THEME - base
        } else {
            36
        };
        let variant = base + (rng() * span as f32) as usize % span;
        let room = (theme + crate::game::THEME_COUNT * variant).min(crate::game::ROOM_COUNT - 1);
        let special = if kind.is_combat() || kind == NodeKind::Boss {
            None
        } else {
            let count = crate::game::SPECIAL_ROOM_COUNT;
            Some(((special_roll * count as f32) as usize % count) as u8)
        };
        if let Some(cell) = map.at_mut(*pos) {
            cell.kind = kind;
            cell.room = room;
            cell.special = special;
        }
    }
    map
}

/// 类型权重：普通战斗最多，一两个商店/增幅，一两间特别房，视楼层浮动。
fn roll_kind(roll: f32, floor: usize, deep: bool) -> NodeKind {
    // 序章先教人打，不给风险与诅咒。
    let table: &[(f32, NodeKind)] = if floor == 0 {
        &[
            (0.58, NodeKind::Combat),
            (0.24, NodeKind::Boon),
            (0.10, NodeKind::Reward),
            (0.08, NodeKind::Weapon),
        ]
    } else if deep {
        &[
            (0.44, NodeKind::Combat),
            (0.16, NodeKind::Elite),
            (0.10, NodeKind::Trial),
            (0.08, NodeKind::Vault),
            (0.08, NodeKind::Curse),
            (0.06, NodeKind::Risk),
            (0.04, NodeKind::Event),
            (0.02, NodeKind::Shop),
            (0.02, NodeKind::Boon),
        ]
    } else {
        &[
            (0.46, NodeKind::Combat),
            (0.19, NodeKind::Boon),
            (0.08, NodeKind::Elite),
            (0.07, NodeKind::Reward),
            (0.06, NodeKind::Shop),
            (0.05, NodeKind::Weapon),
            (0.04, NodeKind::Event),
            (0.02, NodeKind::Trial),
            (0.02, NodeKind::Vault),
            (0.01, NodeKind::Curse),
        ]
    };
    let mut cursor = 0.0;
    for (weight, kind) in table {
        cursor += weight;
        if roll <= cursor {
            return *kind;
        }
    }
    NodeKind::Combat
}

/// BFS 找最远的一格；同距离时优先取只连一条路的，那才是"尽头"。
fn farthest_leaf(
    cells: &[Option<Cell>; CELLS],
    start: Pos,
    grown: &[Pos],
) -> Pos {
    let mut dist = [usize::MAX; CELLS];
    dist[start.index()] = 0;
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(start);
    while let Some(pos) = queue.pop_front() {
        let here = dist[pos.index()];
        for (dx, dy, near, far) in DIRS {
            if let Some(cell) = cells[pos.index()] {
                if !cell.has(near) {
                    continue;
                }
                let nx = pos.x as i32 + dx;
                let ny = pos.y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= MAP_W as i32 || ny >= MAP_H as i32 {
                    continue;
                }
                let next = Pos::new(nx as usize, ny as usize);
                if let Some(other) = cells[next.index()] {
                    if !other.has(far) {
                        continue;
                    }
                    if dist[next.index()] == usize::MAX {
                        dist[next.index()] = here + 1;
                        queue.push_back(next);
                    }
                }
            }
        }
    }
    let mut best = start;
    let mut best_key = (0usize, 0usize);
    for pos in grown {
        if *pos == start {
            continue;
        }
        let d = dist[pos.index()];
        if d == usize::MAX {
            continue;
        }
        let doors = cells[pos.index()].map(|cell| cell.doors.count_ones()).unwrap_or(0);
        // 远的优先；一样远时门少的优先（尽头）。
        let key = (d, 4 - doors as usize);
        if key > best_key {
            best_key = key;
            best = *pos;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(seed: &mut u32) -> impl FnMut() -> f32 + '_ {
        move || {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            (*seed & 0xFFFF) as f32 / 65535.0
        }
    }

    #[test]
    fn every_floor_is_one_connected_component() {
        for floor in 0..7 {
            let mut seed = 0x1234_5678u32 + floor as u32;
            let mut roll = rng(&mut seed);
            let map = generate(&mut roll, floor);
            assert!(map.count >= 4, "floor {floor} grew only {} rooms", map.count);
            // 从入口出发，每一间都要走得到。
            let mut seen = [false; CELLS];
            let mut queue = std::collections::VecDeque::new();
            seen[map.start.index()] = true;
            queue.push_back(map.start);
            while let Some(pos) = queue.pop_front() {
                for door in [DOOR_W, DOOR_E, DOOR_N, DOOR_S] {
                    if let Some(next) = map.step(pos, door) {
                        if !seen[next.index()] {
                            seen[next.index()] = true;
                            queue.push_back(next);
                        }
                    }
                }
            }
            for (index, cell) in map.cells.iter().enumerate() {
                if cell.is_some() {
                    assert!(seen[index], "floor {floor} room {index} is cut off");
                }
            }
        }
    }

    #[test]
    fn the_boss_sits_at_the_far_end() {
        for floor in 1..7 {
            let mut seed = 0x9e37_79b9u32 + floor as u32;
            let mut roll = rng(&mut seed);
            let map = generate(&mut roll, floor);
            let cell = map.at(map.boss).expect("boss cell");
            assert_eq!(cell.kind, NodeKind::Boss);
            assert_ne!(map.boss, map.start);
        }
    }

    #[test]
    fn doors_are_two_way() {
        let mut seed = 0xbeef_1234u32;
        let mut roll = rng(&mut seed);
        let map = generate(&mut roll, 3);
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                let pos = Pos::new(x, y);
                let Some(cell) = map.at(pos) else { continue };
                for door in [DOOR_W, DOOR_E, DOOR_N, DOOR_S] {
                    if !cell.has(door) {
                        continue;
                    }
                    let next = map.step(pos, door).expect("door leads somewhere");
                    // 走回来必须还认这扇门。
                    let back = match door {
                        DOOR_W => DOOR_E,
                        DOOR_E => DOOR_W,
                        DOOR_N => DOOR_S,
                        _ => DOOR_N,
                    };
                    assert!(map.at(next).expect("cell").has(back));
                }
            }
        }
    }
}

