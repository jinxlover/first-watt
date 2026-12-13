//! Draws the things the player builds and drives.
use crate::{
    props::{mix, rgb},
    shape::Shape,
};
use macroquad::prelude::*;
use sim::{
    digger::{Digger, BUCKET},
    machine::{Part, WHEEL_SIZE},
    terrain::Terrain,
    valley,
    world::{Stage, Train, World},
};
use std::f32::consts::{FRAC_PI_2, TAU};

const WOOD: Color = Color::new(0.55, 0.40, 0.26, 1.0);
const DARK_WOOD: Color = Color::new(0.38, 0.27, 0.18, 1.0);
const IRON: Color = Color::new(0.36, 0.37, 0.39, 1.0);
const COPPER: Color = Color::new(0.68, 0.38, 0.20, 1.0);
const CLAY: Color = Color::new(0.68, 0.40, 0.27, 1.0);
const YELLOW: Color = Color::new(0.88, 0.62, 0.13, 1.0);

fn tube(s: &mut Shape, a: Vec3, b: Vec3, r: f32, sides: u32, c: Color) {
    let d = b - a;
    if d.length() > 0.01 {
        let turn = Quat::from_rotation_arc(Vec3::Y, d.normalize());
        s.cone(Mat4::from_rotation_translation(turn, a), r, r, d.length(), sides, c);
    }
}

/// Local frame on an axle: x runs along it, y is up.
fn frame(at: Vec3, yaw: f32) -> Mat4 {
    Mat4::from_translation(at) * Mat4::from_rotation_y(FRAC_PI_2 - yaw)
}

fn spin(m: Mat4, angle: f32) -> Mat4 {
    m * Mat4::from_rotation_x(angle)
}

fn legs(s: &mut Shape, m: Mat4, height: f32, half: f32, c: Color) {
    for side in [-1.0, 1.0] {
        let top = m.transform_point3(vec3(0., 0., side * 0.12));
        let foot = m.transform_point3(vec3(0., -height - 0.2, side * half));
        tube(s, foot, top, 0.07, 5, c);
    }
}

/// One part, drawn centred at `at` on an axle `height` above the ground.
pub fn part(s: &mut Shape, p: Part, at: Vec3, yaw: f32, height: f32, angle: f32) {
    let m = frame(at, yaw);
    let l = p.length();
    let axle = |s: &mut Shape, r: f32| {
        let end = vec3(l * 0.5, 0., 0.);
        tube(s, m.transform_point3(-end), m.transform_point3(end), r, 7, IRON);
    };
    match p {
        Part::Wheel => {
            axle(s, 0.12);
            let r = WHEEL_SIZE * 0.5;
            for k in 0..16 {
                let a = spin(m, angle + k as f32 / 16.0 * TAU);
                let c = if k % 2 == 0 { WOOD } else { mix(WOOD, DARK_WOOD, 0.3) };
                // Bucket, rim on each side, and every other spoke.
                s.cuboid(a * Mat4::from_translation(vec3(0., r - 0.18, 0.1)) * Mat4::from_rotation_x(0.6), vec3(1.0, 0.05, 0.5), c);
                for side in [-0.52, 0.52] {
                    s.cuboid(a * Mat4::from_translation(vec3(side, r - 0.16, 0.)), vec3(0.07, 0.32, r * TAU / 16.0 + 0.02), DARK_WOOD);
                    if k % 2 == 0 {
                        s.cuboid(a * Mat4::from_translation(vec3(side, r * 0.5, 0.)), vec3(0.07, r, 0.1), c);
                    }
                }
            }
            for side in [-0.66, 0.66] {
                legs(s, m * Mat4::from_translation(vec3(side, 0., 0.)), height, 0.9, DARK_WOOD);
            }
        }
        Part::Turbine => {
            axle(s, 0.08);
            tube(s, m.transform_point3(vec3(-0.35, 0., 0.)), m.transform_point3(vec3(0.35, 0., 0.)), 0.62, 14, IRON);
            tube(s, m.transform_point3(vec3(-0.42, 0., 0.)), m.transform_point3(vec3(0.42, 0., 0.)), 0.3, 10, COPPER);
            let a = spin(m, angle);
            s.cuboid(a * Mat4::from_translation(vec3(0.5, 0., 0.)), vec3(0.08, 0.5, 0.1), COPPER);
            s.cuboid(m * Mat4::from_translation(vec3(0., -height + 0.1, 0.)), vec3(1.0, 0.5, 1.3), rgb(128, 122, 112));
        }
        Part::Shaft => {
            axle(s, 0.09);
            s.cuboid(spin(m, angle), vec3(0.12, 0.3, 0.3), IRON);
            legs(s, m, height, 0.5, DARK_WOOD);
        }
        Part::Gears3 | Part::Gears5 => {
            axle(s, 0.08);
            let r = if p == Part::Gears5 { 0.75 } else { 0.5 };
            for (x, r, way) in [(-0.2, r, 1.0), (0.2, 0.2, -3.0)] {
                let a = spin(m, angle * way);
                tube(s, a.transform_point3(vec3(x - 0.07, 0., 0.)), a.transform_point3(vec3(x + 0.07, 0., 0.)), r, 14, WOOD);
                for k in 0..14 {
                    let t = a * Mat4::from_rotation_x(k as f32 / 14.0 * TAU) * Mat4::from_translation(vec3(x, r, 0.));
                    s.cuboid(t, vec3(0.12, 0.12, 0.07), DARK_WOOD);
                }
            }
            legs(s, m, height, 0.45, DARK_WOOD);
        }
        Part::Generator => {
            axle(s, 0.07);
            tube(s, m.transform_point3(vec3(-0.5, 0., 0.)), m.transform_point3(vec3(0.5, 0., 0.)), 0.48, 14, rgb(58, 92, 88));
            for x in [-0.3, 0., 0.3] {
                tube(s, m.transform_point3(vec3(x - 0.06, 0., 0.)), m.transform_point3(vec3(x + 0.06, 0., 0.)), 0.52, 14, COPPER);
            }
            s.cuboid(m * Mat4::from_translation(vec3(0.1, 0.56, 0.)), vec3(0.4, 0.22, 0.3), IRON);
            for x in [-0.4, 0.4] {
                legs(s, m * Mat4::from_translation(vec3(x, 0., 0.)), height, 0.5, IRON);
            }
        }
        _ => {}
    }
}

