//! Shallow water on the terrain grid, using the local-inertia form of the shallow water equations
//! (Bates, Horritt and Fewtrell, 2010). Water runs downhill, slows by bed friction, and is never created or lost
//! except at the spring and the outlet.

use crate::{
    idx,
    machine::WHEEL_SIZE,
    terrain::{sample, Terrain},
    valley, CELL, G, N,
};

/// Largest step the solver takes, in seconds.
pub const MAX_STEP: f32 = 1.0 / 30.0;
/// Manning roughness of a stony stream bed.
const ROUGH: f32 = 0.04;
/// Films thinner than this don't flow.
const DRY: f32 = 0.001;

pub struct Water {
    /// Depth of water in each cell, in metres.
    pub d: Vec<f32>,
    /// Flow to the next cell in x and in z, in m2/s (per metre of width).
    qx: Vec<f32>,
    qz: Vec<f32>,
    /// Spring output in m3/s.
    pub spring: f32,
}

impl Water {
    pub fn dry() -> Self {
        Water { d: vec![0.0; N * N], qx: vec![0.0; N * N], qz: vec![0.0; N * N], spring: 0.0 }
    }

    /// The valley's stream, already running.
    pub fn new(t: &Terrain) -> Self {
        let mut w = Self::dry();
        w.spring = valley::SPRING_FLOW;
        for _ in 0..(240.0 / MAX_STEP) as usize {
            w.step(t, MAX_STEP);
        }
        w
    }

    /// Advances by `dt` seconds, split into safe steps.
    pub fn step(&mut self, t: &Terrain, dt: f32) {
        let n = (dt / MAX_STEP).ceil().max(1.0);
        for _ in 0..n as usize {
            self.substep(t, dt / n);
        }
    }

    fn substep(&mut self, t: &Terrain, dt: f32) {
        if self.spring > 0.0 {
            let [sx, sz] = valley::SPRING;
            let (ix, iz) = ((sx / CELL) as usize, (sz / CELL) as usize);
            for oz in 0..3 {
                for ox in 0..3 {
                    self.d[idx(ix + ox - 1, iz + oz - 1)] += self.spring * dt / (9.0 * CELL * CELL);
                }
            }
        }
        let d = &self.d;
        let flow = |q: f32, a: usize, b: usize| -> f32 {
            if d[a] <= DRY && d[b] <= DRY {
                return 0.0;
            }
            let (sa, sb) = (t.h[a] + d[a], t.h[b] + d[b]);
            let depth = sa.max(sb) - t.h[a].max(t.h[b]);
            if depth <= DRY {
                return 0.0;
            }
            let pushed = q - G * depth * dt * (sb - sa) / CELL;
            pushed / (1.0 + G * dt * ROUGH * ROUGH * q.abs() / (depth * depth * depth.cbrt()))
        };
        for iz in 0..N {
            for ix in 0..N {
                let i = idx(ix, iz);
                if ix + 1 < N {
                    self.qx[i] = flow(self.qx[i], i, i + 1);
                }
                if iz + 1 < N {
                    self.qz[i] = flow(self.qz[i], i, i + N);
                }
            }
        }
        // A cell can't give away more water than it holds.
        let k = dt / CELL;
        for iz in 0..N {
            for ix in 0..N {
                let i = idx(ix, iz);
                let left = if ix > 0 { (-self.qx[i - 1]).max(0.0) } else { 0.0 };
                let up = if iz > 0 { (-self.qz[i - N]).max(0.0) } else { 0.0 };
                let out = (self.qx[i].max(0.0) + self.qz[i].max(0.0) + left + up) * k;
                if out > self.d[i] {
                    let s = self.d[i] / out;
                    if self.qx[i] > 0.0 {
                        self.qx[i] *= s;
                    }
                    if self.qz[i] > 0.0 {
                        self.qz[i] *= s;
                    }
                    if left > 0.0 {
                        self.qx[i - 1] *= s;
                    }
                    if up > 0.0 {
                        self.qz[i - N] *= s;
                    }
                }
            }
        }
        for iz in 0..N {
            for ix in 0..N {
                let i = idx(ix, iz);
                let mut net = -self.qx[i] - self.qz[i];
                if ix > 0 {
                    net += self.qx[i - 1];
                }
                if iz > 0 {
                    net += self.qz[i - N];
                }
                self.d[i] = (self.d[i] + net * k).max(0.0);
            }
        }
        if self.spring > 0.0 {
            for ix in 0..N {
                self.d[idx(ix, N - 1)] = 0.0;
            }
        }
    }

    /// Draws off up to `volume` m3 near a point. Returns what was there to take.
    pub fn take(&mut self, x: f32, z: f32, radius: f32, volume: f32) -> f32 {
        let cells = near(x, z, radius);
        let spare = |d: f32| (d - 0.005).max(0.0);
        let there: f32 = cells.iter().map(|&i| spare(self.d[i])).sum::<f32>() * CELL * CELL;
        let share = if there > 0.0 { (volume / there).clamp(0.0, 1.0) } else { 0.0 };
        for i in cells {
            self.d[i] -= spare(self.d[i]) * share;
        }
        there * share
    }

    /// Lets `volume` m3 out at a point.
    pub fn give(&mut self, x: f32, z: f32, volume: f32) {
        let cells = near(x, z, 1.0);
        let each = volume / (cells.len().max(1) as f32 * CELL * CELL);
        for i in cells {
            self.d[i] += each;
        }
    }

