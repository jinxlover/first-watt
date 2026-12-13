//! The whole demo: what is built where, what the workshop gets, and what it still wants.
use crate::{
    digger::Digger,
    machine::{best_flow, solve, Feed, Part, Report},
    stock::{sources, Raw, Source, Stock},
    terrain::Terrain,
    valley,
    water::Water,
};

/// Seconds the workshop must be fed without a break.
pub const HOLD: f32 = 60.0;
/// Seconds to win one piece of raw material.
pub const SWING_TIME: f32 = 0.45;
const AXLE: [f32; 2] = [2.0, 0.9];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    First,
    Second,
    Done,
}

impl Stage {
    pub fn watts(self) -> f32 {
        if self == Stage::First { 2000.0 } else { 10_000.0 }
    }
}

pub struct Demand {
    pub stage: Stage,
    pub held: f32,
}

impl Demand {
    pub fn update(&mut self, watts: f32, dt: f32) {
        if self.stage == Stage::Done {
            return;
        }
        self.held = if watts >= self.stage.watts() { self.held + dt } else { 0.0 };
        if self.held >= HOLD {
            self.held = 0.0;
            self.stage = if self.stage == Stage::First { Stage::Second } else { Stage::Done };
        }
    }
}

pub struct PipeRun {
    pub intake: [f32; 3],
    pub kind: Part,
    pub length: f32,
    pieces: u32,
}

/// A wheel or turbine, and everything on its axle.
pub struct Train {
    pub source: Part,
    /// Ground point under the wheel or turbine.
    pub base: [f32; 3],
    /// Way the axle points. 0 is towards -z.
    pub yaw: f32,
    pub links: Vec<Part>,
    pub pipe: Option<PipeRun>,
    /// Cable run in metres, and the coils it used.
    pub cable: Option<(f32, u32)>,
    pub report: Report,
    flow: f32,
    drop: f32,
    facing: f32,
}

impl Train {
    pub fn axle_height(&self) -> f32 {
        self.base[1] + if self.source == Part::Wheel { AXLE[0] } else { AXLE[1] }
    }

    /// The point `along` metres down the axle from the middle of the wheel or turbine.
    pub fn along(&self, along: f32) -> [f32; 3] {
        [self.base[0] + self.yaw.sin() * along, self.axle_height(), self.base[2] - self.yaw.cos() * along]
    }

    /// Where the next part would join.
    pub fn end(&self) -> f32 {
        self.source.length() * 0.5 + self.links.iter().map(|p| p.length()).sum::<f32>()
    }

    pub fn complete(&self) -> bool {
        self.links.last() == Some(&Part::Generator)
    }

    pub fn flow(&self) -> f32 {
        self.flow
    }

    pub fn drop(&self) -> f32 {
        self.drop
    }
}

/// What the water offers a wheel standing somewhere.
pub struct Site {
    pub flow: f32,
    pub drop: f32,
    pub facing: f32,
}

