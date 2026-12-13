//! Calls into the web page around the game: mouse lock, on-screen text and sound.
#[cfg(target_arch = "wasm32")]
mod web {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn demo_mouse_locked() -> i32;
        fn demo_mouse_x() -> f32;
        fn demo_mouse_y() -> f32;
        fn demo_view(i: i32) -> f32;
        fn demo_go(i: i32) -> f32;
        fn demo_aim(i: i32) -> f32;
        fn demo_tell(text: *const u8, len: usize);
        fn demo_ready();
        fn demo_hud(text: *const u8, len: usize);
        fn demo_sound(name: *const u8, len: usize, level: f32);
    }

    pub fn mouse_locked() -> bool {
        unsafe { demo_mouse_locked() != 0 }
    }

    /// How far the mouse moved since the last call, in pixels.
    pub fn mouse_moved() -> (f32, f32) {
        unsafe { (demo_mouse_x(), demo_mouse_y()) }
    }

    /// A camera position given in the page address, for taking pictures.
    pub fn fixed_view() -> Option<[f32; 5]> {
        let v = [0, 1, 2, 3, 4].map(|i| unsafe { demo_view(i) });
        (!v[0].is_nan()).then_some(v)
    }

    /// Where an automatic test wants the player: x, z, yaw, pitch.
    pub fn test_move() -> Option<[f32; 4]> {
        let v = [0, 1, 2, 3].map(|i| unsafe { demo_go(i) });
        (!v[0].is_nan()).then_some(v)
    }

    /// What an automatic test wants the player to look at: x, height above ground, z.
    pub fn test_aim() -> Option<[f32; 3]> {
        let v = [0, 1, 2].map(|i| unsafe { demo_aim(i) });
        (!v[0].is_nan()).then_some(v)
    }

    /// Tells an automatic test where things are.
    pub fn tell(text: &str) {
        unsafe { demo_tell(text.as_ptr(), text.len()) }
    }

    pub fn ready() {
        unsafe { demo_ready() }
    }

    pub fn hud(text: &str) {
        unsafe { demo_hud(text.as_ptr(), text.len()) }
    }

    pub fn sound(name: &str, level: f32) {
        unsafe { demo_sound(name.as_ptr(), name.len(), level) }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod web {
    pub fn mouse_locked() -> bool {
        true
    }
    pub fn mouse_moved() -> (f32, f32) {
        (0.0, 0.0)
    }
    pub fn fixed_view() -> Option<[f32; 5]> {
        None
    }
    pub fn test_move() -> Option<[f32; 4]> {
        None
    }
    pub fn test_aim() -> Option<[f32; 3]> {
        None
    }
    pub fn tell(_: &str) {}
    pub fn ready() {}
    pub fn hud(_: &str) {}
    pub fn sound(_: &str, _: f32) {}
}

pub use web::*;
