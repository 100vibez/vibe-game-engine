//! A change of scene with the real renderer: what it says of the copies and the light ends the
//! wait for the first picture (REQ-SCENE-045, criterion 4). The game draws in the Viewport,
//! which needs no window. Without a GPU the test is skipped, unless `VIBE_REQUIRE_GPU` is set.

use std::time::{Duration, Instant};

use glam::Vec3;
use vibe_core::App;
use vibe_renderer::{IndirectLight, RenderConfig};

use super::play::Player;
use super::*;
use crate::game::SceneSource;
use crate::open_worlds::HeldScene;
use crate::render::{test_gpu, RenderConfigResource};
use crate::scene::{SceneBuilderExt, SceneDocument};
use crate::scenes::Scenes;

/// A camera that looks at a box with this name.
fn level(name: &str) -> SceneSource {
    let mut scene = SceneDocument::new(name);
    scene.spawn(name).mesh_cube().build();
    scene
        .spawn("Camera")
        .position_vec(Vec3::new(0.0, 2.0, 8.0))
        .looking_at(Vec3::ZERO)
        .camera_perspective(60.0)
        .build();
    SceneSource::Document(scene)
}

/// Runs a frame, and gives its picture back as the editor does.
fn frame(app: &mut App, player: &mut Player) {
    player.update(app);
    super::play::collect(app.world_mut(), Duration::from_secs(1));
    let outbox = std::mem::take(&mut app.world_mut().resource_mut::<PlayInEditor>().outbox);
    for message in outbox {
        if let ToEditor::Frame { set, slot, .. } = message {
            player.apply(app.world_mut(), ToGame::Taken { set, slot });
        }
    }
}

#[test]
fn req_scene_045_the_renderer_ends_the_wait_of_a_change() {
    if test_gpu::headless(16, 16).is_none() {
        return;
    }
    let mut app = crate::Game::new().into_app();
    app.insert_resource(RenderConfigResource(RenderConfig {
        indirect_light: IndirectLight::Probes,
        ..Default::default()
    }));
    let mut play = PlayInEditor::new(Box::new(FileFrameSender::default()));
    play.resize(64, 48, 1.0);
    app.insert_resource(play);
    let mut player = Player::default();
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.load(level("One"));
    for _ in 0..3 {
        frame(&mut app, &mut player);
    }
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let two = scenes.change_to_in_background(level("Two"));

    let start = Instant::now();
    let mut held = 0;
    while !app.world().resource::<Scenes>().state(two).is_loaded() {
        frame(&mut app, &mut player);
        held += u32::from(app.world().contains_resource::<HeldScene>());
        // Without a word of the renderer the wait would end after 10 s.
        assert!(start.elapsed() < Duration::from_secs(9), "still held");
    }
    assert!(held > 0, "the renderer keeps pictures, so the change waits");
}
