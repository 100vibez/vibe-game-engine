//! Drive the grey kart: arrow keys or W A S D, Space to drift, R to go back to the start.
//! P lets the driver that follows the middle of the track drive, and O lets it drift in two
//! bends.

use vibe_engine::prelude::*;
use vibe_engine::renderer::{QualityTier, SunShadows};

fn main() {
    // What this program says is shown without a setting: which kit the kart is, or why it
    // is the grey box. `RUST_LOG` changes it as usual.
    let levels = env_logger::Env::default().default_filter_or("error,kart_track=info");
    env_logger::Builder::from_env(levels).init();
    let mut scene = SceneDocument::new("Kart track");
    scene
        .spawn_camera()
        .position(0.0, 3.0, 8.0)
        .looking_at(Vec3::ZERO)
        .build();
    let sun = DirectionalLight::new(
        Vec3::new(-0.4, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.98, 0.95),
    )
    .with_intensity(2.0)
    .with_shadows(true);
    scene
        .spawn("Sun")
        .position(0.0, 50.0, 0.0)
        .component("DirectionalLight", &sun)
        .build();
    // A film is smaller than the window of a person: its pictures are kept.
    let (width, height) = if kart_track::film::is_asked() {
        (1280, 720)
    } else {
        (1600, 900)
    };
    // The sun throws shadows: without them the kart seems to float over the road.
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::Medium),
        ..Default::default()
    };
    Game::new()
        .title("Kart track: a grey kart on the main lap")
        .window_size(width, height)
        .scene_document(scene)
        .render_pipeline_config(config)
        .plugin(kart_track::game::KartTrackPlugin)
        .run();
}
