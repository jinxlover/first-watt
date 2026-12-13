use crate::{idx, valley, CELL, N};

/// How far down the player can dig before hitting rock, in metres.
pub const SOIL: f32 = 3.0;

pub struct Terrain {
    pub h: Vec<f32>,
    /// Digging stops here.
    pub rock: Vec<f32>,
    /// Bumped by every change, so the drawing code knows what to rebuild.
    pub version: u32,
}

impl Terrain {
    pub fn from_fn(f: impl Fn(f32, f32) -> f32) -> Self {
        let mut h = Vec::with_capacity(N * N);
        for iz in 0..N {
            for ix in 0..N {
                h.push(f(ix as f32 * CELL, iz as f32 * CELL));
            }
        }
        let rock = h.iter().map(|v| v - SOIL).collect();
        Terrain { h, rock, version: 0 }
    }

    pub fn valley() -> Self {
        Self::from_fn(valley::height)
    }

    /// Ground height at any point, clamped at the map's edges.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        sample(&self.h, x, z)
    }

    /// Ground height before any digging.
    pub fn original(&self, x: f32, z: f32) -> f32 {
        sample(&self.rock, x, z) + SOIL
    }

    pub fn normal(&self, x: f32, z: f32) -> [f32; 3] {
        let e = CELL;
        let dx = self.height(x - e, z) - self.height(x + e, z);
        let dz = self.height(x, z - e) - self.height(x, z + e);
        let (nx, ny, nz) = (dx, 2.0 * e, dz);
        let l = (nx * nx + ny * ny + nz * nz).sqrt();
        [nx / l, ny / l, nz / l]
    }

    /// Lowers the ground in a round scoop. Returns the volume removed in m3.
    pub fn dig(&mut self, x: f32, z: f32, radius: f32, depth: f32) -> f32 {
        let mut moved = 0.0;
        for (i, w) in brush(x, z, radius) {
            let cut = (depth * w).min(self.h[i] - self.rock[i]).max(0.0);
            self.h[i] -= cut;
            moved += cut;
        }
        self.version += 1;
        moved * CELL * CELL
    }

    /// Lets freshly tipped soil slump until no pile is steeper than about 45 degrees.
    pub fn settle(&mut self, x: f32, z: f32, radius: f32) {
        let cells = brush(x, z, radius);
        for _ in 0..4 {
            for &(i, _) in &cells {
                let (ix, iz) = (i % N, i / N);
                for (a, b) in [(ix + 1, iz), (ix.wrapping_sub(1), iz), (ix, iz + 1), (ix, iz.wrapping_sub(1))] {
                    if a >= N || b >= N {
                        continue;
                    }
                    let j = idx(a, b);
                    let loose = self.h[i] - (self.rock[i] + SOIL);
                    let slip = ((self.h[i] - self.h[j] - CELL) * 0.5).min(loose);
                    if slip > 0.0 {
                        self.h[i] -= slip;
                        self.h[j] += slip;
                    }
                }
            }
        }
    }

    /// Piles up a volume of soil in a round mound. Returns the volume placed in m3.
    pub fn dump(&mut self, x: f32, z: f32, radius: f32, volume: f32) -> f32 {
        let cells = brush(x, z, radius);
        let total: f32 = cells.iter().map(|c| c.1).sum();
        if total <= 0.0 {
            return 0.0;
        }
        for (i, w) in cells {
            self.h[i] += volume * w / total / (CELL * CELL);
        }
        self.version += 1;
        volume
    }
}

/// Cells within `radius`, each weighted 1 at the centre falling to 0 at the rim.
fn brush(x: f32, z: f32, radius: f32) -> Vec<(usize, f32)> {
    let mut out = Vec::new();
    let lo = |v: f32| ((v - radius) / CELL).floor().max(0.0) as usize;
    let hi = |v: f32| (((v + radius) / CELL).ceil().max(0.0) as usize).min(N - 1);
    for iz in lo(z)..=hi(z) {
        for ix in lo(x)..=hi(x) {
            let (dx, dz) = (ix as f32 * CELL - x, iz as f32 * CELL - z);
            let t = (dx * dx + dz * dz) / (radius * radius);
            if t < 1.0 {
                out.push((idx(ix, iz), 1.0 - t * t));
            }
        }
    }
    out
}

