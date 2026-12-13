//! Draws the sky, the ground, the water and everything standing on it.
use crate::{
    props::{self, mix, rgb},
    shaders,
    shape::{vert, Shape},
};
use macroquad::{
    miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams},
    models::{Mesh, Vertex},
    prelude::*,
};
use sim::{
    idx,
    stock::{yard, Raw, Rng, Source},
    terrain::Terrain,
    valley::{self, noise, smooth},
    water::Water,
    CELL, N, SIZE,
};

/// Ground is drawn in squares this many cells across, so a dig only rebuilds what it touched.
const CHUNK: usize = 32;
const CHUNKS: usize = N / CHUNK;
/// Thinner water than this isn't drawn.
const FILM: f32 = 0.004;

fn sun_dir() -> Vec3 {
    vec3(-0.62, 0.60, 0.52).normalize()
}

struct Chunk {
    middle: Vec2,
    ground: Mesh,
    grass: Vec<Mesh>,
}

pub struct Scene {
    lit: Material,
    sky: Material,
    water: Material,
    original: Vec<f32>,
    /// Rounded shapes that cast shade, as centre and half-size.
    shade: Vec<[Vec3; 2]>,
    chunks: Vec<Chunk>,
    fixed: Vec<Mesh>,
    /// Trees, ore and clay, rebuilt when one is used up.
    plants: Vec<Mesh>,
    sun_on: Vec<f32>,
    water_mesh: Vec<Mesh>,
}

fn material(frag: &str, blend: bool, depth: bool) -> Material {
    let over = BlendState::new(
        Equation::Add,
        BlendFactor::Value(BlendValue::SourceAlpha),
        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
    );
    load_material(
        ShaderSource::Glsl { vertex: shaders::VERT, fragment: frag },
        MaterialParams {
            pipeline_params: PipelineParams {
                // miniquad only tests depth when writing it, so water writes depth too.
                depth_write: depth,
                depth_test: if depth { Comparison::LessOrEqual } else { Comparison::Always },
                color_blend: blend.then_some(over),
                ..Default::default()
            },
            uniforms: vec![
                UniformDesc::new("Eye", UniformType::Float3),
                UniformDesc::new("Sun", UniformType::Float3),
                UniformDesc::new("Clock", UniformType::Float1),
            ],
            textures: vec![],
        },
    )
    .expect("shader should compile")
}

impl Scene {
    pub fn new(t: &Terrain, sources: &[Source]) -> Self {
        let mut s = Scene {
            lit: material(&shaders::lit(), false, true),
            sky: material(&shaders::sky(), false, false),
            water: material(&shaders::water(), true, true),
            original: t.h.clone(),
            shade: shade(t, sources),
            chunks: Vec::new(),
            fixed: Vec::new(),
            plants: Vec::new(),
            sun_on: vec![1.0; N * N],
            water_mesh: Vec::new(),
        };
        s.light(t, [0, N - 1], [0, N - 1]);
        s.chunks = (0..CHUNKS * CHUNKS).map(|k| s.chunk(t, k % CHUNKS, k / CHUNKS)).collect();

        s.plants = s.build_plants(t, sources);
        let mut solid = Shape::new();
        props::boulders(&mut solid, t, |p| s.sun_at(t, p));
        props::workshop(&mut solid, t);
        props::stations(&mut solid, t);
        props::far_land(&mut solid);
        s.fixed = solid.finish();
        s
    }

    /// Rebuilds the ground after it changed within `radius` of a point.
    pub fn ground_changed(&mut self, t: &Terrain, x: f32, z: f32, radius: f32) {
        let cell = |v: f32| (v / CELL).clamp(0., (N - 1) as f32) as usize;
        let (xs, zs) = ([cell(x - radius), cell(x + radius)], [cell(z - radius), cell(z + radius)]);
        self.light(t, xs, zs);
        let chunk = |c: usize| (c / CHUNK).min(CHUNKS - 1);
        for cz in chunk(zs[0].saturating_sub(1))..=chunk(zs[1]) {
            for cx in chunk(xs[0].saturating_sub(1))..=chunk(xs[1]) {
                self.chunks[cz * CHUNKS + cx] = self.chunk(t, cx, cz);
            }
        }
    }

