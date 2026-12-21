//! An authored change still controls which entities exist at all (REQ-CORE-028 c7).
use super::{session, Instant, SaveOutcome, TempDir};
use vibe_scene::{SceneBuilderExt, SceneDocument};

#[test]
fn req_core_028_inspector_undo_and_save_keep_independent_child_choices() {
    let dir = TempDir::new().expect("project");
    let path = dir.path().join("archive.vscene");
    let mut scene = SceneDocument::new("Archive");
    let branch = scene.spawn("Power").build();
    let lamp = scene.spawn("Lamp").parent(branch).mesh_cube().build();
    let spare = scene.spawn("Spare").parent(branch).mesh_cube().build();
    scene.get_entity_mut(spare).expect("spare").enabled = false;
    let mut json = serde_json::to_value(&scene).expect("document");
    json["entities"][0]
        .as_object_mut()
        .expect("branch")
        .remove("enabled");
    let scene: SceneDocument = serde_json::from_value(json).expect("implicit enabled");
    assert!(scene.get_entity(branch).expect("parent").enabled);
    scene.save(&path).expect("fixture");
    let mut editor = session(&dir);
    assert!(editor.open_scene(&path));
    let visible = |editor: &vibe_editor::session::EditorSession| {
        let doc = editor.viewport_document().expect("viewport");
        doc.spawned_entities()
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(visible(&editor), [branch, lamp]);
    assert!(editor.set_entity_enabled(branch, false));
    assert!(visible(&editor).is_empty());
    assert!(editor.undo());
    assert_eq!(visible(&editor), [branch, lamp]);
    assert!(editor.redo());
    assert!(visible(&editor).is_empty());
    assert_eq!(editor.save_active_scene(Instant::now()), SaveOutcome::Saved);
    let mut reopened = session(&dir);
    assert!(reopened.open_scene(&path));
    assert!(visible(&reopened).is_empty());
    assert!(reopened.set_entity_enabled(branch, true));
    assert_eq!(visible(&reopened), [branch, lamp]);
}
