//! How a string of parts turns falling water into electricity, and where the power goes missing.
use crate::G;
use std::f32::consts::PI;

const DENSITY: f32 = 1000.0;
/// Height of the water wheel, in metres. It can't use more drop than this.
pub const WHEEL_SIZE: f32 = 4.0;
const WHEEL_RPM: f32 = 10.0;
const WHEEL_EFF: f32 = 0.70;
const TURBINE_RPM: f32 = 750.0;
const TURBINE_EFF: f32 = 0.85;
/// The speed the generator is made for.
pub const RATED_RPM: f32 = 750.0;
const GENERATOR_EFF: f32 = 0.88;
/// Above this share of its rated speed the generator's safety trip opens.
const TRIP: f32 = 1.3;
const GEAR_EFF: f32 = 0.96;
const VOLTS: f32 = 230.0;
/// Iron cable, 16 mm2, both ways: ohms per metre of run.
const CABLE_OHMS: f32 = 0.097 * 2.0 / 16.0;
const PIPE_FRICTION: f32 = 0.02;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Wheel,
    Turbine,
    Shaft,
    Gears3,
    Gears5,
    Generator,
    ThinPipe,
    WidePipe,
    Cable,
}

impl Part {
    pub const ALL: [Part; 9] = [
        Part::Wheel,
        Part::Shaft,
        Part::Gears3,
        Part::Gears5,
        Part::Generator,
        Part::Cable,
        Part::Turbine,
        Part::ThinPipe,
        Part::WidePipe,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Wheel => "Water wheel",
            Part::Turbine => "Turbine",
            Part::Shaft => "Shaft",
            Part::Gears3 => "Gears 1:3",
            Part::Gears5 => "Gears 1:5",
            Part::Generator => "Generator",
            Part::ThinPipe => "Thin pipe",
            Part::WidePipe => "Wide pipe",
            Part::Cable => "Cable",
        }
    }

    /// Inside width of a pipe, in metres.
    pub fn bore(self) -> f32 {
        if self == Part::ThinPipe { 0.15 } else { 0.30 }
    }

    /// Length along the axle, in metres.
    pub fn length(self) -> f32 {
        match self {
            Part::Wheel => 1.4,
            Part::Turbine => 1.2,
            Part::Shaft => 2.0,
            Part::Generator => 1.5,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cause {
    UnusedDrop,
    Splash,
    SideOn,
    Wheel,
    PipeFriction,
    Turbine,
    Gears,
    Slow,
    Generator,
    Cable,
}

impl Cause {
    pub fn text(self) -> &'static str {
        match self {
            Cause::UnusedDrop => "Drop taller than the wheel",
            Cause::Splash => "Water splashing off the wheel",
            Cause::SideOn => "Wheel not facing the water",
            Cause::Wheel => "Water leaving the buckets early",
            Cause::PipeFriction => "Friction in the pipe",
            Cause::Turbine => "Turbine",
            Cause::Gears => "Gear friction",
            Cause::Slow => "Generator turning too slowly",
            Cause::Generator => "Heat in the generator",
            Cause::Cable => "Heat in the cable",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Loss {
    pub cause: Cause,
    pub watts: f32,
}

/// Why nothing is being delivered.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    NoPipe,
    NoWater,
    NoGenerator,
    TooFast,
    NoCable,
}

impl Stop {
    pub fn text(self) -> &'static str {
        match self {
            Stop::NoPipe => "No pipe connected",
            Stop::NoWater => "No water reaching it",
            Stop::NoGenerator => "No generator on the axle",
            Stop::TooFast => "Generator tripped: turning too fast",
            Stop::NoCable => "No cable to the workshop",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Feed {
    /// m3/s
    pub flow: f32,
    /// Metres from the water's surface above to the machine below.
    pub drop: f32,
    /// Pipe length and bore, in metres.
    pub pipe: Option<(f32, f32)>,
    /// How squarely a wheel faces the water, 0 to 1.
    pub facing: f32,
}

impl Default for Feed {
    fn default() -> Self {
        Feed { flow: 0.0, drop: 0.0, pipe: None, facing: 1.0 }
    }
}

#[derive(Clone, Default, Debug)]
pub struct Report {
    /// Power in the falling water.
    pub input: f32,
    /// Power reaching the workshop.
    pub watts: f32,
    /// Speed at the end of the axle.
    pub rpm: f32,
    pub losses: Vec<Loss>,
    pub stop: Option<Stop>,
}

/// Height lost to friction per (m3/s)^2, from the Darcy-Weisbach equation.
fn pipe_drag(length: f32, bore: f32) -> f32 {
    PIPE_FRICTION * length / bore * 8.0 / (PI * PI * G * bore.powi(4))
}

/// The flow at which a pipe delivers most power: a third of the drop goes to friction.
pub fn best_flow(drop: f32, length: f32, bore: f32) -> f32 {
    (drop.max(0.0) / 3.0 / pipe_drag(length.max(0.5), bore)).sqrt()
}

/// `source` is the wheel or turbine, `links` whatever follows it on the axle, `cable` the cable run in metres.
pub fn solve(source: Part, links: &[Part], cable: Option<f32>, feed: Feed) -> Report {
    let mut r = Report { input: DENSITY * G * feed.flow * feed.drop.max(0.0), ..Default::default() };
    if source == Part::Turbine && feed.pipe.is_none() {
        r.stop = Some(Stop::NoPipe);
        return r;
    }
    if feed.flow < 0.003 || feed.drop < 0.1 {
        r.stop = Some(Stop::NoWater);
        return r;
    }
    let mut p = r.input;
    let mut lose = |p: &mut f32, cause: Cause, keep: f32| {
        let watts = *p * (1.0 - keep.clamp(0.0, 1.0));
        *p -= watts;
        if watts > 0.5 {
            r.losses.push(Loss { cause, watts });
        }
    };
    if source == Part::Wheel {
        let spare = (feed.drop - WHEEL_SIZE).max(0.0);
        lose(&mut p, Cause::UnusedDrop, (WHEEL_SIZE / feed.drop).min(1.0));
        // Water arriving from high above hits the buckets fast and bounces out.
        lose(&mut p, Cause::Splash, 1.0 / (1.0 + (spare / 2.0).powi(2)));
        lose(&mut p, Cause::SideOn, feed.facing);
        lose(&mut p, Cause::Wheel, WHEEL_EFF);
        r.rpm = WHEEL_RPM;
    } else if let Some((length, bore)) = feed.pipe {
        let lost = pipe_drag(length, bore) * feed.flow * feed.flow;
        lose(&mut p, Cause::PipeFriction, 1.0 - lost / feed.drop);
        lose(&mut p, Cause::Turbine, TURBINE_EFF);
        r.rpm = TURBINE_RPM;
    }
    let mut gears = 1.0;
    for part in links {
        match part {
            Part::Gears3 => r.rpm *= 3.0,
            Part::Gears5 => r.rpm *= 5.0,
            _ => continue,
        }
        gears *= GEAR_EFF;
    }
    lose(&mut p, Cause::Gears, gears);
    let speed = r.rpm / RATED_RPM;
    r.stop = if links.last() != Some(&Part::Generator) {
        Some(Stop::NoGenerator)
    } else if speed > TRIP {
        Some(Stop::TooFast)
    } else if cable.is_none() {
        Some(Stop::NoCable)
    } else {
        None
    };
    if r.stop.is_some() {
        return r;
    }
    lose(&mut p, Cause::Slow, speed);
    lose(&mut p, Cause::Generator, GENERATOR_EFF);
    let amps = p / VOLTS;
    let heat = amps * amps * CABLE_OHMS * cable.unwrap_or(0.0);
    let kept = if p > 0.0 { 1.0 - heat / p } else { 1.0 };
    lose(&mut p, Cause::Cable, kept);
    r.losses.sort_by(|a, b| b.watts.total_cmp(&a.watts));
    r.watts = p;
    r
}

#[cfg(test)]
mod tests {
    use super::{Part::*, *};

    const RIGHT: [Part; 4] = [Gears5, Gears5, Gears3, Generator];

    fn wheel(links: &[Part], flow: f32, drop: f32) -> Report {
        solve(Wheel, links, Some(20.0), Feed { flow, drop, ..Feed::default() })
    }

    fn turbine(flow: f32, bore: f32) -> Report {
        solve(Turbine, &[Generator], Some(45.0), Feed { flow, drop: 12.5, pipe: Some((20.0, bore)), ..Feed::default() })
    }

    #[test]
    fn wheel_on_4m_drop_makes_2kw_with_right_gears() {
        let r = wheel(&RIGHT, 0.12, 4.0);
        assert!((r.rpm - RATED_RPM).abs() < 1.0);
        assert!(r.watts > 2000.0 && r.watts < 3000.0, "{r:?}");
    }

    #[test]
    fn wheel_direct_drive_fails_and_blames_speed() {
        let r = wheel(&[Generator], 0.2, 4.0);
        assert!(r.watts < 100.0);
        assert_eq!(r.losses[0].cause, Cause::Slow);
        assert!(wheel(&[Gears5, Gears5, Generator], 0.15, 4.0).watts < 2000.0);
    }

    #[test]
    fn overgearing_trips_the_generator() {
        assert_eq!(wheel(&[Gears5, Gears5, Gears5, Generator], 0.15, 4.0).stop, Some(Stop::TooFast));
    }

    #[test]
    fn wheel_cannot_use_a_12m_drop() {
        let r = wheel(&RIGHT, 0.2, 12.0);
        assert!(r.watts < 1000.0, "{r:?}");
        assert!(matches!(r.losses[0].cause, Cause::UnusedDrop));
    }

    #[test]
    fn a_side_on_wheel_makes_nothing() {
        let r = solve(Wheel, &RIGHT, Some(20.0), Feed { flow: 0.2, drop: 4.0, facing: 0.0, pipe: None });
        assert!(r.watts < 1.0);
        assert_eq!(r.losses[0].cause, Cause::SideOn);
    }

    #[test]
    fn rapids_have_too_little_drop() {
        assert!(wheel(&RIGHT, 0.2, 1.3).watts < 2000.0);
    }

    #[test]
    fn turbine_on_12m_drop_makes_10kw() {
        assert!(turbine(0.17, 0.30).watts > 10_000.0);
    }

    #[test]
    fn thin_pipe_blames_friction() {
        let flow = best_flow(12.5, 20.0, 0.15);
        let r = turbine(flow, 0.15);
        assert!(r.watts < 10_000.0);
        assert_eq!(r.losses[0].cause, Cause::PipeFriction);
    }

    #[test]
    fn gap_gives_zero_and_names_the_gap() {
        let feed = Feed { flow: 0.2, drop: 4.0, ..Feed::default() };
        for (r, stop) in [
            (solve(Wheel, &[Gears5], Some(9.0), feed), Stop::NoGenerator),
            (solve(Wheel, &RIGHT, None, feed), Stop::NoCable),
            (solve(Wheel, &RIGHT, Some(9.0), Feed::default()), Stop::NoWater),
            (solve(Turbine, &RIGHT, Some(9.0), feed), Stop::NoPipe),
        ] {
            assert_eq!((r.watts, r.stop), (0.0, Some(stop)));
        }
    }

    #[test]
    fn losses_plus_output_equal_input() {
        for r in [wheel(&RIGHT, 0.12, 4.0), wheel(&[Gears5, Generator], 0.2, 9.0), turbine(0.17, 0.3), turbine(0.09, 0.15)] {
            let total = r.watts + r.losses.iter().map(|l| l.watts).sum::<f32>();
            assert!((total - r.input).abs() < r.input * 0.001, "{total} of {}", r.input);
        }
    }
}
