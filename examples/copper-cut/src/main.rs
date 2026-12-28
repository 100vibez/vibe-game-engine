//! Drive the copper two-seater: arrow keys or W A S D. C changes between the camera
//! behind the car and the driver's seat, R puts the car back on the road, Backspace takes
//! it to the start, and P lets the driver that follows the right lane drive.

use vibe_engine::prelude::*;
use vibe_engine::renderer::{QualityTier, SunShadows};

fn main() {
    let levels = env_logger::Env::default().default_filter_or("error,copper_cut=info");
    env_logger::Builder::from_env(levels).init();
    let mut scene = SceneDocument::new("The Copper Cut");
    scene
        .spawn_camera()
        .position(0.0, 3.0, -8.0)
        .looking_at(Vec3::ZERO)
        .build();
    // The sun of the build sheet: 16 degrees over the ground, 28 degrees to the left of
    // where the road leaves. The road leaves along +Z, and its left is +X.
    let (high, aside) = (16.0_f32.to_radians(), 28.0_f32.to_radians());
    let to_the_sun = Vec3::new(
        high.cos() * aside.sin(),
        high.sin(),
        high.cos() * aside.cos(),
    );
    let sun = DirectionalLight::new(-to_the_sun, Vec3::new(1.0, 0.95, 0.88))
        .with_intensity(2.4)
        .with_shadows(true);
    scene
        .spawn("Sun")
        .position(0.0, 80.0, 0.0)
        .component("DirectionalLight", &sun)
        .build();
    // A film is smaller than the window of a person: its pictures are kept.
    let (width, height) = if copper_cut::film::is_asked() {
        (1280, 720)
    } else {
        (1600, 900)
    };
    // The sun throws shadows: without them the car seems to float over the road.
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::Medium),
        ..Default::default()
    };
    Game::new()
        .title("The Copper Cut: the first 420 m")
        .window_size(width, height)
        .scene_document(scene)
        .render_pipeline_config(config)
        .plugin(copper_cut::game::CopperCutPlugin)
        .run();
}
