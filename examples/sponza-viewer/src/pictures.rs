//! Draws the view of each camera of the file, to put it next to the picture that comes with
//! the scene (REQ-RND-016, criterion 5).

use std::path::Path;

use sponza_viewer::{View, CAMERAS};
use vibe_engine::prelude::{Camera, Transform};
use vibe_engine::render::HeadlessRenderer;

/// The size of the pictures of the scene.
const SIZE: (u32, u32) = (1920, 1080);
/// Frames until the indirect light and the exposure do not change any more.
const SETTLE_FRAMES: u32 = 450;

/// Draws the six views into a folder, under the names of the pictures of the scene.
pub fn write(folder: &str, model: &str) -> Result<(), String> {
    let folder = Path::new(folder);
    std::fs::create_dir_all(folder).map_err(|err| format!("{}: {err}", folder.display()))?;
    let scene = crate::scene(model);
    let mut renderer = HeadlessRenderer::new(scene, sponza_viewer::config(), SIZE.0, SIZE.1)?;
    for view in CAMERAS {
        look_from(&mut renderer, &view)?;
        renderer.run(SETTLE_FRAMES)?;
        let path = folder.join(view.picture);
        let picture = renderer.render(1)?;
        picture
            .save(&path)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        println!("{} {}", view.name, path.display());
    }
    Ok(())
}

fn look_from(renderer: &mut HeadlessRenderer, view: &View) -> Result<(), String> {
    let world = renderer.world_mut();
    let mut cameras = world.query::<(&mut Transform, &mut Camera)>();
    let (mut transform, mut camera) = cameras
        .iter_mut(world)
        .next()
        .ok_or("the scene has no camera")?;
    view.apply(&mut transform, &mut camera);
    Ok(())
}