pub fn sample(g: &[f32], x: f32, z: f32) -> f32 {
    let max = (N - 1) as f32 - 0.001;
    let (gx, gz) = ((x / CELL).clamp(0.0, max), (z / CELL).clamp(0.0, max));
    let (ix, iz) = (gx as usize, gz as usize);
    let (tx, tz) = (gx - ix as f32, gz - iz as f32);
    let a = g[idx(ix, iz)] * (1.0 - tx) + g[idx(ix + 1, iz)] * tx;
    let b = g[idx(ix, iz + 1)] * (1.0 - tx) + g[idx(ix + 1, iz + 1)] * tx;
    a * (1.0 - tz) + b * tz
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dig_lowers_and_returns_volume() {
        let mut t = Terrain::from_fn(|_, _| 10.0);
        let before: f32 = t.h.iter().map(|h| h - 10.0).sum();
        let v = t.dig(40.0, 40.0, 1.5, 0.5);
        let after: f32 = t.h.iter().map(|h| h - 10.0).sum();
        assert!(v > 0.0 && t.height(40.0, 40.0) < 9.6);
        assert!((v - (before - after) * CELL * CELL).abs() < v * 0.01);
    }

    #[test]
    fn dig_stops_at_bedrock() {
        let mut t = Terrain::from_fn(|_, _| 10.0);
        for _ in 0..50 {
            t.dig(40.0, 40.0, 1.5, 0.5);
        }
        assert!((t.height(40.0, 40.0) - (10.0 - SOIL)).abs() < 0.01);
        assert!(t.dig(40.0, 40.0, 0.4, 0.5) < 1e-4);
    }

    #[test]
    fn dump_conserves_volume() {
        let mut t = Terrain::from_fn(|_, _| 10.0);
        let v = t.dump(30.0, 30.0, 1.2, 0.3);
        let rise: f32 = t.h.iter().map(|h| h - 10.0).sum::<f32>() * CELL * CELL;
        assert!((v - 0.3).abs() < 1e-6 && (rise - 0.3).abs() < 0.003);
    }

    #[test]
    fn piles_slump_and_cliffs_do_not() {
        let mut t = Terrain::from_fn(|_, _| 10.0);
        for _ in 0..40 {
            t.dump(30.0, 30.0, 1.2, 0.3);
            t.settle(30.0, 30.0, 6.0);
        }
        let rise: f32 = t.h.iter().map(|h| h - 10.0).sum::<f32>() * CELL * CELL;
        assert!((rise - 12.0).abs() < 0.1, "{rise}");
        assert!(t.height(30.0, 30.0) < 13.5, "{}", t.height(30.0, 30.0));
        let mut v = Terrain::valley();
        let before = v.h.clone();
        v.settle(50.0, 35.0, 5.0);
        assert!(v.h == before);
    }

    #[test]
    fn valley_has_both_drops() {
        let t = Terrain::valley();
        let [x, z] = valley::CLIFF_TOP;
        let big = t.height(x + 4.0, z) - t.height(x + 4.0, z + 8.0);
        let [x, z] = valley::LEDGE;
        let small = t.height(x, z) - t.height(x, z + 4.0);
        assert!(big >= 12.0, "main drop is {big}");
        assert!(small >= 4.0, "ledge drop is {small}");
    }

    #[test]
    fn digging_off_the_map_is_harmless() {
        let mut t = Terrain::valley();
        assert_eq!(t.dig(-50.0, 500.0, 1.5, 0.5), 0.0);
    }
}