pub fn train(s: &mut Shape, t: &Train, ground: &Terrain, clock: f32) {
    let height = t.axle_height() - t.base[1];
    let running = t.flow() > 0.01 && t.report.rpm > 0.0;
    let mut rpm = if t.source == Part::Wheel { 10.0 } else { 750.0 };
    // Fast axles are drawn slower than life, or they would seem to stand still.
    let angle = |rpm: f32| if running { clock * (rpm / 60.0 * TAU).min(14.0) } else { 0.0 };
    part(s, t.source, t.along(0.0).into(), t.yaw, height, angle(rpm));
    let mut x = t.source.length() * 0.5;
    for p in &t.links {
        part(s, *p, t.along(x + p.length() * 0.5).into(), t.yaw, height, angle(rpm));
        x += p.length();
        rpm *= match p {
            Part::Gears3 => 3.0,
            Part::Gears5 => 5.0,
            _ => 1.0,
        };
    }
    if let Some(p) = &t.pipe {
        let c = if p.kind == Part::WidePipe { CLAY } else { IRON };
        pipe(s, p.intake.into(), t.along(0.0).into(), p.kind.bore() * 0.5 + 0.05, ground, c);
    }
    if t.cable.is_some() {
        cable(s, t.along(t.end() - 0.65).into(), ground);
    }
}

pub fn pipe(s: &mut Shape, from: Vec3, to: Vec3, r: f32, ground: &Terrain, c: Color) {
    const STEPS: usize = 14;
    let at = |k: usize| {
        let p = from.lerp(to, k as f32 / STEPS as f32);
        vec3(p.x, p.y.max(ground.height(p.x, p.z) + r), p.z)
    };
    for k in 0..STEPS {
        tube(s, at(k), at(k + 1), r, 8, c);
        tube(s, at(k + 1) - (at(k + 1) - at(k)).normalize_or_zero() * 0.12, at(k + 1), r * 1.25, 8, mix(c, IRON, 0.4));
    }
}

/// Cable on poles from a generator to the workshop.
fn cable(s: &mut Shape, from: Vec3, ground: &Terrain) {
    let [wx, wz] = valley::WORKSHOP;
    let to = vec3(wx, ground.height(wx, wz) + 4.1, wz);
    let poles = ((from.distance(to) / 9.0) as usize).max(1);
    let mut last = from + Vec3::Y * 0.6;
    for k in 1..=poles + 1 {
        let p = from.lerp(to, k as f32 / (poles + 1) as f32);
        let y = ground.height(p.x, p.z);
        let top = if k > poles { to } else { vec3(p.x, y + 4.0, p.z) };
        if k <= poles {
            tube(s, vec3(p.x, y - 0.3, p.z), top + Vec3::Y * 0.2, 0.09, 6, DARK_WOOD);
            s.cuboid(Mat4::from_translation(top), vec3(0.5, 0.08, 0.5), DARK_WOOD);
        }
        let sag = last.distance(top) * 0.05;
        let hang = |f: f32| last.lerp(top, f) - Vec3::Y * sag * 4.0 * f * (1.0 - f);
        for j in 0..6 {
            tube(s, hang(j as f32 / 6.0), hang((j + 1) as f32 / 6.0), 0.025, 4, rgb(30, 28, 28));
        }
        last = top;
    }
}

