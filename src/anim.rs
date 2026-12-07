//! Frame-by-frame pose tracks for the hand-cut sprites.
//!
//! The concept sheets only ever gave us one still pose per character, so the
//! motion is rebuilt the way 16-bit games faked it: every sprite is sliced into
//! an upper body and a lower body, and each animation frame is a deliberate
//! whole-pixel step of those two slices. The lower slice is additionally sheared
//! in horizontal bands, so legs swing from the hip instead of sliding sideways.
//! Nothing here interpolates, because fractional offsets with point sampling
//! make pixel art shimmer.

use crate::game::{Enemy, EnemyKind, Player};

/// One animation frame's displacement, measured in whole pixels.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Where the upper body is sliced off the texture, 0..1 from the top.
    pub split: f32,
    /// Vertical lift of the upper body.
    pub bob: f32,
    /// Horizontal shift of the upper body along the facing axis.
    pub lean: f32,
    /// Horizontal shift of the lower body at the hip.
    pub leg_dx: f32,
    /// Extra horizontal shift accumulated by the foot, i.e. the leg's swing.
    pub leg_lean: f32,
    /// Vertical shift of the lower body, used to keep feet planted or tucked.
    pub leg_dy: f32,
    /// Height multiplier for the upper body; below 1.0 is a squash.
    pub squash: f32,
    /// Draw alpha, so ghosts can read as translucent.
    pub alpha: u8,
    /// Where the head is cut off the upper body, 0.0 disables the cut.
    pub head_split: f32,
    /// Extra horizontal shift for the head, so it can lead or lag the body.
    pub head_dx: f32,
    /// Extra vertical shift for the head.
    pub head_dy: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            split: 0.6,
            bob: 0.0,
            lean: 0.0,
            leg_dx: 0.0,
            leg_lean: 0.0,
            leg_dy: 0.0,
            squash: 1.0,
            alpha: 255,
            head_split: 0.0,
            head_dx: 0.0,
            head_dy: 0.0,
        }
    }
}

impl Pose {
    fn new(split: f32) -> Self {
        Self {
            split,
            ..Self::default()
        }
    }

    fn bob(mut self, value: f32) -> Self {
        self.bob = value;
        self
    }

    fn lean(mut self, value: f32) -> Self {
        self.lean = value;
        self
    }

    fn step(mut self, dx: f32, dy: f32) -> Self {
        self.leg_dx = dx;
        self.leg_dy = dy;
        self
    }

    fn swing(mut self, value: f32) -> Self {
        self.leg_lean = value;
        self
    }

    fn squash(mut self, value: f32) -> Self {
        self.squash = value;
        self
    }

    fn alpha(mut self, value: u8) -> Self {
        self.alpha = value;
        self
    }

    /// Enable the head cut and nudge the head relative to the torso.
    fn head(mut self, split: f32, dx: f32, dy: f32) -> Self {
        self.head_split = split;
        self.head_dx = dx;
        self.head_dy = dy;
        self
    }
}

/// Quantise a frame clock into a looping frame index.
fn frame(clock: f32, count: usize) -> usize {
    let n = count as i32;
    if n <= 1 {
        return 0;
    }
    (clock.floor() as i32).rem_euclid(n) as usize
}

// ---------------------------------------------------------------------------
// Karen
// ---------------------------------------------------------------------------

/// The player stand-in from the concept sheet: a slim courier in a cyan jacket.
pub fn player(player: &Player) -> Pose {
    let clock = player.anim;

    // Dash: a long ground-eating stride with the torso thrown forward.
    if player.dash_time > 0.0 {
        return match frame(clock, 4) {
            0 => Pose::new(0.62).lean(4.0).step(0.0, 0.0).swing(6.0).head(0.29, 0.0, 0.0),
            1 => Pose::new(0.62).lean(4.0).bob(-3.0).step(0.0, 3.0).swing(-2.0).head(0.29, 1.0, -1.0),
            2 => Pose::new(0.62).lean(4.0).step(0.0, 0.0).swing(-6.0).head(0.29, 0.0, 0.0),
            _ => Pose::new(0.62).lean(4.0).bob(-3.0).step(0.0, 3.0).swing(2.0).head(0.29, 1.0, -1.0),
        };
    }

    // Airborne: rising tucks the legs up, falling lets them hang.
    if !player.on_ground {
        return if player.vy < 0.0 {
            Pose::new(0.62).lean(1.0).bob(-1.0).step(0.0, -3.0).swing(3.0).head(0.29, 0.0, -1.0)
        } else {
            Pose::new(0.62).step(0.0, -1.0).swing(-1.0).head(0.29, 0.0, 1.0)
        };
    }

    // Grounded run: four frames, hip swing leading and body lift between them.
    if player.vx.abs() > 12.0 {
        return match frame(clock, 4) {
            0 => Pose::new(0.62).lean(2.0).step(1.0, 0.0).swing(5.0).head(0.29, 1.0, 0.0),
            1 => Pose::new(0.62).lean(3.0).bob(-2.0).step(0.0, 2.0).head(0.29, 0.0, -1.0),
            2 => Pose::new(0.62).lean(2.0).step(-1.0, 0.0).swing(-5.0).head(0.29, -1.0, 0.0),
            _ => Pose::new(0.62).lean(3.0).bob(-2.0).step(0.0, 2.0).head(0.29, 0.0, -1.0),
        };
    }

    // Idle: a slow four-frame breath with a small weight shift.
    match frame(clock, 4) {
        0 => Pose::new(0.62).head(0.29, 0.0, 0.0),
        1 => Pose::new(0.62).bob(-1.0).step(0.0, 1.0).lean(1.0).swing(2.0).head(0.29, 1.0, 0.0),
        2 => Pose::new(0.62).bob(-1.0).step(0.0, 1.0).squash(0.98).swing(1.0).head(0.29, 2.0, -1.0),
        _ => Pose::new(0.62).lean(-1.0).swing(-2.0).head(0.29, 1.0, 0.0),
    }
}

