//! Shared lighting. Vertex colour is the base colour; `normal.w` is baked sunlight (0 shade, 1 sun).

pub const VERT: &str = r#"#version 100
precision highp float;
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_pos;
varying vec4 v_col;
varying vec4 v_nrm;
varying vec2 v_uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    v_pos = position;
    v_col = color0 / 255.0;
    v_nrm = normal;
    v_uv = texcoord;
    gl_Position = Projection * Model * vec4(position, 1.0);
}"#;

const COMMON: &str = r#"#version 100
precision highp float;
varying vec3 v_pos;
varying vec4 v_col;
varying vec4 v_nrm;
varying vec2 v_uv;
uniform vec3 Eye;
uniform vec3 Sun;
uniform float Clock;

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
    return noise(p) * 0.5 + noise(p * 2.03 + 7.1) * 0.27 + noise(p * 4.1 + 3.7) * 0.15 + noise(p * 8.3) * 0.08;
}
vec3 sky(vec3 d) {
    float h = max(d.y, 0.0);
    vec3 c = mix(vec3(0.80, 0.84, 0.82), vec3(0.22, 0.43, 0.68), pow(h, 0.55));
    float s = max(dot(d, Sun), 0.0);
    return c + vec3(1.0, 0.72, 0.42) * (pow(s, 6.0) * 0.22 + pow(s, 64.0) * 0.35);
}
vec3 haze(vec3 c, vec3 p) {
    vec3 to = p - Eye;
    float f = 1.0 - exp(-length(to) * 0.0042);
    vec3 d = normalize(to);
    return mix(c, sky(normalize(vec3(d.x, max(d.y, 0.02), d.z))), f * 0.92);
}
vec3 finish(vec3 c) {
    c = c * (1.0 + c * 0.10) / (1.0 + c * 0.42);
    return pow(c * 1.22, vec3(0.94, 0.97, 1.0));
}
"#;

const LIT: &str = r#"
void main() {
    vec3 n = normalize(v_nrm.xyz);
    vec3 base = v_col.rgb;
    // uv.x marks ground, which gets surface grain; uv.y marks how rocky it is.
    if (v_uv.x > 0.5) {
        float g = fbm(v_pos.xz * 1.7);
        float fine = fbm(v_pos.xz * 9.0);
        base *= 0.78 + 0.30 * g + 0.18 * fine;
        float strata = fbm(vec2(v_pos.y * 2.6 + g * 1.3, (v_pos.x + v_pos.z) * 0.35));
        base = mix(base, base * (0.55 + 0.95 * strata), v_uv.y);
        n = normalize(n + v_uv.y * 0.5 * vec3(fine - 0.5, 0.0, strata - 0.5));
    }
    float sun = max(dot(n, Sun), 0.0) * v_nrm.w;
    vec3 light = vec3(1.32, 1.14, 0.90) * sun
               + mix(vec3(0.30, 0.29, 0.25), vec3(0.46, 0.54, 0.64), n.y * 0.5 + 0.5);
    // uv.x below zero marks something that shines by itself.
    if (v_uv.x < -0.5) light = vec3(1.1) + light * 0.5;
    gl_FragColor = vec4(finish(haze(base * light, v_pos)), 1.0);
}"#;

const SKY: &str = r#"
void main() {
    vec3 d = normalize(v_pos - Eye);
    vec3 c = sky(d);
    c += vec3(1.5, 1.2, 0.8) * smoothstep(0.9993, 0.9997, max(dot(d, Sun), 0.0));
    if (d.y > 0.02) {
        vec2 p = d.xz / (d.y + 0.18) * 1.5 + Clock * 0.004;
        float cover = smoothstep(0.50, 0.78, fbm(p));
        float shade = smoothstep(0.4, 0.8, fbm(p + Sun.xz * 0.25));
        vec3 cloud = mix(vec3(1.02, 0.98, 0.92), vec3(0.66, 0.71, 0.78), shade);
        c = mix(c, cloud, cover * 0.85 * smoothstep(0.02, 0.22, d.y));
    }
    gl_FragColor = vec4(finish(c), 1.0);
}"#;

/// uv is the water's velocity; colour is foam, depth (0..1 over 1.2 m), and whether the corner is wet.
const WATER: &str = r#"
float ripple(vec2 p, vec2 v) {
    // Two copies slide with the current and fade into each other, so the pattern never stretches.
    float a = fract(Clock * 0.5), b = fract(Clock * 0.5 + 0.5);
    return mix(fbm((p - v * a * 2.0) * 2.4), fbm((p - v * b * 2.0) * 2.4 + 5.2), abs(a * 2.0 - 1.0));
}
void main() {
    vec3 n0 = normalize(v_nrm.xyz);
    vec2 v = v_uv * min(1.0, 2.5 / max(length(v_uv), 0.01));
    // On falls the pattern runs down the face instead of across the ground.
    float steep = 1.0 - smoothstep(0.45, 0.85, n0.y);
    vec2 p = mix(v_pos.xz, vec2(v_pos.x * 2.2 + v_pos.z * 0.3, v_pos.y * 0.45), steep);
    vec2 flow = mix(v, vec2(0.0, -3.0), steep);
    float r = ripple(p, flow);
    float rx = ripple(p + vec2(0.12, 0.0), flow) - r;
    float rz = ripple(p + vec2(0.0, 0.12), flow) - r;
    vec3 n = normalize(n0 + vec3(-rx, 0.0, -rz) * 1.6);
    vec3 view = normalize(Eye - v_pos);
    float fres = 0.04 + 0.75 * pow(1.0 - max(dot(n, view), 0.0), 4.0);
    vec3 refl = reflect(-view, n);
    vec3 c = mix(vec3(0.20, 0.34, 0.30), vec3(0.04, 0.17, 0.20), clamp(v_col.g * 1.6, 0.0, 1.0));
    c *= 0.55 + 0.6 * v_nrm.w;
    c = mix(c, sky(normalize(vec3(refl.x, abs(refl.y), refl.z))), fres);
    c += vec3(1.5, 1.25, 0.95) * pow(max(dot(refl, Sun), 0.0), 90.0) * v_nrm.w;
    float foam = clamp(v_col.r * 1.5 - 0.35 + (r - 0.5) * 1.8, 0.0, 1.0) * smoothstep(0.02, 0.25, v_col.r);
    foam = max(foam, steep * smoothstep(0.25, 0.6, r + 0.15));
    c = mix(c, vec3(0.90, 0.95, 0.96) * (0.62 + 0.5 * v_nrm.w), foam * 0.92);
    float a = max(clamp(0.42 + v_col.g * 1.5 + fres, 0.0, 0.93), foam) * smoothstep(0.0, 0.5, v_col.b);
    gl_FragColor = vec4(finish(haze(c, v_pos)), a);
}"#;

pub fn lit() -> String {
    [COMMON, LIT].concat()
}

pub fn sky() -> String {
    [COMMON, SKY].concat()
}

pub fn water() -> String {
    [COMMON, WATER].concat()
}
