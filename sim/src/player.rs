//! Walking about on foot.
use crate::{terrain::Terrain, SIZE};

pub const EYE: f32 = 1.7;
const WALK: f32 = 3.6;
const RUN: f32 = 6.5;
/// Steepest climb, as rise over run (about 50 degrees).
const STEEP: f32 = 1.2;
const MARGIN: f32 = 2.0;

#[derive(Default, Clone, Copy)]
pub struct Walk {
    pub forward: f32,
    pub right: f32,
    pub run: bool,
    pub jump: bool,
}

pub struct Player {
    /// Feet position.
    pub pos: [f32; 3],
    /// 0 looks towards -z; positive turns right.
    pub yaw: f32,
    pub pitch: f32,
    fall: f32,
}

impl Player {
    pub fn at(t: &Terrain, x: f32, z: f32, yaw: f32) -> Self {
        Player { pos: [x, t.height(x, z), z], yaw, pitch: 0.0, fall: 0.0 }
    }

    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx) % std::f32::consts::TAU;
        self.pitch = (self.pitch - dy).clamp(-1.5, 1.5);
    }

    pub fn forward(&self) -> [f32; 3] {
        let c = self.pitch.cos();
        [self.yaw.sin() * c, self.pitch.sin(), -self.yaw.cos() * c]
    }

    pub fn update(&mut self, t: &Terrain, w: Walk, dt: f32) {
        let (s, c) = self.yaw.sin_cos();
        let (mut vx, mut vz) = (s * w.forward + c * w.right, -c * w.forward + s * w.right);
        let len = (vx * vx + vz * vz).sqrt();
        if len > 0.01 {
            let k = if w.run { RUN } else { WALK } / len.max(1.0);
            vx *= k;
            vz *= k;
            // Blocked by a steep bank, slide along it instead.
            for (mx, mz) in [(vx, vz), (vx, 0.0), (0.0, vz)] {
                if self.can_go(t, mx, mz) {
                    self.pos[0] = (self.pos[0] + mx * dt).clamp(MARGIN, SIZE - MARGIN);
                    self.pos[2] = (self.pos[2] + mz * dt).clamp(MARGIN, SIZE - MARGIN);
                    break;
                }
            }
        }
        let ground = t.height(self.pos[0], self.pos[2]);
        let standing = self.pos[1] <= ground + 0.25 && self.fall <= 0.0;
        if standing {
            self.fall = if w.jump { 4.2 } else { 0.0 };
        }
        if standing && !w.jump {
            self.pos[1] = ground;
        } else {
            self.fall -= crate::G * dt;
            self.pos[1] += self.fall * dt;
            if self.pos[1] <= ground {
                self.pos[1] = ground;
                self.fall = 0.0;
            }
        }
    }

    fn can_go(&self, t: &Terrain, vx: f32, vz: f32) -> bool {
        let l = (vx * vx + vz * vz).sqrt();
        if l < 0.01 {
            return false;
        }
        let reach = 0.8;
        let ahead = t.height(self.pos[0] + vx / l * reach, self.pos[2] + vz / l * reach);
        // A player can always scramble out of a hole they dug, up to where the ground used to be.
        let from = self.pos[1].max(t.original(self.pos[0], self.pos[2]));
        ahead - from < STEEP * reach
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::valley;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn player_never_below_ground() {
        let mut t = Terrain::valley();
        let mut p = Player::at(&t, 34.0, 84.0, 0.3);
        for k in 0..600 {
            if k % 20 == 0 {
                t.dig(p.pos[0], p.pos[2], 1.2, 0.3);
            }
            p.yaw += 0.01;
            p.update(&t, Walk { forward: 1.0, run: k % 3 == 0, jump: k % 90 == 0, ..Default::default() }, DT);
            assert!(p.pos[1] >= t.height(p.pos[0], p.pos[2]) - 1e-3);
        }
    }

    #[test]
    fn a_dug_pit_can_be_climbed_out_of() {
        for way in 0..8 {
            let mut t = Terrain::valley();
            for _ in 0..40 {
                t.dig(40.0, 78.0, 1.1, 0.4);
            }
            let mut p = Player::at(&t, 40.0, 78.0, way as f32 * 0.785);
            assert!(p.pos[1] < t.original(40.0, 78.0) - 2.5);
            for _ in 0..180 {
                p.update(&t, Walk { forward: 1.0, ..Default::default() }, DT);
            }
            assert!((p.pos[0] - 40.0).hypot(p.pos[2] - 78.0) > 3.0, "stuck at {:?}", p.pos);
        }
    }

    #[test]
    fn cliff_cannot_be_climbed() {
        let t = Terrain::valley();
        let mut p = Player::at(&t, 52.0, 44.0, 0.0);
        for _ in 0..1200 {
            p.update(&t, Walk { forward: 1.0, run: true, ..Default::default() }, DT);
        }
        assert!(p.pos[1] < 12.0, "climbed to {}", p.pos[1]);
    }

    #[test]
    fn ramp_reaches_the_plateau() {
        let t = Terrain::valley();
        let mut p = Player::at(&t, 83.0, 86.0, 0.0);
        for _ in 0..2400 {
            p.update(&t, Walk { forward: 1.0, ..Default::default() }, DT);
        }
        assert!(p.pos[1] > 18.0, "only reached {:?}", p.pos);
        assert!(p.pos[2] < valley::CLIFF_TOP[1]);
    }
}