    fn build_plants(&self, t: &Terrain, sources: &[Source]) -> Vec<Mesh> {
        let mut s = Shape::new();
        for (k, p) in sources.iter().enumerate().filter(|(_, p)| p.left > 0) {
            s.sun = self.sun_at(t, Vec3::from(p.at) + Vec3::Y * p.height * 1.02).max(0.25);
            if p.kind == Raw::Wood {
                props::draw_tree(&mut s, p, k as f32);
            } else {
                props::deposit(&mut s, p, k as f32);
            }
        }
        s.finish()
    }

    /// Redraws after a tree, ore outcrop or clay bank is used up.
    pub fn source_gone(&mut self, t: &Terrain, sources: &[Source], x: f32, z: f32) {
        self.shade = shade(t, sources);
        self.plants = self.build_plants(t, sources);
        // Its shadow fell away from the sun.
        self.ground_changed(t, x + 4.0, z - 3.5, 7.0);
    }

    /// How much sun reaches a point, 0 to 1.
    fn sun_at(&self, t: &Terrain, p: Vec3) -> f32 {
        let s = sun_dir();
        let mut open: f32 = 1.0;
        let mut d = 0.8;
        while d < 34.0 {
            let q = p + s * d;
            if !(0. ..SIZE).contains(&q.x) || !(0. ..SIZE).contains(&q.z) {
                break;
            }
            open = open.min(((q.y - t.height(q.x, q.z)) / (d * 0.07) + 0.6).clamp(0., 1.));
            if open <= 0.0 {
                return 0.0;
            }
            d += 0.5 + d * 0.06;
        }
        for [mid, half] in &self.shade {
            let along = (*mid - p).dot(s);
            if (0.5..40.0).contains(&along) {
                let gap = (p + s * along - *mid) / *half;
                open = open.min(0.12 + smooth(0.55, 1.15, gap.length()) * 0.88);
            }
        }
        open
    }

    fn light(&mut self, t: &Terrain, xs: [usize; 2], zs: [usize; 2]) {
        for iz in zs[0]..=zs[1] {
            for ix in xs[0]..=xs[1] {
                let i = idx(ix, iz);
                self.sun_on[i] = self.sun_at(t, vec3(ix as f32 * CELL, t.h[i] + 0.05, iz as f32 * CELL));
            }
        }
    }

    /// Ground colour, and how rocky it is.
    fn ground_colour(&self, t: &Terrain, i: usize, x: f32, z: f32, ny: f32) -> (Color, f32) {
        let patch = noise(x * 0.16 + 4.0, z * 0.16);
        let moved = smooth(0.03, 0.15, (t.h[i] - self.original[i]).abs());
        let rocky = smooth(0.80, 0.62, ny) * (1.0 - moved);
        let mut c = mix(rgb(74, 98, 48), rgb(116, 122, 66), patch);
        c = mix(c, rgb(126, 116, 102), rocky);
        if z > 5.0 {
            let d = (x - valley::stream_x(z)).abs();
            c = mix(c, rgb(112, 106, 90), (1.0 - smooth(1.2, 2.8, d + patch)) * 0.9);
        }
        c = mix(c, rgb(122, 98, 68), (1.0 - smooth(4.5, 7.5, yard(x, z) + patch * 2.5)) * 0.85);
        (mix(c, rgb(112, 78, 50), moved), rocky)
    }