// ---------------------------------------------------------------------------
// Enemies
// ---------------------------------------------------------------------------

pub fn enemy(enemy: &Enemy) -> Pose {
    match enemy.kind {
        // Hovering drone: floats on a slow four-frame bob, rotor wash wobbling
        // the lower plate on alternate frames.
        EnemyKind::Drone => match frame(enemy.phase * 0.55, 4) {
            0 => Pose::new(0.5),
            1 => Pose::new(0.5).bob(-2.0),
            2 => Pose::new(0.5).bob(-3.0).step(0.0, 1.0),
            _ => Pose::new(0.5).bob(-1.0).step(1.0, 1.0),
        },
        // Shambler: every frame is a little off balance, and that is the point.
        EnemyKind::Zombie => match frame(enemy.phase * 0.7, 4) {
            0 => Pose::new(0.56).lean(2.0).swing(6.0).head(0.3, 1.0, 0.0),
            1 => Pose::new(0.56).bob(-2.0).lean(1.0).step(0.0, 2.0).swing(-1.0).head(0.3, 0.0, -1.0),
            2 => Pose::new(0.56).lean(-2.0).swing(-6.0).head(0.3, -1.0, 0.0),
            _ => Pose::new(0.56).bob(-2.0).lean(-1.0).step(0.0, 2.0).swing(1.0).head(0.3, 0.0, -1.0),
        },
        // Wraith: the lower body trails the float on a six-frame wave.
        EnemyKind::Ghost => match frame(enemy.phase * 0.5, 6) {
            0 => Pose::new(0.42).alpha(210),
            1 => Pose::new(0.42).bob(-3.0).step(0.0, 2.0).swing(5.0).squash(1.02).alpha(210),
            2 => Pose::new(0.42).bob(-5.0).step(0.0, 3.0).swing(9.0).squash(1.05).alpha(200),
            3 => Pose::new(0.42).bob(-3.0).step(0.0, 2.0).swing(4.0).squash(1.02).alpha(210),
            4 => Pose::new(0.42).bob(-1.0).step(0.0, 1.0).swing(-4.0).alpha(218),
            _ => Pose::new(0.42).step(0.0, 0.0).swing(-8.0).squash(0.98).alpha(226),
        },
        // Gunner: braced stance, breathing, with a kick right after it fires.
        EnemyKind::Shooter => {
            if enemy.fire_timer < 0.12 {
                return Pose::new(0.52).lean(-3.0).bob(-1.0);
            }
            match frame(enemy.phase * 0.9, 4) {
                0 => Pose::new(0.52),
                1 => Pose::new(0.52).bob(-2.0).lean(1.0).step(0.0, 2.0),
                2 => Pose::new(0.52).bob(-2.0).lean(1.0).step(0.0, 2.0).squash(0.99),
                _ => Pose::new(0.52).lean(-1.0),
            }
        }
        // Ad Hunter: a heavy frame that shifts its weight instead of walking.
        EnemyKind::Elite => match frame(enemy.phase * 0.8, 4) {
            0 => Pose::new(0.6),
            1 => Pose::new(0.6).bob(-2.0).lean(1.0).step(1.0, 2.0).swing(2.0),
            2 => Pose::new(0.6).bob(-3.0).step(0.0, 3.0),
            _ => Pose::new(0.6).bob(-1.0).lean(-1.0).step(-1.0, 1.0).swing(-2.0),
        },
        // Blade Reaper: a fast four-frame sprint with wide heel strikes.
        EnemyKind::Blade => match frame(enemy.phase * 1.7, 4) {
            0 => Pose::new(0.58).lean(3.0).swing(7.0).head(0.28, 2.0, 0.0),
            1 => Pose::new(0.58).lean(3.0).bob(-3.0).step(0.0, 3.0).swing(0.0).head(0.28, 1.0, -1.0),
            2 => Pose::new(0.58).lean(3.0).swing(-7.0).head(0.28, 2.0, 0.0),
            _ => Pose::new(0.58).lean(3.0).bob(-3.0).step(0.0, 3.0).swing(0.0).head(0.28, 1.0, -1.0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_index_wraps_and_handles_negatives() {
        assert_eq!(frame(0.0, 4), 0);
        assert_eq!(frame(3.9, 4), 3);
        assert_eq!(frame(4.0, 4), 0);
        assert_eq!(frame(-1.0, 4), 3);
    }

    #[test]
    fn idle_player_keeps_feet_on_the_floor() {
        let mut karen = Player::default();
        karen.on_ground = true;
        for tick in 0..64 {
            karen.anim = tick as f32;
            let p = player(&karen);
            // A lift of the upper body is always paid back by the lower slice,
            // otherwise the sprite would float off the ground.
            assert_eq!(p.bob + p.leg_dy, 0.0);
            assert!(p.bob.abs() <= 2.0);
        }
    }

    #[test]
    fn run_cycle_swings_the_legs_both_ways() {
        let mut karen = Player::default();
        karen.on_ground = true;
        karen.vx = 170.0;
        let mut swings = Vec::new();
        for tick in 0..4 {
            karen.anim = tick as f32;
            swings.push(player(&karen).leg_lean);
        }
        assert!(swings.iter().any(|s| *s > 0.0));
        assert!(swings.iter().any(|s| *s < 0.0));
    }

    #[test]
    fn ghosts_draw_translucent() {
        let ghost = Enemy::new(EnemyKind::Ghost, 0.0, 0.0);
        assert!(enemy(&ghost).alpha < 255);
    }
}
