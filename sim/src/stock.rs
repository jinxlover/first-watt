//! What the player carries, what parts cost, and where raw materials are found.
use crate::{
    machine::Part,
    terrain::Terrain,
    valley::{self, noise},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Raw {
    Wood,
    Clay,
    Ore,
}

impl Raw {
    pub fn name(self) -> &'static str {
        match self {
            Raw::Wood => "wood",
            Raw::Clay => "clay",
            Raw::Ore => "iron ore",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    Workbench,
    Furnace,
}

impl Station {
    pub fn name(self) -> &'static str {
        match self {
            Station::Workbench => "Workbench",
            Station::Furnace => "Furnace",
        }
    }

    /// Where each stands, beside the workshop.
    pub fn at(self) -> [f32; 2] {
        match self {
            Station::Workbench => [32.2, 76.6],
            Station::Furnace => [32.0, 72.4],
        }
    }

    pub fn makes(self) -> Vec<Part> {
        Part::ALL.into_iter().filter(|p| recipe(*p).0 == self).collect()
    }
}

/// The station a part is made at, and its cost in wood, clay and ore. Pipe comes in 5 m lengths, cable in 10 m coils.
pub fn recipe(p: Part) -> (Station, [u32; 3]) {
    match p {
        Part::Wheel => (Station::Workbench, [12, 0, 1]),
        Part::Shaft => (Station::Workbench, [3, 0, 0]),
        Part::Gears3 => (Station::Workbench, [4, 0, 0]),
        Part::Gears5 => (Station::Workbench, [6, 0, 0]),
        Part::Generator => (Station::Furnace, [3, 4, 8]),
        Part::Cable => (Station::Furnace, [1, 1, 1]),
        Part::Turbine => (Station::Furnace, [4, 4, 10]),
        Part::ThinPipe => (Station::Furnace, [1, 0, 2]),
        Part::WidePipe => (Station::Furnace, [2, 3, 0]),
    }
}

#[derive(Default, Clone)]
pub struct Stock {
    raw: [u32; 3],
    parts: [u32; 9],
}

#[derive(Debug, PartialEq)]
pub enum CannotMake {
    WrongStation,
    Short,
}

impl Stock {
    pub fn raw(&self, r: Raw) -> u32 {
        self.raw[r as usize]
    }

    pub fn add_raw(&mut self, r: Raw, n: u32) {
        self.raw[r as usize] += n;
    }

    pub fn count(&self, p: Part) -> u32 {
        self.parts[p as usize]
    }

    pub fn add(&mut self, p: Part, n: u32) {
        self.parts[p as usize] += n;
    }

    /// Takes `n` of a part, or nothing if there aren't enough.
    pub fn take(&mut self, p: Part, n: u32) -> bool {
        let ok = self.count(p) >= n;
        if ok {
            self.parts[p as usize] -= n;
        }
        ok
    }

    pub fn can_make(&self, p: Part) -> bool {
        recipe(p).1.iter().zip(self.raw).all(|(need, have)| have >= *need)
    }

    pub fn craft(&mut self, p: Part, at: Station) -> Result<(), CannotMake> {
        let (station, cost) = recipe(p);
        if station != at {
            return Err(CannotMake::WrongStation);
        }
        if !self.can_make(p) {
            return Err(CannotMake::Short);
        }
        for (have, need) in self.raw.iter_mut().zip(cost) {
            *have -= need;
        }
        self.add(p, 1);
        Ok(())
    }

    /// Breaks a part down for everything it cost.
    pub fn uncraft(&mut self, p: Part, at: Station) -> bool {
        let (station, cost) = recipe(p);
        if station != at || !self.take(p, 1) {
            return false;
        }
        for (have, back) in self.raw.iter_mut().zip(cost) {
            *have += back;
        }
        true
    }
}

/// A tree, a clay bank or an ore outcrop.
#[derive(Clone)]
pub struct Source {
    pub kind: Raw,
    pub at: [f32; 3],
    pub left: u32,
    /// Trees only.
    pub height: f32,
    pub width: f32,
    pub leafy: bool,
}

pub struct Rng(pub u32);

impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xffffff) as f32 / 0xffffff as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// Distance from the middle of the workshop yard.
pub fn yard(x: f32, z: f32) -> f32 {
    let [wx, wz] = valley::WORKSHOP;
    (x - wx - 1.0).hypot(z - wz - 1.0)
}