    fn chunk(&self, t: &Terrain, cx: usize, cz: usize) -> Chunk {
        let (x0, z0) = (cx * CHUNK, cz * CHUNK);
        let (nx, nz) = ((CHUNK + 1).min(N - x0), (CHUNK + 1).min(N - z0));
        let mut vertices = Vec::with_capacity(nx * nz);
        let mut indices = Vec::with_capacity(nx * nz * 6);
        for jz in 0..nz {
            for jx in 0..nx {
                let i = idx(x0 + jx, z0 + jz);
                let (x, z) = ((x0 + jx) as f32 * CELL, (z0 + jz) as f32 * CELL);
                let n = Vec3::from(t.normal(x, z));
                let (c, rocky) = self.ground_colour(t, i, x, z, n.y);
                vertices.push(vert(vec3(x, t.h[i], z), n, self.sun_on[i], vec2(1., rocky), c));
                if jx + 1 < nx && jz + 1 < nz {
                    let (k, w) = ((jz * nx + jx) as u16, nx as u16);
                    indices.extend([k, k + w, k + 1, k + 1, k + w, k + w + 1]);
                }
            }
        }
        Chunk {
            middle: vec2(x0 as f32 + 16., z0 as f32 + 16.) * CELL,
            ground: Mesh { vertices, indices, texture: None },
            grass: self.grass(t, x0, z0).finish(),
        }
    }

    fn grass(&self, t: &Terrain, x0: usize, z0: usize) -> Shape {
        let mut s = Shape::new();
        let mut r = Rng(0x9e37 + (z0 * 31 + x0) as u32 * 7919);
        for _ in 0..650 {
            let x = (x0 as f32 + r.f() * CHUNK as f32) * CELL;
            let z = (z0 as f32 + r.f() * CHUNK as f32) * CELL;
            let (turn, size, kind) = (r.range(0., 3.1), r.range(0.22, 0.5), r.f());
            let i = idx(((x / CELL) as usize).min(N - 1), ((z / CELL) as usize).min(N - 1));
            let by_stream = (x - valley::stream_x(z)).abs() < 2.4 && z > 5.0;
            let dug = (t.h[i] - self.original[i]).abs() > 0.03;
            if t.normal(x, z)[1] < 0.82 || by_stream || dug || yard(x, z) < 6.0 {
                continue;
            }
            s.sun = self.sun_on[i];
            let p = vec3(x, t.height(x, z) - 0.03, z);
            let patch = noise(x * 0.16 + 4.0, z * 0.16);
            let c = mix(rgb(80, 108, 50), rgb(142, 142, 82), patch + (kind - 0.5) * 0.4);
            for b in 0..4 {
                let a = turn + b as f32 * 1.7;
                let side = vec3(a.cos(), 0., a.sin()) * 0.035;
                let lean = vec3(a.sin(), 0., -a.cos()) * size * 0.45;
                let root = p + lean * 0.25;
                let tip = p + lean + Vec3::Y * size * (0.8 + 0.1 * b as f32);
                s.tri_n(root - side, root + side, tip, Vec3::Y, c);
            }
            if kind > 0.955 {
                let petal = if kind > 0.98 { rgb(238, 232, 214) } else { rgb(214, 170, 52) };
                s.cone(Mat4::from_translation(p + Vec3::Y * (size - 0.03)), 0.02, 0.07, 0.07, 5, petal);
            }
        }
        s
    }

    /// Rebuilds the water surface from the simulation.
    pub fn update_water(&mut self, t: &Terrain, w: &Water) {
        self.water_mesh.clear();
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u16> = Vec::new();
        let mut slot = vec![u16::MAX; N * N];
        for iz in 0..N - 1 {
            for ix in 0..N - 1 {
                let i = idx(ix, iz);
                let corners = [i, i + 1, i + N, i + N + 1];
                if corners.iter().all(|&c| w.d[c] < FILM) {
                    continue;
                }
                if vertices.len() + 4 > 9000 {
                    self.water_mesh.push(Mesh {
                        vertices: std::mem::take(&mut vertices),
                        indices: std::mem::take(&mut indices),
                        texture: None,
                    });
                    slot.fill(u16::MAX);
                }
                let k = corners.map(|c| {
                    if slot[c] == u16::MAX {
                        slot[c] = vertices.len() as u16;
                        vertices.push(self.water_vertex(t, w, c));
                    }
                    slot[c]
                });
                indices.extend([k[0], k[2], k[1], k[1], k[2], k[3]]);
            }
        }
        if !vertices.is_empty() {
            self.water_mesh.push(Mesh { vertices, indices, texture: None });
        }
    }

