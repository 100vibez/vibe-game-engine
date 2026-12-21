//! REQ-DEMO-009 c3. Use the Inspector and Hierarchy commands with the demo's descriptions.
use super::*;
use std::time::Instant;
use vibe_engine::scene::{ComponentData, ComponentTypes};

#[test]
fn req_demo_009_the_platform_and_its_ordered_stops_reopen() {
    let dir = TempDir::new().expect("folder");
    let file = dir.path().join("platform.vscene");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project");
    let types = ComponentTypes::read(&root.join(COMPONENT_TYPES_FILE)).expect("demo types");
    let mut editor = EditorSession::with_preferences_path(dir.path().join("prefs"));
    editor.set_game_component_types(&types);
    editor.new_scene();
    let [deck, route, top, bottom] = ["Deck", "Stops", "Top", "Bottom"].map(|name| {
        assert!(editor.create_entity(name));
        id_of(&editor, name)
    });
    assert!(editor.add_game_component(deck, "MovingPlatform"));
    let data = ComponentData(serde_json::json!({"stops":route,"speed":0.75,"wait":1.5}));
    assert!(editor.set_component(deck, "MovingPlatform", data.clone(), None));
    assert_eq!(editor.move_entities(&[top], Some(route), None), 1);
    assert_eq!(editor.move_entities(&[bottom], Some(route), Some(top)), 1);
    editor.save_active_scene_as(&file, Instant::now());
    editor.wait_for_saves();
    let mut fresh = EditorSession::with_preferences_path(dir.path().join("fresh"));
    fresh.set_game_component_types(&types);
    assert!(fresh.open_scene(&file));
    let scene = fresh.active_document().expect("scene");
    assert_eq!(
        scene.get_entity(deck).expect("deck").components["MovingPlatform"].0,
        data.0
    );
    let stops: Vec<_> = scene
        .entities
        .iter()
        .filter(|e| e.parent == Some(route))
        .map(|e| e.id)
        .collect();
    assert_eq!(stops, [bottom, top]);
}

#[test]
fn req_demo_011_the_tower_reopens_after_saving() {
    let dir = TempDir::new().expect("private editor project");
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project");
    let path = dir.path().join("Tower.vscene");
    std::fs::copy(project.join("Content/Scenes/Tower.vscene"), &path).expect("copy the Tower");
    let types = ComponentTypes::read(&project.join(COMPONENT_TYPES_FILE)).expect("game types");
    let mut editor = EditorSession::with_preferences_path(dir.path().join("prefs"));
    editor.set_game_component_types(&types);
    assert!(editor.open_scene(&path));
    let original = editor.active_document().expect("Tower").clone();
    let folder = dir.path().join("copy");
    std::fs::create_dir(&folder).expect("save folder");
    let copy = folder.join("Tower.vscene");
    editor.save_active_scene_as(&copy, Instant::now());
    editor.wait_for_saves();
    let mut fresh = EditorSession::with_preferences_path(dir.path().join("fresh"));
    fresh.set_game_component_types(&types);
    assert!(fresh.open_scene(&copy));
    assert_eq!(fresh.active_document(), Some(&original));
}
