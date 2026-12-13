//! What the player can do: gather, craft, build and drive.
use crate::{page, parts, scene::Scene, shape::Shape};
use macroquad::prelude::*;
use sim::{
    machine::{Part, RATED_RPM},
    player::{Player, Walk, EYE},
    stock::{recipe, Raw, Station},
    valley,
    world::{BadSpot, Stage, World, HOLD, SWING_TIME},
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use std::fmt::Write;

/// How far the player can reach to build, in metres.
const REACH: f32 = 9.0;

pub struct Play {
    pub world: World,
    pub player: Player,
    pub driving: bool,
    holding: Option<Part>,
    menu: Option<Station>,
    /// Where the pipe in hand starts.
    pipe_from: Option<Vec3>,
    turned: f32,
    swing: f32,
    lift: f32,
    /// Ground changed since the picture was last rebuilt.
    dirty: Vec<[f32; 2]>,
    since_rebuild: f32,
    ghost: Option<(Part, Vec3, f32, f32)>,
    prompt: String,
    looking_at: Option<usize>,
    stage: Stage,
}

#[derive(Default)]
pub struct Keys {
    pub walk: Walk,
    pub use_key: bool,
    pub rotate: bool,
    pub cancel: bool,
    pub number: Option<usize>,
    pub left: bool,
    pub left_hit: bool,
    pub right: bool,
    pub right_hit: bool,
}

impl Keys {
    pub fn read() -> Self {
        let down = |keys: [KeyCode; 2]| keys.iter().any(|k| is_key_down(*k)) as i32 as f32;
        use KeyCode::*;
        Keys {
            walk: Walk {
                forward: down([W, Up]) - down([S, Down]),
                right: down([D, Right]) - down([A, Left]),
                run: is_key_down(LeftShift),
                jump: is_key_pressed(Space),
            },
            use_key: is_key_pressed(E),
            rotate: is_key_pressed(R),
            cancel: is_key_pressed(Q),
            number: [Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9].iter().position(|k| is_key_pressed(*k)),
            left: is_mouse_button_down(MouseButton::Left),
            left_hit: is_mouse_button_pressed(MouseButton::Left),
            right: is_mouse_button_down(MouseButton::Right),
            right_hit: is_mouse_button_pressed(MouseButton::Right),
        }
    }
}

/// Shortest distance from a point to the line of sight, and how far along it that is.
fn off_sight(eye: Vec3, look: Vec3, p: Vec3) -> (f32, f32) {
    let along = (p - eye).dot(look).max(0.0);
    ((eye + look * along).distance(p), along)
}

impl Play {
    pub fn new() -> Self {
        let world = World::new();
        let mut player = Player::at(&world.ground, 34.0, 88.0, 0.22);
        player.pitch = 0.08;
        Play {
            world,
            player,
            driving: false,
            holding: None,
            menu: None,
            pipe_from: None,
            turned: 0.0,
            swing: 0.0,
            lift: 1.0,
            dirty: Vec::new(),
            since_rebuild: 0.0,
            ghost: None,
            prompt: String::new(),
            looking_at: None,
            stage: Stage::First,
        }
    }

    pub fn eye(&self) -> Vec3 {
        if self.driving {
            let d = &self.world.digger;
            let (s, c) = d.swing.sin_cos();
            Vec3::from(d.pos) + vec3(-c * 0.7 + s * 0.95, 2.6, -s * 0.7 - c * 0.95)
        } else {
            Vec3::from(self.player.pos) + Vec3::Y * EYE
        }
    }

    pub fn look(&self) -> Vec3 {
        Vec3::from(self.player.forward())
    }

    /// Where the line of sight meets the ground.
    fn aim(&self, far: f32) -> Option<Vec3> {
        let (eye, look) = (self.eye(), self.look());
        let mut d = 0.5;
        while d < far {
            let p = eye + look * d;
            let y = self.world.ground.height(p.x, p.z);
            if p.y <= y {
                return Some(vec3(p.x, y, p.z));
            }
            d += 0.08;
        }
        None
    }

    pub fn update(&mut self, k: &Keys, dt: f32, scene: &mut Scene) {
        self.ghost = None;
        self.prompt.clear();
        self.looking_at = None;
        if self.driving {
            self.drive(k, dt);
        } else {
            self.on_foot(k, dt, scene);
        }
        self.world.step(dt);
        if self.world.demand.stage != self.stage {
            self.stage = self.world.demand.stage;
            page::sound("goal", 1.0);
        }
        self.since_rebuild += dt;
        if self.since_rebuild > 0.1 && !self.dirty.is_empty() {
            for [x, z] in std::mem::take(&mut self.dirty) {
                scene.ground_changed(&self.world.ground, x, z, 2.6);
            }
            self.since_rebuild = 0.0;
        }
    }

    fn drive(&mut self, k: &Keys, dt: f32) {
        let aim = self.aim(16.0);
        let World { digger, ground, water, .. } = &mut self.world;
        let before = digger.heading;
        digger.drive(ground, k.walk.forward, k.walk.right, dt);
        self.player.yaw += digger.heading - before;
        if let Some(p) = aim {
            digger.aim(p.x, p.z, dt);
        }
        let [x, z] = digger.bucket();
        let moved = if k.left {
            digger.dig(ground, dt)
        } else if k.right {
            digger.dump(ground, dt)
        } else {
            0.0
        };
        if moved > 0.0 && self.dirty.last().is_none_or(|d| (d[0] - x).hypot(d[1] - z) > 0.4) {
            self.dirty.push([x, z]);
        }
        let want = if k.left { -0.15 } else { 1.0 };
        self.lift += (want - self.lift) * (dt * 7.0).min(1.0);
        page::sound("engine", 0.5 + 0.5 * (moved > 0.0 || k.walk.forward != 0.0) as i32 as f32);

        // The stream's level where it runs past, so the player can judge how deep to cut.
        let sz = z.clamp(40.0, 53.0);
        let sx = valley::stream_x(sz);
        let level = ground.height(sx, sz) + water.depth(sx, sz).max(0.05);
        let cut = ground.height(x, z) - level;
        let _ = write!(
            self.prompt,
            "{}|{}",
            if digger.load > 0.75 { "Bucket full. Right mouse: tip" } else { "Left mouse: dig   Right mouse: tip   E: climb out" },
            if cut.abs() < 6.0 {
                format!("Ground here is {:.1} m {} the stream", cut.abs(), if cut > 0.0 { "above" } else { "below" })
            } else {
                String::new()
            }
        );
        if k.use_key {
            let [x, z] = digger.step_out();
            let yaw = self.player.yaw;
            self.player = Player::at(ground, x, z, yaw);
            self.driving = false;
            page::sound("engine", 0.0);
        }
    }

    fn on_foot(&mut self, k: &Keys, dt: f32, scene: &mut Scene) {
        self.player.update(&self.world.ground, k.walk, dt);
        let at = Vec3::from(self.player.pos);
        let station = [Station::Workbench, Station::Furnace].into_iter().find(|s| {
            let [x, z] = s.at();
            (at.x - x).hypot(at.z - z) < 2.6
        });
        if let Some(open) = self.menu {
            if station != Some(open) || k.use_key || k.cancel {
                self.menu = None;
                return;
            }
            if let Some(p) = k.number.and_then(|n| open.makes().get(n).copied()) {
                let stock = &mut self.world.stock;
                let made = if k.walk.run { stock.uncraft(p, open) } else { stock.craft(p, open).is_ok() };
                page::sound(if made { "craft" } else { "no" }, 1.0);
            }
            return;
        }
        if let Some(n) = k.number {
            let p = Part::ALL[n];
            self.pipe_from = None;
            self.holding = (self.holding != Some(p) && self.world.stock.count(p) > 0).then_some(p);
        }
        if k.cancel {
            self.holding = None;
            self.pipe_from = None;
        }
        if k.rotate {
            self.turned += FRAC_PI_4;
        }
        let near_digger = at.distance(self.world.digger.pos.into()) < 4.2;
        if k.use_key && (station.is_some() || near_digger) {
            self.holding = None;
            self.pipe_from = None;
        }
        if let Some(p) = self.holding {
            if self.world.stock.count(p) == 0 {
                self.holding = None;
                self.pipe_from = None;
            } else {
                self.build(p, k);
                return;
            }
        }
        if let Some(s) = station {
            self.prompt = format!("E: use the {}", s.name().to_lowercase());
            if k.use_key {
                self.menu = Some(s);
            }
            return;
        }
        if near_digger {
            self.prompt = "E: drive the excavator".into();
            if k.use_key {
                self.driving = true;
                self.world.digger.load = 0.0;
                self.prompt.clear();
            }
            return;
        }
        let (eye, look) = (self.eye(), self.look());
        if let Some(i) = self.nearest_train(|_| true) {
            self.looking_at = Some(i);
            let t = &self.world.trains[i];
            let last = match (&t.cable, t.links.last(), &t.pipe) {
                (Some(_), ..) => "cable",
                (_, Some(p), _) => p.name(),
                (.., Some(_)) => "pipe",
                _ => t.source.name(),
            };
            self.prompt = format!("Right mouse: take off the {}", last.to_lowercase());
            if k.right_hit {
                self.world.take_apart(i);
                page::sound("place", 0.7);
            }
            return;
        }
        let found = (0..self.world.sources.len())
            .filter(|&i| {
                let s = &self.world.sources[i];
                s.left > 0 && Vec3::from(s.at).distance(at) < 3.4
            })
            .map(|i| (i, off_sight(eye, look, Vec3::from(self.world.sources[i].at) + Vec3::Y * 0.8).0))
            .filter(|(_, off)| *off < 1.5)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = found else {
            self.swing = 0.0;
            return;
        };
        let s = &self.world.sources[i];
        let verb = match s.kind {
            Raw::Wood => "chop wood",
            Raw::Clay => "dig clay",
            Raw::Ore => "break off iron ore",
        };
        self.prompt = format!("Hold left mouse: {verb}|{} left", s.left);
        if k.left {
            self.swing += dt;
            if self.swing >= SWING_TIME {
                self.swing = 0.0;
                self.world.gather(i);
                page::sound("gather", 1.0);
                if self.world.sources[i].left == 0 {
                    let [x, _, z] = self.world.sources[i].at;
                    scene.source_gone(&self.world.ground, &self.world.sources, x, z);
                }
            }
        } else {
            self.swing = 0.0;
        }
    }

    /// The machine nearest the line of sight, within reach.
    fn nearest_train(&self, want: impl Fn(&sim::world::Train) -> bool) -> Option<usize> {
        let (eye, look) = (self.eye(), self.look());
        let mut best = (1.6, None);
        for (i, t) in self.world.trains.iter().enumerate().filter(|(_, t)| want(t)) {
            for k in 0..=6 {
                let (off, along) = off_sight(eye, look, t.along(t.end() * k as f32 / 6.0).into());
                if off < best.0 && along < REACH {
                    best = (off, Some(i));
                }
            }
        }
        best.1
    }

    fn build(&mut self, p: Part, k: &Keys) {
        let mut placed = false;
        match p {
            Part::Wheel | Part::Turbine => {
                let yaw = self.player.yaw + FRAC_PI_2 + self.turned;
                if let Some(g) = self.aim(REACH) {
                    let spot = self.world.can_place(p, g.x, g.z);
                    let fits = spot.is_ok();
                    let h = if p == Part::Wheel { 2.0 } else { 0.9 };
                    if fits {
                        self.ghost = Some((p, g + Vec3::Y * h, yaw, h));
                    }
                    self.prompt = if spot == Err(BadSpot::Steep) {
                        "The ground is too steep here".into()
                    } else if !fits {
                        "Too close to something else".into()
                    } else if p == Part::Wheel {
                        let s = self.world.site(g.x, g.z, yaw);
                        let note = match () {
                            _ if s.flow < 0.003 => "",
                            _ if s.drop > 4.8 => ". Too far: it would splash off the wheel",
                            _ if s.facing < 0.8 => ". Turn the wheel to face it",
                            _ => "",
                        };
                        format!("Left mouse: place   R: turn|Water here: {:.0} litres a second, dropping {:.1} m{note}", s.flow * 1000.0, s.drop)
                    } else {
                        "Left mouse: place   R: turn".into()
                    };
                    placed = fits && k.left_hit && self.world.place(p, g.x, g.z, yaw);
                } else {
                    self.prompt = "Aim at the ground".into();
                }
            }
            Part::Shaft | Part::Gears3 | Part::Gears5 | Part::Generator => {
                match self.nearest_train(|t| !t.complete()) {
                    Some(i) => {
                        let t = &self.world.trains[i];
                        let h = t.axle_height() - t.base[1];
                        self.ghost = Some((p, t.along(t.end() + p.length() * 0.5).into(), t.yaw, h));
                        self.prompt = if self.world.buried(i, p) {
                            "The ground is in the way|Dig it clear, or take the wheel down and turn it with R".into()
                        } else {
                            "Left mouse: fit to the axle".into()
                        };
                        placed = k.left_hit && self.world.attach(i, p);
                    }
                    None => self.prompt = "Look at a wheel or turbine to fit this to its axle".into(),
                }
            }
            Part::Cable => match self.nearest_train(|t| t.complete() && t.cable.is_none()) {
                Some(i) => {
                    let (m, coils) = self.world.cable_needed(i).unwrap_or_default();
                    let have = self.world.stock.count(p);
                    self.prompt = if have >= coils {
                        format!("Left mouse: run cable to the workshop|{m:.0} m, uses {coils}")
                    } else {
                        format!("The workshop is {m:.0} m away|Needs {coils} cable, you have {have}")
                    };
                    placed = k.left_hit && self.world.connect_cable(i);
                }
                None => self.prompt = "Look at a generator to run cable to the workshop".into(),
            },
            Part::ThinPipe | Part::WidePipe => match self.pipe_from {
                None => {
                    let wet = self.aim(REACH).filter(|g| self.world.water.depth(g.x, g.z) > 0.03);
                    self.prompt = if wet.is_some() {
                        "Left mouse: put the pipe's top end here".into()
                    } else {
                        "Aim at water above a turbine".into()
                    };
                    if k.left_hit && wet.is_some() {
                        self.pipe_from = wet;
                        page::sound("place", 1.0);
                    }
                }
                Some(from) => match self.nearest_train(|t| t.source == Part::Turbine && t.pipe.is_none()) {
                    Some(i) => match self.world.pipe_needed(i, from.x, from.z) {
                        Some((m, n)) => {
                            let have = self.world.stock.count(p);
                            self.prompt = if have >= n {
                                format!("Left mouse: connect the pipe|{m:.0} m, uses {n}")
                            } else {
                                format!("The pipe has to run {m:.0} m|Needs {n}, you have {have}")
                            };
                            placed = k.left_hit && self.world.connect_pipe(i, p, from.x, from.z);
                        }
                        None => self.prompt = "Water can't run down to here|Q: start again".into(),
                    },
                    None => self.prompt = "Now look at the turbine to connect the bottom end|Q: start again".into(),
                },
            },
        }
        if placed {
            self.ghost = None;
            self.pipe_from = None;
            if matches!(p, Part::Cable | Part::ThinPipe | Part::WidePipe) {
                self.holding = None;
            }
            page::sound("place", 1.0);
        } else if k.left_hit && self.pipe_from.is_none() {
            page::sound("no", 1.0);
        }
    }

    /// Everything that moves or was built, drawn fresh each frame.
    pub fn draw(&self, clock: f32) -> Shape {
        let mut s = Shape::new();
        for t in &self.world.trains {
            parts::train(&mut s, t, &self.world.ground, clock);
        }
        parts::digger(&mut s, &self.world.digger, &self.world.ground, self.lift, self.driving);
        parts::lights(&mut s, &self.world);
        if let Some(from) = self.pipe_from {
            let end = self.player.pos;
            parts::pipe(&mut s, from, Vec3::from(end) + Vec3::Y * 0.9, 0.1, &self.world.ground, Color::new(0.7, 0.45, 0.3, 1.0));
        }
        if let Some((p, at, yaw, h)) = self.ghost {
            s.glow = true;
            parts::part(&mut s, p, at, yaw, h, 0.0);
            s.glow = false;
        }
        s
    }

    /// Where things are, as JSON for an automatic test.
    pub fn places(&self) -> String {
        let w = &self.world;
        let ends: Vec<String> = w.trains.iter().map(|t| format!("{:?}", t.along(t.end() + 0.5))).collect();
        let left: Vec<String> = w
            .sources
            .iter()
            .filter(|s| s.left > 0)
            .map(|s| format!("[{},{},{}]", s.kind as i32, s.at[0], s.at[2]))
            .collect();
        // Ground heights over the terrace: x 40 to 70 and z 48 to 64, every half metre.
        let ground: Vec<String> = (0..33 * 61)
            .map(|k| format!("{:.2}", w.ground.height(40.0 + (k % 61) as f32 * 0.5, 48.0 + (k / 61) as f32 * 0.5)))
            .collect();
        format!("{{\"ends\":[{}],\"sources\":[{}],\"ground\":[{}]}}", ends.join(","), left.join(","), ground.join(","))
    }

    /// What to do next, worked out from what is built so far.
    fn hint(&self) -> &'static str {
        let w = &self.world;
        let wheel = w.trains.iter().find(|t| t.source == Part::Wheel);
        let turbine = w.trains.iter().find(|t| t.source == Part::Turbine);
        match w.demand.stage {
            Stage::Done => "You built a hydro power station.",
            _ if w.supplied >= w.demand.stage.watts() => "Keep it running.",
            Stage::First => match wheel {
                None if w.stock.count(Part::Wheel) > 0 => {
                    "A wheel needs water dropping about 4 m onto it. The cliff below the excavator is tall enough, but dry."
                }
                None => "Gather wood, clay and iron ore. Make parts at the workbench and furnace beside the workshop.",
                Some(t) if t.flow() < 0.01 => {
                    "Cut a channel from the stream to the cliff edge above the wheel. Tip soil in the stream just past it to turn the water."
                }
                Some(t) if !t.complete() => "The wheel turns 10 times a minute. A generator needs 750. Gears multiply: 1:5 then 1:3 makes 1:15.",
                Some(t) if t.cable.is_none() => "Run cable from the generator to the workshop.",
                Some(_) => "Look at the machine to see where the power is going.",
            },
            Stage::Second => match turbine {
                None => "A wheel can only use a drop as tall as itself. A turbine uses all of it. Stand one at the foot of the big waterfall.",
                Some(t) if t.pipe.is_none() => "Run pipe from the stream at the top of the big waterfall. The way up is on the right of the valley.",
                Some(t) if !t.complete() => "The turbine turns 750 times a minute, the speed a generator needs.",
                Some(t) if t.cable.is_none() => "Run cable from the generator to the workshop.",
                Some(_) => "Look at the machine to see where the power is going.",
            },
        }
    }

    /// The on-screen text, as lines of name, tab, value.
    pub fn hud(&self, playing: bool) -> String {
        let w = &self.world;
        let mut o = String::new();
        let goal = match w.demand.stage {
            Stage::First => "The workshop needs 2 kW for one minute",
            Stage::Second => "The workshop now needs 10 kW for one minute",
            Stage::Done => "The workshop has all the power it needs",
        };
        let _ = writeln!(o, "playing\t{}", playing as i32);
        let _ = writeln!(o, "goal\t{goal}");
        let _ = writeln!(o, "hint\t{}", self.hint());
        let _ = writeln!(o, "kw\t{:.1}|{:.0}|{:.0}", w.supplied / 1000.0, w.demand.stage.watts() / 1000.0, w.demand.held / HOLD * 100.0);
        let _ = writeln!(o, "done\t{}", (w.demand.stage == Stage::Done) as i32);
        let _ = writeln!(o, "prompt\t{}", self.prompt);
        let raw = [Raw::Wood, Raw::Clay, Raw::Ore].map(|r| format!("{} {}", w.stock.raw(r), r.name()));
        let _ = writeln!(o, "raw\t{}", raw.join("|"));
        let bar: Vec<String> = Part::ALL
            .iter()
            .map(|p| format!("{};{};{}", p.name(), w.stock.count(*p), (self.holding == Some(*p)) as i32))
            .collect();
        let _ = writeln!(o, "bar\t{}", bar.join("|"));
        if let Some(s) = self.menu {
            let rows: Vec<String> = s
                .makes()
                .iter()
                .map(|p| {
                    let cost: Vec<String> = [Raw::Wood, Raw::Clay, Raw::Ore]
                        .iter()
                        .zip(recipe(*p).1)
                        .filter(|(_, n)| *n > 0)
                        .map(|(r, n)| format!("{n} {}", r.name()))
                        .collect();
                    let size = match p {
                        Part::Cable => " (10 m)",
                        Part::ThinPipe | Part::WidePipe => " (5 m)",
                        _ => "",
                    };
                    format!("{}{size};{};{};{}", p.name(), cost.join(", "), w.stock.can_make(*p) as i32, w.stock.count(*p))
                })
                .collect();
            let _ = writeln!(o, "menu\t{}|{}", s.name(), rows.join("|"));
        }
        if let Some(t) = self.looking_at.and_then(|i| w.trains.get(i)) {
            let r = &t.report;
            let mut rows = vec![format!("Water;{:.0} L/s, {:.1} m drop", t.flow() * 1000.0, t.drop())];
            if r.rpm > 0.0 {
                rows.push(format!("Axle speed;{:.0} of {RATED_RPM:.0} rpm", r.rpm));
            }
            rows.push(format!("Power in the water;{:.2} kW", r.input / 1000.0));
            rows.extend(r.losses.iter().map(|l| format!("{};-{:.2} kW", l.cause.text(), l.watts / 1000.0)));
            rows.push(format!("Reaching the workshop;{:.2} kW", r.watts / 1000.0));
            let stop = r.stop.map_or("", |s| s.text());
            let _ = writeln!(o, "info\t{}|{stop}|{}", t.source.name(), rows.join("|"));
        }
        o
    }
}
