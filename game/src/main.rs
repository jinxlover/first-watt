mod page;
mod parts;
mod play;
mod props;
mod scene;
mod shaders;
mod shape;

use macroquad::prelude::*;
use play::{Keys, Play};
use sim::player::Player;

/// Longest slice of time one frame may simulate, so a hidden tab doesn't jump ahead.
const MAX_FRAME: f32 = 0.1;

fn conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: macroquad::miniquad::conf::Conf {
            window_title: "First Watt".into(),
            window_width: 1280,
            window_height: 720,
            sample_count: 4,
            ..Default::default()
        },
        draw_call_vertex_capacity: 12000,
        draw_call_index_capacity: 60000,
        ..Default::default()
    }
}

/// How loud running water is from here, 0 to 1.
fn water_noise(play: &Play, eye: Vec3) -> f32 {
    let mut loud: f32 = 0.0;
    for k in 0..24 {
        let z = 8.0 + k as f32 * 3.6;
        let x = sim::valley::stream_x(z);
        let y = play.world.ground.height(x, z);
        let fall = if (33.0..42.0).contains(&z) { 3.0 } else { 0.8 };
        loud += fall / (1.0 + eye.distance_squared(vec3(x, y, z)) * 0.03);
    }
    (loud * 0.35).min(1.0)
}

#[macroquad::main(conf)]
async fn main() {
    let mut play = Play::new();
    let mut scene = scene::Scene::new(&play.world.ground, &play.world.sources);
    let mut clock = 0.0;
    let mut shown = String::new();
    // The click that takes the mouse back must not also dig or build.
    let mut hands_off = true;
    page::ready();

    loop {
        let dt = get_frame_time().clamp(0.001, MAX_FRAME);
        clock += dt;
        let playing = page::mouse_locked();
        let (turn, tilt) = page::mouse_moved();
        if playing {
            play.player.look(turn * 0.0025, tilt * 0.0025);
        }
        if let Some([x, z, yaw, pitch]) = page::test_move() {
            play.player = Player::at(&play.world.ground, x, z, yaw);
            play.player.pitch = pitch;
            if play.driving {
                play.world.digger.pos = play.player.pos;
            }
            page::tell(&play.places());
        }
        if let Some([x, up, z]) = page::test_aim() {
            // Heights over 1000 are measured from zero, not from the ground.
            let y = if up >= 1000.0 { up - 1000.0 } else { play.world.ground.height(x, z) + up };
            let d = (vec3(x, y, z) - play.eye()).normalize();
            play.player.yaw = d.x.atan2(-d.z);
            play.player.pitch = d.y.asin();
            page::tell(&play.places());
        }
        // Water and machines keep going while the mouse is free.
        let mut keys = if playing { Keys::read() } else { Keys::default() };
        hands_off = !playing || (hands_off && (keys.left || keys.right));
        if hands_off {
            (keys.left, keys.left_hit, keys.right, keys.right_hit) = (false, false, false, false);
        }
        play.update(&keys, dt, &mut scene);
        scene.update_water(&play.world.ground, &play.world.water);

        let (mut eye, mut look) = (play.eye(), play.look());
        let view = page::fixed_view();
        if let Some([x, y, z, yaw, pitch]) = view {
            eye = vec3(x, y, z);
            look = vec3(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
        }
        page::sound("water", water_noise(&play, eye));
        page::sound("hum", (play.world.supplied / 10_000.0).min(1.0));

        clear_background(BLACK);
        set_camera(&Camera3D {
            position: eye,
            target: eye + look,
            up: Vec3::Y,
            fovy: 62f32.to_radians(),
            z_near: 0.1,
            z_far: 600.0,
            ..Default::default()
        });
        scene.draw(eye, look, clock, &play.draw(clock).finish());
        set_default_camera();

        let hud = play.hud(playing || view.is_some());
        if hud != shown {
            page::hud(&hud);
            shown = hud;
        }
        next_frame().await
    }
}
