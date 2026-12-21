//! The Archive can be reopened and its puzzle edited with the demo's descriptions.

use super::*;
use std::time::Instant;
use vibe_engine::scene::ComponentTypes;

#[test]
fn req_demo_014_the_editor_adds_the_switch_and_keeps_its_connections() {
    let dir = TempDir::new().expect("private editor project");
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/project");
    let path = dir.path().join("Archive.vscene");
    std::fs::copy(project.join("Content/Scenes/Archive.vscene"), &path).expect("copy the Archive");
    let types = ComponentTypes::read(&project.join(COMPONENT_TYPES_FILE)).expect("game types");
    let mut session = EditorSession::with_preferences_path(dir.path().join("prefs.toml"));
    session.set_game_component_types(&types);
    assert!(session.open_scene(&path));
    let original = session.active_document().expect("Archive").clone();
    for kind in ["Lever", "PoweredLight", "PoweredDoor"] {
        let description = session
            .component_type(kind)
            .expect("shown in Add Component");
        if kind != "Lever" {
            assert_eq!(description.fields["lever"], FieldKind::Entity);
        }
        if kind == "PoweredLight" {
            assert_eq!(description.fields["delay"], FieldKind::Number);
        }
        let entity = original
            .entities
            .iter()
            .find(|e| e.has_component(kind))
            .expect("a puzzle piece");
        assert!(session.remove_component(entity.id, kind));
        assert!(session.add_game_component(entity.id, kind));
        let value = entity.components[kind].clone();
        if kind != "Lever" {
            assert!(session.set_component(entity.id, kind, value, None));
        }
    }
    let copy = dir.path().join("copy/Archive.vscene");
    std::fs::create_dir(dir.path().join("copy")).expect("save folder");
    session.save_active_scene_as(&copy, Instant::now());
    session.wait_for_saves();
    let mut reader = EditorSession::with_preferences_path(dir.path().join("other.toml"));
    reader.set_game_component_types(&types);
    assert!(reader.open_scene(&copy));
    assert_eq!(reader.active_document(), Some(&original));
}
