//! REQ-SCENE-002, criteria 4 and 5: what the person who starts the game is told.

use std::process::Command;

use vibe_renderer::RenderConfig;

use super::*;
use crate::render::{test_gpu, HeadlessRenderer};
use crate::scene::SceneDocument;
use crate::{Game, SceneSource};

const MISSING: &str = "nowhere/first.vscene";
const OLD: &str = r#"{
    "format_version": 2,
    "id": "00000000-0000-0000-0000-000000000001",
    "name": "Old",
    "entities": []
}"#;

/// What the panel says, line by line.
fn told(world: &mut World) -> Vec<String> {
    let panel = panel(world);
    let items = panel.iter().flat_map(|panel| &panel.items);
    items.map(|item| item.text().to_owned()).collect()
}

fn started(game: Game) -> vibe_core::App {
    let mut app = game.into_app();
    app.update();
    app
}

#[test]
fn req_scene_002_the_panel_names_the_scene_and_the_reason() {
    let mut app = started(Game::new().scene(MISSING));
    let entities = app.world().entity_count();
    let lines = told(app.world_mut());
    assert_eq!(lines[..2], [TITLE, MISSING]);
    let error = app
        .world()
        .resource::<InitialSceneError>()
        .error
        .to_string();
    assert_eq!(lines[2..], [error]);
    app.update();
    assert_eq!(told(app.world_mut()), lines, "it stays");
    assert_eq!(app.world().entity_count(), entities, "it is no entity");

    let mut app = started(Game::new().scene_embedded(OLD));
    let lines = told(app.world_mut());
    assert!(lines[2].contains("format version 2"), "{lines:?}");

    let mut app = started(Game::new().world(MISSING));
    assert_eq!(told(app.world_mut())[..2], [TITLE, MISSING], "a world");
}

#[test]
fn req_scene_002_the_panel_goes_with_the_resource_or_with_a_scene_that_loads() {
    let mut app = started(Game::new().scene(MISSING));
    app.world_mut().remove_resource::<InitialSceneError>();
    assert_eq!(told(app.world_mut()), [""; 0]);

    let mut app = started(Game::new().scene(MISSING));
    let scene = SceneSource::Document(SceneDocument::new("Another"));
    let another = app.world_mut().resource_mut::<Scenes>().load(scene);
    app.update();
    assert_eq!(told(app.world_mut()), [""; 0]);
    app.world_mut().resource_mut::<Scenes>().remove(another);
    app.update();
    assert_eq!(told(app.world_mut()), [""; 0], "it does not come back");

    let mut app = started(Game::new().scene_document(SceneDocument::new("Good")));
    assert_eq!(told(app.world_mut()), [""; 0]);
}

/// The panel is in the picture, also of a world that has nothing, and long names are broken.
#[test]
fn req_scene_002_the_panel_is_drawn_over_an_empty_world() {
    if test_gpu::headless(16, 16).is_none() {
        return;
    }
    let config = RenderConfig::default();
    let scene = SceneDocument::new("Empty");
    let mut renderer = HeadlessRenderer::new(scene, config, 640, 360).expect("a renderer");
    let empty = renderer.render(2).expect("a frame");
    let error = SceneDocument::from_json(OLD).expect_err("an old scene");
    let name = "/Users/somebody/Games/A Project With A Long Name/Content/Scenes/Start.vscene";
    failed(renderer.world_mut(), name, Arc::new(error));
    let picture = renderer.render(2).expect("a frame");
    let folder = std::env::temp_dir().join("vibe-first-scene");
    std::fs::create_dir_all(&folder).expect("a folder");
    picture.save(folder.join("panel.png")).expect("saved");

    let changed = |x: u32, y: u32| picture.get_pixel(x, y) != empty.get_pixel(x, y);
    assert!(changed(320, 180), "the panel is in the middle");
    let bright = picture
        .pixels()
        .filter(|p| p.0[..3].iter().all(|c| *c > 200));
    assert!(bright.count() > 1000, "it has text");
    let edge = (0..640).flat_map(|x| [(x, 0), (x, 359)]);
    let sides = (0..360).flat_map(|y| [(0, y), (639, y)]);
    assert!(!edge.chain(sides).any(|(x, y)| changed(x, y)), "it fits");
}

/// A logger that takes every line and writes none.
struct Quiet;

impl log::Log for Quiet {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, _: &log::Record) {}
    fn flush(&self) {}
}

/// A program without a logger says it on the error output, once. With a logger, the log has it.
#[test]
fn req_scene_002_a_game_without_a_logger_writes_the_reason() {
    const CHILD: &str = "VIBE_TEST_FIRST_SCENE_CHILD";
    if let Some(logger) = std::env::var_os(CHILD) {
        if logger == "with" {
            log::set_logger(&Quiet).expect("the only logger");
            log::set_max_level(log::LevelFilter::Error);
        }
        let mut app = started(Game::new().scene(MISSING));
        app.update();
        return;
    }
    for (logger, times) in [("without", 1), ("with", 0)] {
        let output = Command::new(std::env::current_exe().expect("this program"))
            .args(["--exact", "--nocapture"])
            .arg("first_scene::tests::req_scene_002_a_game_without_a_logger_writes_the_reason")
            .env(CHILD, logger)
            .output()
            .expect("the program runs");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{said}");
        let lines = said.lines().filter(|line| line.starts_with(TITLE));
        let lines: Vec<_> = lines.collect();
        assert_eq!(lines.len(), times, "{logger} a logger: {said}");
        assert!(lines.iter().all(|line| line.contains(MISSING)), "{said}");
    }
}
