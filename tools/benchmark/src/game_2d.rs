//! The picture of a 2D game: the meadow of `examples/sprite-game`, without its title screen,
//! some frames after its start and without input.

use std::time::{Duration, Instant};

use image::RgbaImage;
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::{App, Clock};
use vibe_engine::ecs::World;
use vibe_engine::prelude::AssetQueue;
use vibe_engine::render::{HeadlessRenderer, ScreenSize};
use vibe_engine::renderer::{Camera, PixelArtView, Sprite, TextOnScreen};
use vibe_engine::scene::SceneDocument;
use vibe_engine::TileLayer;

/// Frames of 1/60 s that the game runs before the picture.
const FRAMES: u32 = 40;

/// Runs the game and draws what it then shows.
pub fn draw(size: (u32, u32)) -> Result<RgbaImage, String> {
    let mut app = started(size)?;
    let frame = Duration::from_secs(1) / 60;
    app.world_mut().resource_mut::<Clock>().set_frame(frame);
    for _ in 0..FRAMES {
        app.update();
    }

    let config = sprite_game::render_config();
    let nothing = SceneDocument::new("2D game");
    let mut renderer = HeadlessRenderer::new(nothing, config, size.0, size.1)?;
    let world = renderer.world_mut();
    world.insert_resource(AssetRoot::new(sprite_game::ASSETS));
    copy_shown(app.world_mut(), world);
    renderer.render(1)
}

/// The game with its files loaded, in the meadow. Its clock stands still, so that how long
/// loading takes is not part of the picture.
fn started((width, height): (u32, u32)) -> Result<App, String> {
    let mut app = sprite_game::game()
        .resource(sprite_game::mode::Mode::Playing)
        .resource(Clock::with_frames_of(Duration::ZERO))
        .resource(ScreenSize { width, height })
        .into_app();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle() {
            return Ok(app);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Err("the files of the 2D game did not finish loading".to_string())
}

/// Copies the camera, the layers of tile maps, the sprites and the texts from one world into
/// another, in the order of the first. The renderer without a window draws a world of its own and runs no systems.
fn copy_shown(from: &mut World, to: &mut World) {
    use vibe_engine::core::Transform;

    let mut cameras = from.query::<(&Transform, &Camera, &PixelArtView)>();
    for (place, camera, view) in cameras.iter(from) {
        to.spawn((*place, camera.clone(), *view));
    }
    let mut layers = from.query::<(&Transform, &TileLayer)>();
    for (place, layer) in layers.iter(from) {
        to.spawn((*place, layer.clone()));
    }
    let mut sprites = from.query::<(&Transform, &Sprite)>();
    for (place, sprite) in sprites.iter(from) {
        to.spawn((*place, sprite.clone()));
    }
    let mut texts = from.query::<&TextOnScreen>();
    for text in texts.iter(from) {
        to.spawn(text.clone());
    }
}
