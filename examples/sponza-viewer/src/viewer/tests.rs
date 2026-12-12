//! The keys, without a window: an app without a renderer runs the systems of the viewer.

use std::time::Duration;

use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::renderer::Bloom;

use super::*;

/// The viewer as `main` makes it, with frames of 100 ms.
fn app() -> App {
    let game = Game::new()
        .scene_document(crate::scene("no/such/file.gltf"))
        .render_pipeline_config(sponza_viewer::config())
        .plugin(FlyCameraPlugin)
        .plugin(ViewerPlugin);
    let mut app = game.into_app();
    app.insert_resource(Clock::with_frames_of(Duration::from_millis(100)));
    app.update();
    app
}

/// Holds a key for one frame.
fn press(app: &mut App, key: KeyCode) {
    for pressed in [true, false] {
        app.world_mut()
            .send_event(WindowReport::Key { key, pressed });
        app.update();
    }
}

fn camera(app: &mut App) -> (Transform, f32) {
    let world = app.world_mut();
    let mut cameras = world.query::<(&Transform, &Camera)>();
    let (transform, camera) = cameras.iter(world).next().expect("the scene has a camera");
    let Projection::Perspective { fov, .. } = camera.projection else {
        panic!("the camera has no perspective");
    };
    (transform.clone(), fov)
}

#[test]
fn req_rnd_016_the_viewer_starts_at_the_first_camera_and_keys_jump_to_the_others() {
    let mut app = app();
    assert_eq!(camera(&mut app).0.position, CAMERAS[0].position);
    for (key, view) in CAMERA_KEYS.into_iter().zip(CAMERAS).rev() {
        press(&mut app, key);
        let (transform, fov) = camera(&mut app);
        assert_eq!(transform.position, view.position, "{}", view.name);
        assert_eq!(transform.rotation, view.rotation, "{}", view.name);
        assert_eq!(fov, view.fov, "{}", view.name);
    }
}

#[test]
fn req_rnd_016_keys_move_and_turn_the_camera() {
    let mut app = app();
    let (start, _) = camera(&mut app);
    press(&mut app, KeyCode::W);
    let (moved, _) = camera(&mut app);
    let way = moved.position - start.position;
    assert!(way.dot(start.rotation * Vec3::NEG_Z) > 0.1, "{way}");

    let forward = |app: &mut App| camera(app).0.rotation * Vec3::NEG_Z;
    let before = forward(&mut app);
    press(&mut app, KeyCode::ArrowLeft);
    let left = forward(&mut app);
    // Around +Y, a turn to the left is counterclockwise seen from above.
    assert!(before.cross(left).y > 0.05, "{before} to {left}");
    press(&mut app, KeyCode::ArrowUp);
    assert!(forward(&mut app).y > left.y + 0.05);
}

#[test]
fn the_camera_does_not_turn_over() {
    let mut rotation = CAMERAS[0].rotation;
    for _ in 0..100 {
        rotation = turned(rotation, 0.0, 0.1);
    }
    let up = rotation * Vec3::Y;
    assert!(up.y > 0.0, "upside down: {up}");
}

#[test]
fn req_rnd_016_a_key_switches_an_effect_off() {
    let mut app = app();
    press(&mut app, KeyCode::F6);
    let config = app.world().resource::<RenderConfigResource>().config();
    assert_eq!(config.bloom, Bloom::None);
    let overlay = app.world().resource::<DebugOverlay>();
    let text = overlay.lines.join("\n");
    assert!(text.contains("F6 bloom OFF"), "{text}");
    assert!(text.contains("F8 TAA on"), "{text}");
}

/// Criterion 7: hiding the text leaves the credits.
#[test]
fn req_rnd_016_the_credits_are_always_shown() {
    let mut app = app();
    let shows_credits = |app: &App| {
        let lines = &app.world().resource::<DebugOverlay>().lines;
        CREDITS
            .iter()
            .all(|credit| lines.iter().any(|line| line == credit))
    };
    assert!(shows_credits(&app));
    press(&mut app, KeyCode::H);
    assert!(shows_credits(&app));
    let lines = &app.world().resource::<DebugOverlay>().lines;
    assert_eq!(lines.len(), CREDITS.len());
}
