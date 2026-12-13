//! Things that stand in the valley: trees, boulders, the workshop, and the hills beyond.
use crate::shape::Shape;
use macroquad::prelude::*;
use sim::{
    stock::{Raw, Rng, Source, Station},
    terrain::Terrain,
    valley::{self, noise, smooth},
    SIZE,
};

/// The rounded shape that casts a tree's shade.
pub fn tree_shade(t: &Source) -> [Vec3; 2] {
    [Vec3::from(t.at) + vec3(0., t.height * 0.58, 0.), vec3(t.width, t.height * 0.46, t.width)]
}

pub fn workshop_shade(t: &Terrain) -> [Vec3; 2] {
    let [x, z] = valley::WORKSHOP;
    [vec3(x, t.height(x, z) + 1.7, z), vec3(3.5, 2.5, 2.9)]
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.)
}

/// An ore outcrop or a clay bank.
pub fn deposit(s: &mut Shape, d: &Source, k: f32) {
    let at = Vec3::from(d.at);
    let ore = d.kind == Raw::Ore;
    for (j, (x, z, r)) in [(0., 0., 0.75), (0.7, 0.25, 0.5), (-0.5, 0.45, 0.42), (0.1, -0.6, 0.4)].into_iter().enumerate() {
        let (c, flat) = if ore {
            (if j % 2 == 0 { rgb(138, 72, 46) } else { rgb(104, 88, 84) }, 1.0)
        } else {
            (mix(rgb(186, 112, 74), rgb(160, 92, 60), j as f32 * 0.3), 0.5)
        };
        s.blob(at + vec3(x, r * flat * 0.4, z), vec3(r, r * flat, r), k * 3.0 + j as f32 * 7.0, c);
    }
}

/// The workbench and furnace beside the workshop.
pub fn stations(s: &mut Shape, t: &Terrain) {
    s.sun = 1.0;
    let (plank, post) = (rgb(158, 118, 76), rgb(92, 66, 44));
    let [x, z] = Station::Workbench.at();
    let m = Mat4::from_translation(vec3(x, t.height(x, z), z)) * Mat4::from_rotation_y(0.2);
    let at = |x: f32, y: f32, z: f32| m * Mat4::from_translation(vec3(x, y, z));
    s.cuboid(at(0., 0.92, 0.), vec3(2.2, 0.1, 0.9), plank);
    for (lx, lz) in [(-0.95, -0.35), (0.95, -0.35), (-0.95, 0.35), (0.95, 0.35)] {
        s.cuboid(at(lx, 0.4, lz), vec3(0.12, 1.0, 0.12), post);
    }
    s.cuboid(at(-0.7, 1.08, 0.1), vec3(0.3, 0.24, 0.5), rgb(88, 92, 96));
    s.cuboid(at(0.35, 1.0, -0.1), vec3(0.9, 0.05, 0.16), rgb(150, 154, 158));
    let [x, z] = Station::Furnace.at();
    let m = Mat4::from_translation(vec3(x, t.height(x, z) - 0.1, z)) * Mat4::from_rotation_y(-0.3);
    let brick = rgb(150, 84, 62);
    s.cone(m, 1.05, 0.8, 1.5, 10, brick);
    s.cone(m * Mat4::from_translation(vec3(0., 1.5, 0.)), 0.8, 0.3, 0.6, 10, mix(brick, post, 0.3));
    s.cone(m * Mat4::from_translation(vec3(0., 2.0, 0.)), 0.3, 0.26, 1.1, 8, mix(brick, post, 0.5));
    s.cuboid(m * Mat4::from_translation(vec3(0.15, 0.55, 0.88)), vec3(0.7, 0.6, 0.25), rgb(40, 30, 28));
    s.glow = true;
    s.cuboid(m * Mat4::from_translation(vec3(0.15, 0.48, 0.98)), vec3(0.5, 0.36, 0.08), rgb(240, 120, 40));
    s.glow = false;
}

