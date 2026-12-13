//! Builds low-poly meshes out of simple solids.
use macroquad::{
    models::{Mesh, Vertex},
    prelude::*,
};
use std::f32::consts::{PI, TAU};

const FULL: usize = 9000;

#[derive(Default)]
pub struct Shape {
    done: Vec<Mesh>,
    v: Vec<Vertex>,
    i: Vec<u16>,
    /// Baked sunlight given to whatever is added next.
    pub sun: f32,
    /// Whatever is added next shines by itself.
    pub glow: bool,
}

pub fn vert(p: Vec3, n: Vec3, sun: f32, uv: Vec2, c: Color) -> Vertex {
    Vertex { position: p, uv, color: c.into(), normal: n.extend(sun) }
}

impl Shape {
    pub fn new() -> Self {
        Shape { sun: 1.0, ..Default::default() }
    }

    /// A triangle, anticlockwise seen from outside.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color) {
        self.tri_n(a, b, c, (b - a).cross(c - a).normalize_or_zero(), col);
    }

    pub fn tri_n(&mut self, a: Vec3, b: Vec3, c: Vec3, n: Vec3, col: Color) {
        if self.v.len() + 3 > FULL {
            self.flush();
        }
        let k = self.v.len() as u16;
        let uv = if self.glow { vec2(-1., 0.) } else { Vec2::ZERO };
        for p in [a, b, c] {
            self.v.push(vert(p, n, self.sun, uv, col));
        }
        self.i.extend([k, k + 1, k + 2]);
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Color) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }

    pub fn cuboid(&mut self, m: Mat4, size: Vec3, col: Color) {
        let h = size * 0.5;
        let p = |x: f32, y: f32, z: f32| m.transform_point3(vec3(x * h.x, y * h.y, z * h.z));
        for [a, b, c, d] in [
            [p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)],
            [p(1., -1., -1.), p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.)],
            [p(1., -1., 1.), p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.)],
            [p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)],
            [p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), p(-1., 1., -1.)],
            [p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)],
        ] {
            self.quad(a, b, c, d, col);
        }
    }

    /// A tapered tube along local y, from y=0 to y=height.
    pub fn cone(&mut self, m: Mat4, r0: f32, r1: f32, height: f32, sides: u32, col: Color) {
        let ring = |k: u32, r: f32, y: f32| {
            let a = k as f32 / sides as f32 * TAU;
            m.transform_point3(vec3(a.cos() * r, y, a.sin() * r))
        };
        let (lo, hi) = (m.transform_point3(Vec3::ZERO), m.transform_point3(vec3(0., height, 0.)));
        for k in 0..sides {
            let (a, b) = (ring(k, r0, 0.), ring(k + 1, r0, 0.));
            let (c, d) = (ring(k + 1, r1, height), ring(k, r1, height));
            self.tri(a, b, lo, col);
            self.tri(a, d, b, col);
            if r1 > 0.001 {
                self.tri(b, d, c, col);
                self.tri(d, hi, c, col);
            }
        }
    }

    /// A lumpy rounded blob: foliage, boulders.
    pub fn blob(&mut self, c: Vec3, r: Vec3, seed: f32, col: Color) {
        const RINGS: usize = 6;
        const SIDES: usize = 10;
        let p = |i: usize, j: usize| {
            let j = j % SIDES;
            let t = i as f32 / RINGS as f32 * PI;
            let a = j as f32 / SIDES as f32 * TAU + i as f32 * 0.35;
            let lump = if i == 0 || i == RINGS {
                1.0
            } else {
                0.84 + 0.34 * sim::valley::noise(seed + i as f32 * 3.1, seed + j as f32 * 2.3)
            };
            c + vec3(t.sin() * a.cos(), t.cos(), t.sin() * a.sin()) * r * lump
        };
        for i in 0..RINGS {
            for j in 0..SIDES {
                let (a, b, d, e) = (p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j));
                if i > 0 {
                    self.tri(a, b, d, col);
                }
                if i < RINGS - 1 {
                    self.tri(a, d, e, col);
                }
            }
        }
    }

    fn flush(&mut self) {
        if !self.v.is_empty() {
            self.done.push(Mesh {
                vertices: std::mem::take(&mut self.v),
                indices: std::mem::take(&mut self.i),
                texture: None,
            });
        }
    }

    pub fn finish(mut self) -> Vec<Mesh> {
        self.flush();
        self.done
    }
}