pub fn sources(t: &Terrain) -> Vec<Source> {
    let mut out = Vec::new();
    let spot = |kind, x: f32, z: f32, left| Source {
        kind,
        at: [x, t.height(x, z), z],
        left,
        height: 1.0,
        width: 0.9,
        leafy: false,
    };
    for (x, z) in [(38., 68.), (42., 67.5), (55., 70.5), (34., 67.5), (33., 42.), (38., 41.), (55., 41.), (61., 42.), (66., 43.)] {
        out.push(spot(Raw::Ore, x, z, 7));
    }
    for (z, side) in [(72., -3.4), (76., 3.2), (80., -3.3), (84., -3.3), (88., 3.2), (91., -3.4), (46., 3.4), (51., 3.4)] {
        out.push(spot(Raw::Clay, valley::stream_x(z) + side, z, 8));
    }
    let mut r = Rng(0x51ab3);
    let mut trees = 0;
    for _ in 0..6000 {
        if trees >= 170 {
            break;
        }
        let (x, z) = (r.range(2., 94.), r.range(2., 94.));
        let rim = !(14. ..88.).contains(&x) || z < 10.;
        let kept_clear = (x - valley::stream_x(z)).abs() < 5.0
            || yard(x, z) < 11.0
            || (72.0..87.0).contains(&x)
            || (z > 62. && (28.0..58.0).contains(&x))
            || ((46.0..66.0).contains(&z) && (32.0..60.0).contains(&x))
            || ((36.0..47.0).contains(&z) && (38.0..56.0).contains(&x))
            || t.normal(x, z)[1] < 0.85;
        let crowded = out.iter().any(|o| (o.at[0] - x).hypot(o.at[2] - z) < 2.6);
        if kept_clear || crowded || (!rim && noise(x * 0.07 + 20., z * 0.07) < 0.52) {
            continue;
        }
        let leafy = r.f() > 0.62 && z > 36.;
        let height = if leafy { r.range(4.5, 7.5) } else { r.range(6., 11.5) };
        out.push(Source {
            kind: Raw::Wood,
            at: [x, t.height(x, z) - 0.1, z],
            left: 8,
            height,
            width: height * if leafy { 0.32 } else { 0.21 },
            leafy,
        });
        trees += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn craft_needs_the_right_station() {
        let mut s = Stock::default();
        s.add_raw(Raw::Wood, 50);
        assert_eq!(s.craft(Part::Shaft, Station::Furnace), Err(CannotMake::WrongStation));
        assert_eq!(s.craft(Part::Shaft, Station::Workbench), Ok(()));
        assert_eq!((s.raw(Raw::Wood), s.count(Part::Shaft)), (47, 1));
    }

    #[test]
    fn failed_craft_takes_nothing() {
        let mut s = Stock::default();
        s.add_raw(Raw::Wood, 3);
        s.add_raw(Raw::Clay, 4);
        s.add_raw(Raw::Ore, 7);
        assert_eq!(s.craft(Part::Generator, Station::Furnace), Err(CannotMake::Short));
        assert_eq!((s.raw(Raw::Wood), s.raw(Raw::Clay), s.raw(Raw::Ore)), (3, 4, 7));
        assert_eq!(s.count(Part::Generator), 0);
    }

    #[test]
    fn breaking_a_part_down_returns_its_cost() {
        let mut s = Stock::default();
        s.add_raw(Raw::Wood, 12);
        s.add_raw(Raw::Ore, 1);
        s.craft(Part::Wheel, Station::Workbench).unwrap();
        assert!(!s.uncraft(Part::Wheel, Station::Furnace));
        assert!(s.uncraft(Part::Wheel, Station::Workbench));
        assert!(!s.uncraft(Part::Wheel, Station::Workbench));
        assert_eq!((s.raw(Raw::Wood), s.raw(Raw::Ore)), (12, 1));
    }

    #[test]
    fn valley_holds_enough_for_both_machines() {
        use Part::*;
        let mut need = [0u32; 3];
        let list = [(Wheel, 1), (Gears5, 2), (Gears3, 1), (Generator, 2), (Cable, 8), (Turbine, 1), (WidePipe, 5)];
        for (p, n) in list {
            for (a, b) in need.iter_mut().zip(recipe(p).1) {
                *a += b * n;
            }
        }
        let all = sources(&Terrain::valley());
        for kind in [Raw::Wood, Raw::Clay, Raw::Ore] {
            let have: u32 = all.iter().filter(|s| s.kind == kind).map(|s| s.left).sum();
            assert!(have as f32 >= need[kind as usize] as f32 * 1.3, "{kind:?}: {have} for {}", need[kind as usize]);
        }
    }
}