pub fn draw_tree(s: &mut Shape, t: &Source, k: f32) {
    let m = Mat4::from_translation(t.at.into()) * Mat4::from_rotation_y(k * 1.3);
    let shade = 0.86 + 0.28 * noise(k * 3.3, 1.7);
    let tint = |r: f32, g: f32, b: f32| Color::new(r * shade, g * shade, b * shade, 1.);
    if t.leafy {
        s.cone(m, t.height * 0.028, t.height * 0.016, t.height * 0.6, 6, rgb(98, 82, 64));
        let clumps = [
            [0., 0.70, 0., 1.0],
            [0.5, 0.55, 0.2, 0.68],
            [-0.45, 0.58, -0.3, 0.72],
            [0.05, 0.90, 0.1, 0.6],
        ];
        for (j, [x, y, z, w]) in clumps.into_iter().enumerate() {
            let c = m.transform_point3(vec3(x * t.width, y * t.height, z * t.width));
            let g = 1.0 + j as f32 * 0.05;
            s.blob(c, vec3(w, w * 0.85, w) * t.width, k + j as f32 * 5., tint(0.33 * g, 0.40 * g, 0.17));
        }
    } else {
        s.cone(m, t.height * 0.026, t.height * 0.01, t.height * 0.5, 6, rgb(84, 64, 48));
        for j in 0..5 {
            let f = j as f32 / 5.0;
            let up = Mat4::from_translation(vec3(0., t.height * (0.15 + 0.68 * f), 0.));
            let g = 0.9 + 0.1 * j as f32;
            s.cone(
                m * up * Mat4::from_rotation_y(j as f32 * 0.9),
                t.width * (1.0 - f * 0.78),
                0.,
                t.height * (0.30 - 0.03 * j as f32),
                9,
                tint(0.17 * g, 0.30 * g, 0.17 * g),
            );
        }
    }
}

/// Boulders along the stream and at the foot of the cliffs.
pub fn boulders(s: &mut Shape, t: &Terrain, sun_at: impl Fn(Vec3) -> f32) {
    let mut r = Rng(0xbeef1);
    for k in 0..130 {
        let z = r.range(8., 93.);
        let scattered = k % 3 == 0;
        let side = if r.f() > 0.5 { 1. } else { -1. };
        let x = if scattered { r.range(10., 86.) } else { valley::stream_x(z) + r.range(1.3, 3.6) * side };
        let foot = (37.0..42.0).contains(&z) || (64.0..68.0).contains(&z);
        let size = r.range(0.15, 0.5) * if foot { 1.9 } else { 1.0 };
        let (long, g) = (r.range(0.9, 1.4), r.range(0.85, 1.1));
        let [lx, lz] = valley::LEDGE;
        let work_site = (x - lx).abs() < 6.0 && (lz - 3.0..lz + 10.0).contains(&z);
        if work_site || (scattered && !foot) || t.normal(x, z)[1] < 0.75 {
            continue;
        }
        let p = vec3(x, t.height(x, z) + size * 0.15, z);
        s.sun = sun_at(p + Vec3::Y * size);
        let c = Color::new(0.50 * g, 0.47 * g, 0.42 * g, 1.);
        s.blob(p, vec3(size * long, size * 0.75, size), k as f32 * 1.7, c);
    }
}