/// `lift` is how far the bucket is held off the ground.
pub fn digger(s: &mut Shape, d: &Digger, ground: &Terrain, lift: f32, inside: bool) {
    let at = Vec3::from(d.pos);
    let tracks = Mat4::from_translation(at) * Mat4::from_rotation_y(-d.heading);
    let dark = rgb(44, 42, 42);
    for side in [-0.95, 0.95] {
        s.cuboid(tracks * Mat4::from_translation(vec3(side, 0.36, 0.)), vec3(0.5, 0.5, 3.0), dark);
        s.cuboid(tracks * Mat4::from_translation(vec3(side, 0.38, 0.)), vec3(0.42, 0.72, 2.4), dark);
        for k in -2..=2 {
            let hub = tracks * Mat4::from_translation(vec3(side + side.signum() * 0.26, 0.3, k as f32 * 0.55));
            s.cuboid(hub, vec3(0.04, 0.3, 0.3), IRON);
        }
    }
    s.cuboid(tracks * Mat4::from_translation(vec3(0., 0.5, 0.)), vec3(1.5, 0.35, 1.6), IRON);
    let m = Mat4::from_translation(at) * Mat4::from_rotation_y(-d.swing);
    let put = |x: f32, y: f32, z: f32| m * Mat4::from_translation(vec3(x, y, z));
    s.cuboid(put(0., 1.0, 0.5), vec3(2.1, 0.5, 2.6), YELLOW);
    s.cuboid(put(0., 1.5, 1.2), vec3(2.1, 0.6, 1.2), YELLOW);
    s.cuboid(put(0., 1.45, 1.85), vec3(1.9, 0.6, 0.15), dark);
    if !inside {
        s.cuboid(put(-0.6, 1.95, 0.), vec3(0.9, 1.4, 1.3), rgb(52, 66, 72));
        s.cuboid(put(-0.6, 2.7, 0.), vec3(1.0, 0.1, 1.45), YELLOW);
    }
    // Boom, stick and bucket reach from the pivot to the bucket, elbow up.
    let [bx, bz] = d.bucket();
    let tip = vec3(bx, ground.height(bx, bz) + 0.25 + lift, bz);
    let root = m.transform_point3(vec3(0.35, 1.5, -0.7));
    let wrist = tip + Vec3::Y * 0.6;
    let (l1, l2) = (4.0, 3.4);
    let span = wrist - root;
    let reach = span.length().clamp(0.9, l1 + l2 - 0.05);
    let along = span.normalize();
    let side = along.cross(Vec3::Y).normalize_or_zero();
    let up = side.cross(along).normalize_or_zero();
    let a = (l1 * l1 + reach * reach - l2 * l2) / (2.0 * reach);
    let elbow = root + along * a + up * (l1 * l1 - a * a).max(0.0).sqrt();
    tube(s, root, elbow, 0.17, 4, YELLOW);
    tube(s, elbow, wrist, 0.13, 4, YELLOW);
    tube(s, root.lerp(elbow, 0.35) - Vec3::Y * 0.3, root.lerp(elbow, 0.75), 0.06, 6, IRON);
    let b = Mat4::from_translation(tip) * Mat4::from_rotation_y(-d.swing);
    let bit = |x: f32, y: f32, z: f32| b * Mat4::from_translation(vec3(x, y, z));
    s.cuboid(bit(0., 0.3, -0.35), vec3(1.0, 0.7, 0.08), dark);
    s.cuboid(bit(0., 0., 0.), vec3(1.0, 0.08, 0.75), dark);
    for x in [-0.5, 0.5] {
        s.cuboid(bit(x, 0.28, 0.), vec3(0.06, 0.6, 0.75), dark);
    }
    for x in [-0.4, -0.13, 0.13, 0.4] {
        s.cuboid(bit(x, 0., 0.45), vec3(0.1, 0.07, 0.25), IRON);
    }
    if d.load > 0.02 {
        let f = d.load / BUCKET;
        s.blob(b.transform_point3(vec3(0., 0.15 + 0.3 * f, 0.)), vec3(0.45, 0.1 + 0.3 * f, 0.35), 3.0, rgb(112, 78, 50));
    }
}

/// Warm light in the workshop once it has the power it asked for.
pub fn lights(s: &mut Shape, w: &World) {
    if w.supplied < Stage::First.watts() {
        return;
    }
    let [x, z] = valley::WORKSHOP;
    let m = Mat4::from_translation(vec3(x, w.ground.height(x, z), z)) * Mat4::from_rotation_y(0.35);
    let at = |x: f32, y: f32, z: f32| m * Mat4::from_translation(vec3(x, y, z));
    let warm = rgb(255, 206, 120);
    s.glow = true;
    s.cuboid(at(1.3, 1.6, 2.35), vec3(1.24, 0.74, 0.03), warm);
    s.cuboid(at(3.07, 1.6, 0.), vec3(0.03, 0.8, 1.5), warm);
    s.cone(at(3.8, 3.08, 3.0), 0.14, 0.1, 0.14, 8, warm);
    s.glow = false;
}