fn site(water: &Water, ground: &Terrain, x: f32, z: f32, yaw: f32) -> Site {
    let [fx, fz] = water.flow_vector(x, z, 1.5);
    let flow = fx.hypot(fz);
    let (top, foot) = water.levels(ground, x, z);
    // The wheel turns in the plane across its axle. A little off square costs nothing.
    let square = (fx * yaw.cos() + fz * yaw.sin()).abs() / flow.max(1e-6);
    Site { flow, drop: (top - foot).max(0.0), facing: (square * 1.1).min(1.0) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum BadSpot {
    Crowded,
    Steep,
}

pub struct World {
    pub ground: Terrain,
    pub water: Water,
    pub sources: Vec<Source>,
    pub stock: Stock,
    pub digger: Digger,
    pub trains: Vec<Train>,
    pub demand: Demand,
    pub supplied: f32,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

impl World {
    pub fn new() -> Self {
        let ground = Terrain::valley();
        World {
            water: Water::new(&ground),
            sources: sources(&ground),
            stock: Stock::default(),
            digger: Digger::at(&ground, 53.5, 58.5, -0.3),
            trains: Vec::new(),
            demand: Demand { stage: Stage::First, held: 0.0 },
            supplied: 0.0,
            ground,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let ease = (dt / 1.5).min(1.0);
        for t in &mut self.trains {
            let [x, y, z] = t.base;
            let (flow, drop, facing) = match &t.pipe {
                Some(p) => {
                    // Drop ends at the water's surface if the turbine stands in a pool.
                    let tail = self.ground.height(x, z) + self.water.depth(x, z);
                    let drop = p.intake[1] - y.max(tail);
                    let want = best_flow(drop, p.length, p.kind.bore());
                    let got = self.water.take(p.intake[0], p.intake[2], 1.5, want * dt);
                    self.water.give(x, z, got);
                    (got / dt.max(1e-5), drop, 1.0)
                }
                None if t.source == Part::Wheel => {
                    let s = site(&self.water, &self.ground, x, z, t.yaw);
                    (s.flow, s.drop, s.facing)
                }
                None => (0.0, 0.0, 1.0),
            };
            t.flow += (flow - t.flow) * ease;
            t.drop += (drop - t.drop) * ease;
            t.facing += (facing - t.facing) * ease;
            let pipe = t.pipe.as_ref().map(|p| (p.length, p.kind.bore()));
            t.report = solve(t.source, &t.links, t.cable.map(|c| c.0), Feed { flow: t.flow, drop: t.drop, pipe, facing: t.facing });
        }
        self.water.step(&self.ground, dt);
        self.supplied = self.trains.iter().fold(0.0, |sum, t| sum + t.report.watts);
        self.demand.update(self.supplied, dt);
    }

    /// Takes one piece from a source. Returns what it was.
    pub fn gather(&mut self, i: usize) -> Option<Raw> {
        let s = self.sources.get_mut(i).filter(|s| s.left > 0)?;
        s.left -= 1;
        self.stock.add_raw(s.kind, 1);
        Some(s.kind)
    }

    pub fn site(&self, x: f32, z: f32, yaw: f32) -> Site {
        site(&self.water, &self.ground, x, z, yaw)
    }

    pub fn can_place(&self, source: Part, x: f32, z: f32) -> Result<(), BadSpot> {
        let [wx, wz] = valley::WORKSHOP;
        let on_map = (3.0..93.0).contains(&x) && (3.0..93.0).contains(&z);
        // Two wheels side by side would each claim the same water.
        let room = |t: &Train| if t.source == Part::Wheel && source == Part::Wheel { 5.0 } else { 2.5 };
        let clear = self.trains.iter().all(|t| (t.base[0] - x).hypot(t.base[2] - z) > room(t));
        if !on_map || !clear || (x - wx).hypot(z - wz) < 5.0 {
            return Err(BadSpot::Crowded);
        }
        let around = [(0.0, 0.0), (0.8, 0.0), (-0.8, 0.0), (0.0, 0.8), (0.0, -0.8)].map(|(a, b)| self.ground.height(x + a, z + b));
        let range = around.iter().fold(f32::MIN, |a, b| a.max(*b)) - around.iter().fold(f32::MAX, |a, b| a.min(*b));
        if range > 1.3 { Err(BadSpot::Steep) } else { Ok(()) }
    }

    /// Stands a wheel or turbine on the ground.
    pub fn place(&mut self, source: Part, x: f32, z: f32, yaw: f32) -> bool {
        if !matches!(source, Part::Wheel | Part::Turbine) || self.can_place(source, x, z).is_err() || !self.stock.take(source, 1) {
            return false;
        }
        self.trains.push(Train {
            source,
            base: [x, self.ground.height(x, z), z],
            yaw,
            links: Vec::new(),
            pipe: None,
            cable: None,
            report: Report::default(),
            flow: 0.0,
            drop: 0.0,
            facing: 1.0,
        });
        true
    }

    /// Whether the ground is in the way of the next part on an axle.
    pub fn buried(&self, train: usize, p: Part) -> bool {
        self.trains.get(train).is_some_and(|t| {
            (1..=3).any(|k| {
                let [x, y, z] = t.along(t.end() + p.length() * k as f32 * 0.25);
                self.ground.height(x, z) > y - 0.35
            })
        })
    }

    /// Adds a part to the end of an axle.
    pub fn attach(&mut self, train: usize, p: Part) -> bool {
        let fits = matches!(p, Part::Shaft | Part::Gears3 | Part::Gears5 | Part::Generator) && !self.buried(train, p);
        let Some(t) = self.trains.get_mut(train).filter(|t| fits && !t.complete()) else { return false };
        let ok = self.stock.take(p, 1);
        if ok {
            t.links.push(p);
        }
        ok
    }

    /// Pipe pieces needed from a point in the water to a turbine, or None if it can't be piped.
    pub fn pipe_needed(&self, train: usize, x: f32, z: f32) -> Option<(f32, u32)> {
        let t = self.trains.get(train).filter(|t| t.source == Part::Turbine && t.pipe.is_none())?;
        let top = self.ground.height(x, z) + self.water.depth(x, z);
        if self.water.depth(x, z) < 0.03 || top < t.base[1] + 0.5 {
            return None;
        }
        let length = dist([x, top, z], t.base);
        Some((length, (length / 5.0).ceil() as u32))
    }

    pub fn connect_pipe(&mut self, train: usize, kind: Part, x: f32, z: f32) -> bool {
        let Some((length, pieces)) = self.pipe_needed(train, x, z) else { return false };
        if !self.stock.take(kind, pieces) {
            return false;
        }
        let intake = [x, self.ground.height(x, z) + self.water.depth(x, z), z];
        self.trains[train].pipe = Some(PipeRun { intake, kind, length, pieces });
        true
    }

    /// Cable run from a generator to the workshop, and the coils it takes.
    pub fn cable_needed(&self, train: usize) -> Option<(f32, u32)> {
        let t = self.trains.get(train).filter(|t| t.complete() && t.cable.is_none())?;
        let [wx, wz] = valley::WORKSHOP;
        let length = dist(t.along(t.end()), [wx, self.ground.height(wx, wz) + 3.0, wz]);
        Some((length, (length / 10.0).ceil() as u32))
    }

    pub fn connect_cable(&mut self, train: usize) -> bool {
        let Some((length, coils)) = self.cable_needed(train) else { return false };
        let ok = self.stock.take(Part::Cable, coils);
        if ok {
            self.trains[train].cable = Some((length, coils));
        }
        ok
    }

    /// Takes the last thing off a machine and hands it back.
    pub fn take_apart(&mut self, train: usize) {
        let Some(t) = self.trains.get_mut(train) else { return };
        if let Some((_, coils)) = t.cable.take() {
            self.stock.add(Part::Cable, coils);
        } else if let Some(p) = t.links.pop() {
            self.stock.add(p, 1);
        } else if let Some(p) = t.pipe.take() {
            self.stock.add(p.kind, p.pieces);
        } else {
            self.stock.add(t.source, 1);
            self.trains.remove(train);
        }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{stock::Rng, stock::Station, valley::LEDGE};

    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn demand_needs_60_unbroken_seconds() {
        let mut d = Demand { stage: Stage::First, held: 0.0 };
        for _ in 0..59 {
            d.update(2100.0, 1.0);
        }
        d.update(1900.0, 1.0);
        assert_eq!((d.stage, d.held), (Stage::First, 0.0));
        for _ in 0..60 {
            d.update(2000.0, 1.0);
        }
        assert_eq!(d.stage, Stage::Second);
        for _ in 0..60 {
            d.update(9000.0, 1.0);
        }
        assert_eq!(d.stage, Stage::Second);
        for _ in 0..60 {
            d.update(10_000.0, 1.0);
        }
        assert_eq!(d.stage, Stage::Done);
    }

    /// A stand-in player: walks at a person's pace, reacts late, and digs a rough, uneven channel.
    struct Bot {
        w: World,
        at: [f32; 2],
        time: f32,
        r: Rng,
    }

    impl Bot {
        fn wait(&mut self, s: f32) {
            for _ in 0..(s / DT) as usize {
                self.w.step(DT);
            }
            self.time += s;
        }

        fn walk(&mut self, x: f32, z: f32) {
            let d = (self.at[0] - x).hypot(self.at[1] - z);
            self.at = [x, z];
            // Nobody walks in straight lines.
            self.wait(d * 1.35 / 4.5 + 1.0);
        }

        fn collect(&mut self, kind: Raw, n: u32) {
            while self.w.stock.raw(kind) < n {
                let [x, z] = self.at;
                let far = |s: &Source| (s.at[0] - x).hypot(s.at[2] - z);
                let i = (0..self.w.sources.len())
                    .filter(|&i| self.w.sources[i].kind == kind && self.w.sources[i].left > 0)
                    .min_by(|&a, &b| far(&self.w.sources[a]).total_cmp(&far(&self.w.sources[b])))
                    .expect("ran out");
                let [sx, _, sz] = self.w.sources[i].at;
                self.walk(sx, sz);
                while self.w.stock.raw(kind) < n && self.w.gather(i).is_some() {
                    self.wait(SWING_TIME);
                }
            }
        }

        fn make(&mut self, station: Station, list: &[(Part, u32)]) {
            let [x, z] = station.at();
            self.walk(x, z);
            for (p, n) in list {
                for _ in 0..*n {
                    assert_eq!(self.w.stock.craft(*p, station), Ok(()), "{p:?}");
                    self.wait(0.8);
                }
            }
        }

        /// Digs from the stream to past the ledge, tipping soil to one side.
        fn channel(&mut self) {
            let from = [valley::stream_x(52.0), 52.0];
            let to = [LEDGE[0], LEDGE[1] + 1.2];
            let stream = self.w.ground.height(from[0], from[1]) + self.w.water.depth(from[0], from[1]);
            let d = [to[0] - from[0], to[1] - from[1]];
            let long = d[0].hypot(d[1]);
            let side = [-d[1] / long, d[0] / long];
            let steps = (long / 0.9) as usize;
            for k in 0..=steps {
                let f = k as f32 / steps as f32;
                let wobble = self.r.range(-0.25, 0.25);
                let p = [from[0] + d[0] * f + side[0] * wobble, from[1] + d[1] * f + side[1] * wobble];
                let cab = [p[0] + side[0] * 4.5, p[1] + side[1] * 4.5];
                self.w.digger.pos = [cab[0], self.w.ground.height(cab[0], cab[1]), cab[1]];
                self.wait(0.6);
                let goal = stream - 0.35 - 0.25 * f + self.r.range(-0.1, 0.1);
                while self.w.ground.height(p[0], p[1]) > goal {
                    let before = self.w.ground.height(p[0], p[1]);
                    self.arm(p, true);
                    let tip = [cab[0] + side[0] * 4.0, cab[1] + side[1] * 4.0];
                    self.arm(tip, false);
                    if before - self.w.ground.height(p[0], p[1]) < 0.01 {
                        break;
                    }
                }
            }
        }

        /// Tips soil across the stream just below the channel, so the water turns into it.
        fn dam(&mut self) {
            let z = 55.2;
            let x = valley::stream_x(z);
            let top = self.w.ground.height(x, 52.0) + self.w.water.depth(x, 52.0) + 0.5;
            let cab = [x - 4.5, z + 1.0];
            self.w.digger.pos = [cab[0], self.w.ground.height(cab[0], cab[1]), cab[1]];
            self.wait(4.0);
            let mut loads = 0;
            for off in [0.0, -1.0, 1.0, -1.8, 1.8, 0.0] {
                while self.w.ground.height(x + off, z) < top && loads < 40 {
                    self.arm([cab[0] - 4.5, cab[1] + 1.5], true);
                    self.arm([x + off, z], false);
                    loads += 1;
                }
            }
            println!("dam took {loads} buckets");
        }

        fn arm(&mut self, p: [f32; 2], dig: bool) {
            self.wait(0.3);
            for _ in 0..400 {
                self.w.digger.aim(p[0], p[1], DT);
                let b = self.w.digger.bucket();
                if (b[0] - p[0]).hypot(b[1] - p[1]) < 0.35 {
                    let World { digger, ground, .. } = &mut self.w;
                    let moved = if dig { digger.dig(ground, DT) } else { digger.dump(ground, DT) };
                    if moved <= 0.0 {
                        break;
                    }
                }
                self.w.step(DT);
                self.time += DT;
            }
        }
    }

    fn bot() -> Bot {
        Bot { w: World::new(), at: [34.0, 88.0], time: 0.0, r: Rng(77) }
    }

    fn rich() -> World {
        let mut w = World::new();
        for p in Part::ALL {
            w.stock.add(p, 20);
        }
        w
    }

    fn geared_wheel(w: &mut World, x: f32, z: f32) {
        assert!(w.place(Part::Wheel, x, z, -1.57));
        let i = w.trains.len() - 1;
        for p in [Part::Gears5, Part::Gears5, Part::Gears3, Part::Generator] {
            assert!(w.attach(i, p));
        }
        assert!(w.connect_cable(i));
        for _ in 0..600 {
            w.step(DT);
        }
    }

    #[test]
    fn natural_spots_fall_short_of_2kw() {
        let w = rich();
        let best = best_spots(&w);
        println!("best natural spots: {:?}", &best[..3]);
        assert!(best[0].0 < 2000.0, "{:?}", best[0]);
        for &(_, x, z) in &best[..3] {
            let mut w = rich();
            geared_wheel(&mut w, x, z);
            assert!(w.supplied < 2000.0, "wheel at {x},{z} makes {} ({:?})", w.supplied, w.trains[0].report);
        }
    }

    /// Power a well-geared wheel would make at every spot it can stand, best first.
    fn best_spots(w: &World) -> Vec<(f32, f32, f32)> {
        let links = [Part::Gears5, Part::Gears5, Part::Gears3, Part::Generator];
        let mut all = Vec::new();
        for k in 0..180 * 180 {
            let (x, z) = (3.0 + (k % 180) as f32 * 0.5, 3.0 + (k / 180) as f32 * 0.5);
            if w.water.depth(x, z) < 0.001 || w.can_place(Part::Wheel, x, z).is_err() {
                continue;
            }
            let s = w.site(x, z, 0.0);
            let feed = Feed { flow: s.flow, drop: s.drop, ..Feed::default() };
            all.push((solve(Part::Wheel, &links, Some(30.0), feed).watts, x, z));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all
    }

    #[test]
    fn undug_stream_cannot_make_10kw_with_wheels() {
        let mut w = rich();
        for p in Part::ALL {
            w.stock.add(p, 200);
        }
        while let Some(&(watts, x, z)) = best_spots(&w).first() {
            if watts < 100.0 {
                break;
            }
            geared_wheel(&mut w, x, z);
        }
        println!("{} wheels make {:.0} W", w.trains.len(), w.supplied);
        assert!(w.supplied < 8000.0);
    }

    #[test]
    fn a_hole_full_of_water_adds_no_drop() {
        let drop = |dig: bool| {
            let mut w = rich();
            for _ in 0..if dig { 12 } else { 0 } {
                w.ground.dig(46.0, 40.0, 2.0, 0.4);
            }
            w.step(60.0);
            assert!(w.place(Part::Turbine, 46.0, 40.0, 1.57));
            let x = valley::stream_x(31.0);
            assert!(w.connect_pipe(0, Part::WidePipe, x, 31.0));
            for _ in 0..1800 {
                w.step(DT);
            }
            w.trains[0].drop()
        };
        let (plain, dug) = (drop(false), drop(true));
        assert!((plain - dug).abs() < 0.4, "{plain} against {dug}");
    }

    #[test]
    fn dry_ledge_makes_nothing() {
        let mut w = rich();
        geared_wheel(&mut w, LEDGE[0], LEDGE[1] + 3.6);
        assert_eq!(w.supplied, 0.0);
    }

    #[test]
    fn taking_apart_gives_everything_back() {
        let mut w = rich();
        geared_wheel(&mut w, 40.0, 70.0);
        for _ in 0..6 {
            w.take_apart(0);
        }
        assert!(w.trains.is_empty());
        assert!(Part::ALL.iter().all(|p| w.stock.count(*p) == 20));
        w.take_apart(0);
    }

    #[test]
    fn parts_do_not_fit_inside_a_hill() {
        let mut w = rich();
        assert!(w.place(Part::Wheel, 40.0, 72.0, 1.57));
        assert!(w.attach(0, Part::Shaft));
        let [x, _, z] = w.trains[0].along(w.trains[0].end() + 0.5);
        w.ground.dump(x, z, 1.5, 9.0);
        assert!(!w.attach(0, Part::Gears5));
        assert_eq!((w.trains[0].links.len(), w.stock.count(Part::Gears5)), (1, 20));
    }

    #[test]
    fn digging_away_the_ground_leaves_the_machine_standing() {
        let mut w = rich();
        geared_wheel(&mut w, 40.0, 70.0);
        let y = w.trains[0].base[1];
        for _ in 0..20 {
            w.ground.dig(40.0, 70.0, 2.0, 0.4);
            w.step(DT);
        }
        assert_eq!(w.trains[0].base[1], y);
    }

    #[test]
    fn a_rough_player_finishes_the_demo() {
        use Part::*;
        let mut b = bot();
        b.collect(Raw::Wood, 45);
        b.collect(Raw::Ore, 12);
        b.collect(Raw::Clay, 7);
        b.make(Station::Workbench, &[(Wheel, 1), (Gears5, 2), (Gears3, 1)]);
        b.make(Station::Furnace, &[(Generator, 1), (Cable, 3)]);
        b.walk(53.0, 58.0);
        let start = b.time;
        b.channel();
        println!("channel took {:.1} min", (b.time - start) / 60.0);
        b.dam();
        println!("with dam {:.1} min", (b.time - start) / 60.0);
        b.walk(LEDGE[0], LEDGE[1] + 5.0);
        assert!(b.w.place(Wheel, LEDGE[0], LEDGE[1] + 3.4, -1.57));
        for p in [Gears5, Gears5, Gears3, Generator] {
            b.wait(2.0);
            assert!(b.w.attach(0, p));
        }
        assert!(b.w.connect_cable(0));
        b.wait(30.0);
        let t = &b.w.trains[0];
        println!("first power at {:.1} min: {:.0} W, flow {:.3}, drop {:.2}", b.time / 60.0, b.w.supplied, t.flow, t.drop);
        assert!(b.w.supplied > 2000.0, "{:?}", t.report);
        b.wait(62.0);
        assert_eq!(b.w.demand.stage, Stage::Second);

        b.collect(Raw::Wood, 26);
        b.collect(Raw::Clay, 29);
        b.collect(Raw::Ore, 24);
        b.make(Station::Furnace, &[(Turbine, 1), (Generator, 1), (Cable, 5), (WidePipe, 5)]);
        b.walk(50.0, 41.0);
        assert!(b.w.place(Turbine, 49.5, 40.0, 1.57));
        assert!(b.w.attach(1, Generator));
        assert!(b.w.connect_cable(1), "{:?}", b.w.cable_needed(1));
        b.walk(80.0, 50.0);
        b.walk(47.0, 30.0);
        let x = valley::stream_x(31.0);
        assert!(b.w.connect_pipe(1, WidePipe, x, 31.0), "{:?}", b.w.pipe_needed(1, x, 31.0));
        b.wait(40.0);
        let t = &b.w.trains[1];
        println!("turbine: {:.0} W, flow {:.3}, drop {:.2}", t.report.watts, t.flow, t.drop);
        assert!(b.w.supplied > 10_000.0, "{:?}", t.report);
        b.wait(62.0);
        assert_eq!(b.w.demand.stage, Stage::Done);
        println!("finished at {:.1} min", b.time / 60.0);
        assert!((8.0..18.0).contains(&(b.time / 60.0)), "took {:.1} min", b.time / 60.0);
    }
}
