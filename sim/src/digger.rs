//! The excavator.
use crate::{terrain::Terrain, SIZE};
use std::f32::consts::{PI, TAU};

/// Bucket size in m3.
pub const BUCKET: f32 = 0.8;
const SPEED: f32 = 3.0;
const TURN: f32 = 1.1;
const SWING: f32 = 2.2;
const REACH: [f32; 2] = [2.6, 7.0];
const DIG_RADIUS: f32 = 1.1;
/// m3 per second
const DIG_RATE: f32 = 1.2;
const DUMP_RATE: f32 = 2.5;
/// Steepest climb, as rise over run.
const STEEP: f32 = 0.9;

pub struct Digger {
    pub pos: [f32; 3],
    /// Way the tracks point. 0 is towards -z.
    pub heading: f32,
    /// Way the cab and arm point.
    pub swing: f32,
    pub reach: f32,
    pub load: f32,
}

fn turn_to(from: f32, to: f32, most: f32) -> f32 {
    let d = (to - from + PI).rem_euclid(TAU) - PI;
    from + d.clamp(-most, most)
}

impl Digger {
    pub fn at(t: &Terrain, x: f32, z: f32, heading: f32) -> Self {
        Digger { pos: [x, t.height(x, z), z], heading, swing: heading, reach: 4.0, load: 0.0 }
    }

    /// Ground point under the bucket.
    pub fn bucket(&self) -> [f32; 2] {
        [self.pos[0] + self.swing.sin() * self.reach, self.pos[2] - self.swing.cos() * self.reach]
    }

    pub fn drive(&mut self, t: &Terrain, forward: f32, turn: f32, dt: f32) {
        self.heading += turn * TURN * dt;
        self.swing += turn * TURN * dt;
        let (s, c) = self.heading.sin_cos();
        let way = forward.signum();
        let ahead = t.height(self.pos[0] + s * way * 1.5, self.pos[2] - c * way * 1.5);
        if forward != 0.0 && (ahead - self.pos[1]).abs() < STEEP * 1.5 {
            self.pos[0] = (self.pos[0] + s * forward * SPEED * dt).clamp(4.0, SIZE - 4.0);
            self.pos[2] = (self.pos[2] - c * forward * SPEED * dt).clamp(4.0, SIZE - 4.0);
        }
        // Rest on the average of the ground under the tracks.
        let mut y = 0.0;
        for (a, b) in [(1.0, 0.8), (1.0, -0.8), (-1.0, 0.8), (-1.0, -0.8)] {
            y += t.height(self.pos[0] + s * a + c * b, self.pos[2] - c * a + s * b) * 0.25;
        }
        self.pos[1] += (y - self.pos[1]) * (dt * 10.0).min(1.0);
    }

    /// Swings the arm towards a point on the ground.
    pub fn aim(&mut self, x: f32, z: f32, dt: f32) {
        let (dx, dz) = (x - self.pos[0], z - self.pos[2]);
        self.swing = turn_to(self.swing, dx.atan2(-dz), SWING * dt);
        let want = dx.hypot(dz).clamp(REACH[0], REACH[1]);
        self.reach += (want - self.reach).clamp(-4.5 * dt, 4.5 * dt);
    }

    /// Digs at the bucket until it is full. Returns the m3 taken.
    pub fn dig(&mut self, t: &mut Terrain, dt: f32) -> f32 {
        let want = (DIG_RATE * dt).min(BUCKET - self.load);
        if want <= 1e-4 {
            return 0.0;
        }
        let [x, z] = self.bucket();
        // The scoop's shape holds two thirds of its radius squared times pi.
        let got = t.dig(x, z, DIG_RADIUS, want / (PI * DIG_RADIUS * DIG_RADIUS * 2.0 / 3.0));
        self.load = (self.load + got).min(BUCKET);
        got
    }

    /// Tips soil out at the bucket. Returns the m3 tipped.
    pub fn dump(&mut self, t: &mut Terrain, dt: f32) -> f32 {
        let out = (DUMP_RATE * dt).min(self.load);
        if out <= 1e-4 {
            self.load = 0.0;
            return 0.0;
        }
        let [x, z] = self.bucket();
        t.dump(x, z, 1.3, out);
        t.settle(x, z, 2.5);
        self.load -= out;
        out
    }

    /// Where the driver stands after climbing out.
    pub fn step_out(&self) -> [f32; 2] {
        let (s, c) = self.heading.sin_cos();
        [(self.pos[0] - c * 2.3).clamp(2.0, SIZE - 2.0), (self.pos[2] - s * 2.3).clamp(2.0, SIZE - 2.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_never_overfills_and_soil_is_conserved() {
        let mut t = Terrain::from_fn(|_, _| 10.0);
        let mut d = Digger::at(&t, 40.0, 40.0, 0.0);
        let total = |t: &Terrain| t.h.iter().map(|h| (h - 10.0) as f64).sum::<f64>() as f32 * 0.25;
        for _ in 0..300 {
            d.dig(&mut t, 1.0 / 60.0);
            assert!(d.load <= BUCKET + 1e-4);
        }
        assert!((d.load - BUCKET).abs() < 0.01);
        assert!((total(&t) + BUCKET).abs() < 0.02, "{}", total(&t));
        d.swing = 1.5;
        for _ in 0..300 {
            d.dump(&mut t, 1.0 / 60.0);
        }
        assert!(d.load == 0.0 && total(&t).abs() < 0.02, "{}", total(&t));
    }

    #[test]
    fn excavator_rests_on_slope() {
        let t = Terrain::from_fn(|x, _| x * 0.3);
        let mut d = Digger::at(&t, 40.0, 40.0, 1.0);
        for _ in 0..120 {
            d.drive(&t, 1.0, 0.2, 1.0 / 60.0);
        }
        assert!((d.pos[1] - t.height(d.pos[0], d.pos[2])).abs() < 0.2);
    }

    #[test]
    fn arm_takes_the_short_way_round() {
        let t = Terrain::from_fn(|_, _| 0.0);
        let mut d = Digger::at(&t, 40.0, 40.0, 3.0);
        d.aim(40.0 - 1.0, 40.0 + 5.0, 0.1);
        assert!(d.swing > 3.0);
    }
}