    /// The highest water feeding a wheel standing here, and the level at its foot.
    pub fn levels(&self, t: &Terrain, x: f32, z: f32) -> (f32, f32) {
        let foot = near(x, z, 1.0).into_iter().map(|i| t.h[i] + self.d[i]).fold(f32::MAX, f32::min);
        let highest = |r: f32| near(x, z, r).into_iter().filter(|&i| self.d[i] > 0.01).map(|i| t.h[i] + self.d[i]).fold(foot, f32::max);
        // Below a fall taller than the wheel, the water has come all the way from the top.
        let far = highest(5.5);
        (if far - foot > WHEEL_SIZE + 0.8 { far } else { highest(2.5) }, foot)
    }

    pub fn depth(&self, x: f32, z: f32) -> f32 {
        sample(&self.d, x, z)
    }

    /// Flow per metre of width at a cell, as [x, z].
    pub fn velocity_flux(&self, i: usize) -> [f32; 2] {
        let x = if i % N > 0 { 0.5 * (self.qx[i] + self.qx[i - 1]) } else { self.qx[i] };
        let z = if i >= N { 0.5 * (self.qz[i] + self.qz[i - N]) } else { self.qz[i] };
        [x, z]
    }

    /// Stream flow in m3/s through a circle that the stream crosses.
    pub fn flow_through(&self, x: f32, z: f32, radius: f32) -> f32 {
        let [fx, fz] = self.flow_vector(x, z, radius);
        fx.hypot(fz)
    }

    /// The same, with its direction.
    pub fn flow_vector(&self, x: f32, z: f32, radius: f32) -> [f32; 2] {
        let (mut fx, mut fz) = (0.0, 0.0);
        for iz in 0..N {
            let dz = iz as f32 * CELL - z;
            if dz.abs() > radius {
                continue;
            }
            for ix in 0..N {
                let dx = ix as f32 * CELL - x;
                if dx * dx + dz * dz <= radius * radius {
                    let q = self.velocity_flux(idx(ix, iz));
                    fx += q[0];
                    fz += q[1];
                }
            }
        }
        [fx, fz].map(|f| f * CELL * CELL / (2.0 * radius))
    }

    pub fn volume(&self) -> f32 {
        self.d.iter().map(|&d| d as f64).sum::<f64>() as f32 * CELL * CELL
    }
}

fn near(x: f32, z: f32, radius: f32) -> Vec<usize> {
    let lo = |v: f32| ((v - radius) / CELL).ceil().max(0.0) as usize;
    let hi = |v: f32| ((v + radius) / CELL).floor().clamp(0.0, (N - 1) as f32) as usize;
    let mut out = Vec::new();
    for iz in lo(z)..=hi(z) {
        for ix in lo(x)..=hi(x) {
            if (ix as f32 * CELL - x).hypot(iz as f32 * CELL - z) <= radius {
                out.push(idx(ix, iz));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bowl() -> Terrain {
        Terrain::from_fn(|x, z| ((x - 48.0).powi(2) + (z - 48.0).powi(2)) * 0.01)
    }

    #[test]
    fn closed_basin_conserves_water() {
        let t = bowl();
        let mut w = Water::dry();
        for iz in 60..80 {
            for ix in 60..80 {
                w.d[idx(ix, iz)] = 1.0;
            }
        }
        let before = w.volume();
        w.step(&t, 60.0);
        assert!((w.volume() - before).abs() < before * 0.01, "{before} became {}", w.volume());
    }

    #[test]
    fn still_water_stays_level() {
        let t = bowl();
        let mut w = Water::dry();
        for i in 0..N * N {
            w.d[i] = (2.0 - t.h[i]).max(0.0);
        }
        w.step(&t, 20.0);
        assert!((w.depth(48.0, 48.0) - 2.0).abs() < 0.02);
        assert!((w.depth(52.0, 48.0) + t.height(52.0, 48.0) - 2.0).abs() < 0.02);
    }

    #[test]
    fn stream_runs_the_whole_valley() {
        let t = Terrain::valley();
        let w = Water::new(&t);
        for z in [20.0, 50.0, 80.0] {
            let q = w.flow_through(valley::stream_x(z), z, 3.0);
            assert!((0.15..0.25).contains(&q), "flow at z={z} is {q}");
        }
    }

    #[test]
    fn water_takes_a_dug_channel() {
        let mut t = Terrain::valley();
        let mut w = Water::new(&t);
        let [lx, lz] = valley::LEDGE;
        assert!(w.flow_through(lx, lz, 2.0) < 0.001);
        let (sx, sz) = (valley::stream_x(50.0), 50.0);
        for k in 0..=60 {
            let f = k as f32 / 60.0;
            let (x, z) = (sx + (lx - sx) * f, sz + (lz + 1.5 - sz) * f);
            let bottom = 5.35 - 0.5 * f;
            for _ in 0..8 {
                let over = t.height(x, z) - bottom;
                if over > 0.02 {
                    t.dig(x, z, 1.3, over.min(0.4));
                }
            }
        }
        w.step(&t, 90.0);
        let q = w.flow_through(lx, lz, 2.0);
        assert!(q > 0.05, "channel carries {q}");
    }

    #[test]
    fn deep_hole_stays_finite() {
        let mut t = Terrain::valley();
        let mut w = Water::new(&t);
        for _ in 0..30 {
            t.dig(valley::stream_x(50.0), 50.0, 2.0, 0.5);
        }
        w.step(&t, 60.0);
        assert!(w.d.iter().all(|d| d.is_finite() && *d >= 0.0 && *d < 8.0));
    }
}
