//! Entities added, removed, enabled and disabled during Play reach the game in the Viewport
//! (REQ-EDITOR-264): the editor sends them, the instances with the entities that they put in.
//!
//! The game is `viewport::program_for_the_viewport`, which writes each edit that it gets
//! into `edits.txt` in the project; the game's side is REQ-CORE-022.

use tempfile::TempDir;
use uuid::Uuid;
use vibe_editor::session::{EditorSession, NoticeLevel};
use vibe_scene::{derived_id, EntityData, SceneDocument, SceneEdit};

use super::live_edits::{session_with_lamp, wait_for_edits};
use super::root_of;
use super::viewport::play_in_viewport;

/// The ids of the entities that `edit` adds.
fn added(edit: &SceneEdit) -> Vec<Uuid> {
    edit.added.iter().map(|entity| entity.id).collect()
}

/// The playing session, whose lamp has a shade under it; the ids of the lamp and the shade.
fn playing_with_shade(dir: &TempDir) -> (EditorSession, Uuid, Uuid) {
    let (mut session, lamp) = session_with_lamp(dir);
    let shade = EntityData::new("Shade").with_parent(lamp);
    let shade_id = shade.id;
    let document = session.active_document_mut().expect("a scene");
    document.entities.push(shade);
    (play_in_viewport(session), lamp, shade_id)
}

/// Whether a notice says that a change reaches the game only at the next Play.
fn says_next_play(session: &mut EditorSession) -> bool {
    let notices = session.take_notices();
    notices
        .iter()
        .any(|notice| notice.level == NoticeLevel::Warn && notice.message.contains("next Play"))
}

#[test]
fn req_editor_264_an_added_entity_reaches_the_game_with_its_data() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);

    assert!(session.create_entity("New"));

    let got = wait_for_edits(&mut session, 1);
    let document = session.active_document().expect("a scene");
    let new = document.entities.last().expect("the new entity");
    assert_eq!(got[0].added, std::slice::from_ref(new));
    assert!((got[0].removed.is_empty()) && got[0].changed.is_empty());
    assert!(!says_next_play(&mut session), "it reaches the game now");
    assert!(session.stop());
}

#[test]
fn req_editor_264_a_deleted_entity_is_removed_with_its_children() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, lamp, shade) = playing_with_shade(&dir);

    session.set_selection(vec![lamp]);
    assert_eq!(session.delete_selected(), 1);

    let got = wait_for_edits(&mut session, 1);
    assert_eq!(got[0].removed, [lamp, shade]);
    assert!(got[0].added.is_empty());
    assert!(session.stop());
}

#[test]
fn req_editor_264_disabling_removes_and_enabling_adds_with_the_children() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, lamp, shade) = playing_with_shade(&dir);

    assert!(session.set_entity_enabled(lamp, false));
    assert!(session.set_entity_enabled(lamp, true));

    let got = wait_for_edits(&mut session, 2);
    assert_eq!(got[0].removed, [lamp, shade]);
    assert_eq!(added(&got[1]), [lamp, shade], "a parent before its child");
    let light = &got[1].added[0].components["PointLight"];
    assert!(light.get("intensity").is_some(), "with its data");
    assert!(!says_next_play(&mut session));
    assert!(session.stop());
}

#[test]
fn req_editor_264_undo_of_an_add_removes_it_and_redo_adds_it() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(session.create_entity("New"));
    let new = session.active_document().and_then(|d| d.entities.last());
    let new = new.expect("the new entity").id;

    assert!(session.undo());
    assert!(session.redo());

    let got = wait_for_edits(&mut session, 3);
    assert_eq!(got[1].removed, [new], "Undo sends the reverse");
    // Redo creates the entity again, with the id that the scene now has.
    let again = session.active_document().and_then(|d| d.entities.last());
    let again = again.expect("the entity again");
    assert_eq!(again.name, "New");
    assert_eq!(
        got[2].added,
        std::slice::from_ref(again),
        "Redo sends the add again"
    );
    assert!(session.stop());
}

/// A tree of a trunk and a crown on it, written in the project as `Tree.vscene`.
fn write_tree(session: &EditorSession) -> (Uuid, Uuid) {
    let mut tree = SceneDocument::new("Tree");
    let trunk = EntityData::new("Trunk");
    let crown = EntityData::new("Crown").with_parent(trunk.id);
    let ids = (trunk.id, crown.id);
    tree.entities = vec![trunk, crown];
    let file = root_of(session).join("Tree.vscene");
    tree.save(&file).expect("the tree is written");
    ids
}

#[test]
fn req_editor_264_a_duplicated_instance_brings_its_parts_with_derived_ids() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _) = session_with_lamp(&dir);
    let (trunk, crown) = write_tree(&session);
    let oak = EntityData::new("Oak").with_instance("Tree.vscene");
    let oak_id = oak.id;
    let document = session.active_document_mut().expect("a scene");
    document.entities.push(oak);
    let mut session = play_in_viewport(session);

    session.set_selection(vec![oak_id]);
    assert_eq!(session.duplicate_selected(), 1);

    let got = wait_for_edits(&mut session, 1);
    let copy = session.selection()[0];
    assert_ne!(copy, oak_id);
    let parts = [derived_id(copy, &[trunk]), derived_id(copy, &[crown])];
    assert_eq!(added(&got[0]), [copy, parts[0], parts[1]]);
    assert_eq!(
        got[0].added[1].parent,
        Some(copy),
        "the trunk is under the copy"
    );
    assert!(got[0].added.iter().all(|entity| entity.instance.is_none()));
    assert!(session.stop());
}