    fn water_vertex(&self, t: &Terrain, w: &Water, i: usize) -> Vertex {
        let (ix, iz) = (i % N, i / N);
        let level = |ix: usize, iz: usize| {
            let j = idx(ix.min(N - 1), iz.min(N - 1));
            (t.h[j] + w.d[j], w.d[j])
        };
        let around =
            [(ix.saturating_sub(1), iz), (ix + 1, iz), (ix, iz.saturating_sub(1)), (ix, iz + 1)].map(|(a, b)| level(a, b));
        let d = w.d[i];
        let y = if d >= FILM {
            t.h[i] + d + 0.035
        } else {
            // A dry corner: carry the neighbouring water level into the bank.
            let (mut sum, mut wet) = (0.0, 0.0);
            for b in iz.saturating_sub(1)..=iz + 1 {
                for a in ix.saturating_sub(1)..=ix + 1 {
                    let (y, d) = level(a, b);
                    if d >= FILM {
                        sum += y;
                        wet += 1.0;
                    }
                }
            }
            (sum / f32::max(wet, 1.0)).min(t.h[i] - 0.03)
        };
        let n = vec3(around[0].0 - around[1].0, 2.0 * CELL, around[2].0 - around[3].0).normalize();
        let q = w.velocity_flux(i);
        let speed = vec2(q[0], q[1]) / d.max(0.03);
        let foam = smooth(0.9, 2.6, speed.length()).max(1.0 - smooth(0.55, 0.9, n.y));
        let c = Color::new(foam, (d / 1.2).min(1.), if d < FILM { 0. } else { 1. }, 1.);
        // Held clear of steep rock, where water and ground would otherwise flicker through each other.
        let (x, z) = (ix as f32 * CELL, iz as f32 * CELL);
        let out = Vec3::from(t.normal(x, z)) * 0.14 * (1.0 - smooth(0.6, 0.95, n.y));
        vert(vec3(x, y, z) + out, n, self.sun_on[i], speed, c)
    }

    pub fn draw(&self, eye: Vec3, look: Vec3, clock: f32, built: &[Mesh]) {
        for m in [&self.sky, &self.lit, &self.water] {
            m.set_uniform("Eye", eye);
            m.set_uniform("Sun", sun_dir());
            m.set_uniform("Clock", clock);
        }
        gl_use_material(&self.sky);
        draw_cube(eye, Vec3::splat(20.), None, WHITE);
        gl_use_material(&self.lit);
        let ahead = vec2(look.x, look.z).normalize_or_zero();
        for c in &self.chunks {
            let to = c.middle - vec2(eye.x, eye.z);
            if to.dot(ahead) < -14.0 {
                continue;
            }
            draw_mesh(&c.ground);
            if to.length() < 42.0 {
                c.grass.iter().for_each(draw_mesh);
            }
        }
        self.fixed.iter().chain(&self.plants).chain(built).for_each(draw_mesh);
        gl_use_material(&self.water);
        for m in &self.water_mesh {
            draw_mesh(m);
        }
        gl_use_default_material();
    }
}

fn shade(t: &Terrain, sources: &[Source]) -> Vec<[Vec3; 2]> {
    let trees = sources.iter().filter(|s| s.kind == Raw::Wood && s.left > 0);
    trees.map(props::tree_shade).chain([props::workshop_shade(t)]).collect()
}
