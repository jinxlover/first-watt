//! The demo's world rules, with no drawing code, so they can be tested without a browser.
pub mod digger;
pub mod machine;
pub mod player;
pub mod stock;
pub mod terrain;
pub mod valley;
pub mod water;
pub mod world;

/// Cells along each side of the square map.
pub const N: usize = 192;
/// Cell size in metres.
pub const CELL: f32 = 0.5;
/// Map side in metres.
pub const SIZE: f32 = N as f32 * CELL;
pub const G: f32 = 9.81;

pub fn idx(ix: usize, iz: usize) -> usize {
    iz * N + ix
}