/// A small timber workshop with a tin roof, waiting for power.
pub fn workshop(s: &mut Shape, t: &Terrain) {
    let [x, z] = valley::WORKSHOP;
    let m = Mat4::from_translation(vec3(x, t.height(x, z), z)) * Mat4::from_rotation_y(0.35);
    let at = |x: f32, y: f32, z: f32| m * Mat4::from_translation(vec3(x, y, z));
    let (plank, post, tin, dark) = (rgb(142, 104, 68), rgb(92, 66, 44), rgb(146, 80, 56), rgb(38, 34, 32));
    s.sun = 1.0;
    s.cuboid(at(0., -0.2, 0.), vec3(6.4, 0.9, 4.9), rgb(128, 122, 112));
    for k in 0..10 {
        // Board walls, each plank a touch different.
        let c = mix(plank, post, noise(k as f32 * 2.7, 5.) * 0.45);
        s.cuboid(at(0., 0.39 + k as f32 * 0.25, 0.), vec3(6.0 + (k % 2) as f32 * 0.05, 0.24, 4.5), c);
    }
    for (px, pz) in [(-3., -2.25), (3., -2.25), (-3., 2.25), (3., 2.25)] {
        s.cuboid(at(px, 1.5, pz), vec3(0.22, 2.6, 0.22), post);
    }
    // Door and windows.
    s.cuboid(at(-1.5, 1.2, 2.27), vec3(1.3, 2.0, 0.1), post);
    s.cuboid(at(1.3, 1.6, 2.27), vec3(1.5, 1.0, 0.08), post);
    s.cuboid(at(1.3, 1.6, 2.31), vec3(1.3, 0.8, 0.06), dark);
    s.cuboid(at(3.02, 1.6, 0.), vec3(0.08, 0.9, 1.6), dark);
    let g = |x: f32, y: f32, z: f32| m.transform_point3(vec3(x, y, z));
    for e in [-3.0, 3.0] {
        let (a, b, c) = (g(e, 2.75, -2.25), g(e, 2.75, 2.25), g(e, 4.1, 0.));
        if e > 0. {
            s.tri(b, a, c, plank);
        } else {
            s.tri(a, b, c, plank);
        }
    }
    for side in [-1.0f32, 1.0] {
        for k in 0..13 {
            let c = if k % 2 == 0 { tin } else { mix(tin, dark, 0.22) };
            let sheet = at(-3.138 + k as f32 * 0.523, 3.42, side * 1.32) * Mat4::from_rotation_x(side * 0.541);
            s.cuboid(sheet, vec3(0.52, 0.07, 3.1), c);
        }
    }
    s.cone(at(-2.0, 3.2, -0.8), 0.16, 0.16, 1.9, 8, dark);
    // An unlit lamp by the door.
    s.cone(at(4.6, -0.4, 3.0), 0.09, 0.07, 4.2, 7, post);
    s.cuboid(at(4.2, 3.6, 3.0), vec3(1.0, 0.08, 0.08), post);
    s.cone(at(3.8, 3.2, 3.0), 0.24, 0.08, 0.3, 8, dark);
    // Stacked logs and crates.
    for (k, (lx, ly)) in [(0., 0.), (0.42, 0.), (0.84, 0.), (0.21, 0.36), (0.63, 0.36)].into_iter().enumerate() {
        let log = at(-4.9 + lx, 0.15 + ly, -0.8) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
        s.cone(log, 0.2, 0.2, 2.0 + 0.1 * k as f32, 8, mix(post, plank, 0.3 + 0.1 * k as f32));
    }
    s.cuboid(at(2.2, 0.35, 3.3) * Mat4::from_rotation_y(0.3), Vec3::splat(0.8), plank);
    s.cuboid(at(3.1, 0.25, 3.6) * Mat4::from_rotation_y(-0.2), Vec3::splat(0.6), mix(plank, post, 0.4));
}

/// Hills beyond the playable valley, so the world doesn't end at the map's edge.
pub fn far_land(s: &mut Shape) {
    const STEP: f32 = 8.0;
    s.sun = 0.9;
    let height = |x: f32, z: f32| {
        let (cx, cz) = (x.clamp(0., SIZE), z.clamp(0., SIZE));
        let out = vec2(x - cx, z - cz).length();
        let hills = out * (0.18 + 0.42 * noise(x * 0.018 + 9., z * 0.018 + 2.));
        let way_out = smooth(50., 8., (x - 52.).abs()) * smooth(SIZE - 4., SIZE + 12., z);
        valley::height(cx, cz) - 0.25 * smooth(0., 4., out) + hills * (1.0 - 0.8 * way_out)
    };
    for jz in -20..32 {
        for jx in -20..32 {
            let (x, z) = (jx as f32 * STEP, jz as f32 * STEP);
            if (0. ..SIZE).contains(&x) && (0. ..SIZE).contains(&z) {
                continue;
            }
            let p = |dx: f32, dz: f32| {
                let (x, z) = (x + dx * STEP, z + dz * STEP);
                vec3(x, height(x, z), z)
            };
            let (a, b, c, d) = (p(0., 0.), p(1., 0.), p(0., 1.), p(1., 1.));
            for [u, v, w] in [[a, c, b], [b, c, d]] {
                let flat = (v - u).cross(w - u).normalize().y;
                let green = mix(rgb(56, 78, 44), rgb(96, 112, 56), noise(x * 0.05, z * 0.05));
                s.tri(u, v, w, mix(green, rgb(120, 114, 104), smooth(0.80, 0.6, flat)));
            }
        }
    }
}
