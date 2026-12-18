//! Exercise the real frame loop with key events and a deterministic clock.
use super::*;
use std::time::Duration;
use vibe_engine::core::{Clock, WindowReport};
use vibe_engine::DebugOverlay;

fn press(app: &mut App, key: KeyCode) {
    for pressed in [true, false] {
        app.world_mut()
            .send_event(WindowReport::Key { key, pressed });
        app.update();
    }
}

fn camera(app: &mut App) -> Transform {
    let world = app.world_mut();
    let mut cameras = world.query::<(&Transform, &Camera)>();
    cameras.iter(world).next().expect("camera").0.clone()
}

fn viewer() -> App {
    let mut app = Game::new()
        .scene_document(scene::ridge("Content/ridge.gltf"))
        .render_pipeline_config(settings().config())
        .plugin(FlyCameraPlugin)
        .plugin(viewer::Relay)
        .into_app();
    app.insert_resource(Clock::with_frames_of(Duration::from_millis(100)));
    app.update();
    app
}

#[test]
fn the_camera_returns_to_the_manual_view() {
    let mut app = viewer();
    let home = camera(&mut app);
    assert_eq!(home.position, Vec3::new(0.0, 2.1, 16.0));
    press(&mut app, KeyCode::W);
    assert!(camera(&mut app).position.z < home.position.z);
    press(&mut app, KeyCode::R);
    let restored = camera(&mut app);
    assert_eq!(restored.position, home.position);
    assert_eq!(restored.rotation, home.rotation);
}

#[test]
fn effects_and_control_legend_toggle_back() {
    let mut app = viewer();
    let initial = settings().config();
    for key in [KeyCode::B, KeyCode::F, KeyCode::L, KeyCode::O] {
        press(&mut app, key);
        assert_ne!(app.world().resource::<RenderConfigResource>().0, initial);
        press(&mut app, key);
        assert_eq!(app.world().resource::<RenderConfigResource>().0, initial);
    }
    press(&mut app, KeyCode::H);
    assert!(app.world().resource::<DebugOverlay>().lines.is_empty());
    press(&mut app, KeyCode::H);
    assert!(!app.world().resource::<DebugOverlay>().lines.is_empty());
}

#[test]
#[ignore = "requires Node.js and a GPU, run with --ignored from a checkout"]
fn generated_project_preserves_edits_and_renders_the_opening_frame() -> Result<()> {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/relay-test");
    fs::create_dir_all(&parent)?;
    let parent = parent.join(std::process::id().to_string());
    fs::create_dir(&parent)?;
    let path = prepare_project(&parent)?;
    let project = Project::open(&path)?;
    let file = project.start_scene().expect("Relay startup scene");
    let doc = SceneDocument::load(&file)?;
    let app = Game::new().project(project).into_app();
    let config = app.world().resource::<RenderConfigResource>().0.clone();
    assert_eq!(config, settings().config());
    let mut renderer = vibe_engine::render::HeadlessRenderer::new(doc, config, 1920, 1080)?;
    renderer.world_mut().insert_resource(AssetRoot::new(&path));
    let frame = renderer.render(12)?;
    frame.save(parent.parent().expect("test output").join("relay.png"))?;
    assert!(frame.pixels().any(|pixel| pixel[0] > 245 && pixel[1] > 100));
    fs::write(&file, "local edits")?;
    prepare_project(&parent)?;
    assert_eq!(fs::read_to_string(file)?, "local edits");
    fs::remove_dir_all(parent)?;
    Ok(())
}
