//! The shape of the one valley: a plateau, a 13 m fall, a terrace, a 4.5 m step, and a lower meadow.
//! The stream itself leaves the terrace down long rapids, so no one spot there has much drop.

/// Where the stream rises.
pub const SPRING: [f32; 2] = [46.0, 7.0];
/// Spring output in m3/s.
pub const SPRING_FLOW: f32 = 0.20;
/// The plateau edge beside the main fall.
pub const CLIFF_TOP: [f32; 2] = [46.0, 33.0];
/// The terrace edge nearest the workshop, dry until the player digs to it.
pub const LEDGE: [f32; 2] = [49.0, 61.0];
pub const WORKSHOP: [f32; 2] = [26.0, 76.0];

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn hash(x: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (z as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth value noise in 0..1.
pub fn noise(x: f32, z: f32) -> f32 {
    let (fx, fz) = (x.floor(), z.floor());
    let (ix, iz) = (fx as i32, fz as i32);
    let (tx, tz) = (smooth(0.0, 1.0, x - fx), smooth(0.0, 1.0, z - fz));
    let a = lerp(hash(ix, iz), hash(ix + 1, iz), tx);
    let b = lerp(hash(ix, iz + 1), hash(ix + 1, iz + 1), tx);
    lerp(a, b, tz)
}

/// The x position of the stream's centre at a given z.
pub fn stream_x(z: f32) -> f32 {
    if z < 34.0 {
        46.0 + 3.0 * ((z - 7.0) * 0.23).sin() * smooth(7.0, 12.0, z) * (1.0 - smooth(27.0, 33.0, z))
    } else if z < 62.0 {
        lerp(46.0, 64.0, smooth(36.0, 60.0, z))
    } else {
        64.0 - 7.0 * smooth(64.0, 92.0, z)
    }
}

/// Ground height before any digging.
pub fn height(x: f32, z: f32) -> f32 {
    // The cliff line wanders so it doesn't read as a ruler edge, but stays put near the stream.
    let wander = (noise(x * 0.11, 3.7) - 0.5) * 7.0 * smooth(4.0, 14.0, (x - 46.0).abs());
    let wander2 = (noise(x * 0.13, 9.1) - 0.5) * 4.0 * smooth(6.0, 16.0, (x - 64.0).abs().min((x - 49.0).abs()));
    let upper = 20.0 - 0.03 * z;
    let middle = 6.6 - 0.02 * (z - 34.0);
    let lower = 1.5 - 0.03 * (z - 62.0);
    let c1 = smooth(34.0 + wander, 37.0 + wander, z);
    let rapids = 1.0 - smooth(4.0, 9.0, (x - 63.0).abs());
    let c2 = smooth(62.0 + wander2 - 8.0 * rapids, 63.8 + wander2 + 12.0 * rapids, z);
    let mut h = lerp(lerp(upper, middle, c1), lower, c2);

    // A walkable way up the right-hand side.
    let ramp = if z > 62.0 {
        lerp(6.1, 0.9, (z - 62.0) / 22.0)
    } else if z > 52.0 {
        6.1
    } else {
        lerp(19.3, 6.1, (z - 24.0) / 28.0)
    };
    let on_ramp = smooth(74.0, 79.0, x) * smooth(18.0, 24.0, z);
    h = lerp(h, ramp, on_ramp);

    // Rolling ground, kept gentle so water goes where the slope says.
    h += (noise(x * 0.09, z * 0.09) - 0.5) * 0.7 + (noise(x * 0.4, z * 0.4) - 0.5) * 0.12;

    // Hills around the rim; the far end stays open where the stream leaves.
    let edge = smooth(11.0, 0.0, x).max(smooth(86.0, 96.0, x)).max(smooth(5.0, 0.0, z));
    h += edge * (6.0 + 5.0 * noise(x * 0.14, z * 0.14));

    // The stream bed, with a pool under the main fall.
    let d = (x - stream_x(z)).abs();
    let bed = 1.0 - smooth(0.7, 2.4, d);
    h -= 0.7 * bed * smooth(4.0, 7.0, z);
    let p = ((x - 46.0).powi(2) + (z - 40.0).powi(2)).sqrt();
    h -= 0.9 * (1.0 - smooth(1.0, 4.0, p));
    h
}
