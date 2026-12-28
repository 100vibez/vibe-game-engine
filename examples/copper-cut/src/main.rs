//! Drive the copper two-seater: arrow keys or W A S D. C changes between the driver's
//! seat and the camera behind the car, R puts the car back on the road, Backspace takes
//! it to the start, P lets the driver that follows the right lane drive, H takes the speed
//! off the screen, and 1, 2 and 3 are the three fixed eyes of the design.

use copper_cut::{film, look};
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

fn main() {
    let levels = env_logger::Env::default().default_filter_or("error,copper_cut=info");
    env_logger::Builder::from_env(levels).init();
    let mut scene = SceneDocument::new("The Copper Cut");
    scene
        .spawn_camera()
        .position(0.0, 3.0, -8.0)
        .looking_at(Vec3::ZERO)
        .build();
    // The sun, the sky and the air of the morning.
    look::dress(&mut scene);
    // A film is smaller than the window of a person: its pictures are kept.
    let (width, height) = if film::is_asked() {
        (1280, 720)
    } else {
        (1600, 900)
    };
    let mut config = look::render_config();
    // For a film: another smoothing of edges than that of the look.
    match std::env::var("COPPER_FILM_SMOOTHING").as_deref() {
        Ok("fast") => config.smoothing = Smoothing::Fast(Default::default()),
        Ok("none") => config.smoothing = Smoothing::None,
        _ => {}
    }
    Game::new()
        .title("The Copper Cut: the first 420 m")
        .window_size(width, height)
        .scene_document(scene)
        .render_pipeline_config(config)
        .plugin(copper_cut::game::CopperCutPlugin)
        .plugin(copper_cut::sound::CarSoundPlugin)
        .plugin(copper_cut::proof::ProofPlugin)
        .run();
}
