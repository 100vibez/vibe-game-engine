//! Check the authored scenes and editor component descriptions against the game registry.
use hold_the_sun::gameplay::game;
use std::path::Path;
use vibe_engine::assets::project::Project;
use vibe_engine::ecs::World;
use vibe_engine::scene::{
    ComponentRegistry, ComponentTypes, SceneDocument, SceneSpawner, COMPONENT_TYPES_FILE,
};

fn project() -> Project {
    Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).expect("Hold the Sun project")
}

#[test]
fn req_scene_015_the_scenes_of_hold_the_sun_spawn_as_written() {
    let project = project();
    let scenes = project.scenes();
    assert!(scenes
        .iter()
        .any(|name| name == "Content/Scenes/FirstMinute.vscene"));
    let root = project.root().to_path_buf();
    let app = game(project).into_app();
    let registry = app.world().resource::<ComponentRegistry>();
    for name in scenes {
        let scene = SceneDocument::load(root.join(&name)).expect("scene document");
        let (_, warnings) = SceneSpawner::spawn_with(&mut World::new(), &scene, registry)
            .expect("scene spawns with the game registry");
        assert_eq!(warnings, [], "{name}");
    }
}

#[test]
fn the_editor_has_the_component_types_of_hold_the_sun() {
    let project = project();
    let file = project.root().join(COMPONENT_TYPES_FILE);
    let kept = ComponentTypes::read(&file).expect("editor component descriptions");
    assert!(kept.get("WalkableShadowCaster").is_some());
    assert_eq!(kept, game(project).component_types(), "{}", file.display());
}
