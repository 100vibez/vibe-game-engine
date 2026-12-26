//! A change of the scene during Play reaches the game in the Viewport (REQ-EDITOR-261), and
//! Stop keeps it, or puts the scene back when the preferences say so (REQ-EDITOR-262).
//!
//! The game is `viewport::program_for_the_viewport`, which writes each edit that it gets
//! into `edits.txt` in the project.

use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use glam::Vec3;
use serde_json::{json, Value};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState, UNDO_PLAY_CHANGES};
use vibe_editor::shell::EditorShell;
use vibe_scene::{ComponentData, EntityEdit, SceneDocument, SceneEdit};

use super::viewport::{play_in_viewport, EDITS};
use super::{has, root_of, session_playing_with, wait_until, PATIENCE};
use crate::support::{click_menu, harness_of, is_disabled};

/// The game that writes the edits.
pub(super) const GAME: &str = "viewport::program_for_the_viewport";

/// The light of the lamp before Play.
fn light(intensity: f64) -> Value {
    json!({ "color": [1.0, 1.0, 1.0], "intensity": intensity, "range": 10.0, "cast_shadows": false })
}

/// A session with the game, whose entity "Cube" is a lamp; the id of the lamp.
pub(super) fn session_with_lamp(dir: &TempDir) -> (EditorSession, Uuid) {
    let mut session = session_playing_with(dir, Some(GAME));
    let document = session.active_document_mut().expect("a scene");
    let lamp = &mut document.entities[0];
    let data = ComponentData::from(light(1.0));
    lamp.components.insert("PointLight".to_owned(), data);
    let id = lamp.id;
    (session, id)
}

/// Sets the intensity of the lamp, as the Inspector does.
fn set_intensity(session: &mut EditorSession, lamp: Uuid, intensity: f64) -> bool {
    let data = ComponentData::from(light(intensity));
    session.set_component(lamp, "PointLight", data, None)
}

/// The intensity of the lamp in the scene.
fn intensity(session: &EditorSession, lamp: Uuid) -> Option<f64> {
    let document = session.active_document()?;
    let light = document.get_entity(lamp)?.components.get("PointLight")?;
    light.get("intensity")?.as_f64()
}

/// The edits that the game got.
pub(super) fn edits(session: &EditorSession) -> Vec<SceneEdit> {
    let file = root_of(session).join(EDITS);
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let lines = text.lines();
    lines
        .map(|line| serde_json::from_str(line).expect("an edit"))
        .collect()
}

/// Waits until the game got `count` edits, and gives them.
pub(super) fn wait_for_edits(session: &mut EditorSession, count: usize) -> Vec<SceneEdit> {
    let start = Instant::now();
    loop {
        session.update_game();
        let got = edits(session);
        if got.len() >= count {
            return got;
        }
        assert!(start.elapsed() < PATIENCE, "{} edits of {count}", got.len());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The patch of the component `name` of the only entity of `edit`.
fn patch<'a>(edit: &'a SceneEdit, name: &str) -> &'a Value {
    assert_eq!(edit.changed.len(), 1, "{edit:?}");
    &edit.changed[0].set[name]
}

#[test]
fn req_editor_261_a_change_of_a_value_undo_and_redo_reach_the_game() {
    let dir = TempDir::new().expect("temp dir");
    let (session, lamp) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(session.scene_editable() && session.edits_reach_game());

    assert!(set_intensity(&mut session, lamp, 4.0));
    let got = wait_for_edits(&mut session, 1);
    assert_eq!(got[0].changed[0].id, lamp);
    assert_eq!(patch(&got[0], "PointLight"), &json!({ "intensity": 4.0 }));
    assert!(session.is_active_scene_dirty());

    assert!(session.undo());
    assert!(session.redo());
    let got = wait_for_edits(&mut session, 3);
    assert_eq!(patch(&got[1], "PointLight"), &json!({ "intensity": 1.0 }));
    assert_eq!(patch(&got[2], "PointLight"), &json!({ "intensity": 4.0 }));
    assert!(session.stop());
}

#[test]
fn req_editor_261_a_drag_reaches_the_game_at_each_frame() {
    let dir = TempDir::new().expect("temp dir");
    let (session, lamp) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);

    assert!(session.begin_transform_drag(lamp));
    for x in 1..=3 {
        assert!(session.drag_transform(Transform::from_xyz(x as f32, 0.0, 0.0)));
        let got = wait_for_edits(&mut session, x);
        let moved = &got[x - 1].changed[0];
        assert_eq!(
            (moved.id, moved.position.map(|p| p.x)),
            (lamp, Some(x as f32))
        );
        assert_eq!((moved.rotation, &moved.set), (None, &Default::default()));
    }
    assert!(session.end_transform_drag(), "one undo step");
    assert!(session.undo());
    let got = wait_for_edits(&mut session, 4);
    assert_eq!(got.len(), 4, "the end of the drag sends nothing more");
    assert_eq!(got[3].changed[0].position.map(|p| p.x), Some(0.0));
    assert!(session.stop());
}

#[test]
fn req_editor_261_a_change_before_the_game_starts_is_in_the_scene_it_starts_with() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, lamp) = session_with_lamp(&dir);
    assert!(session.play());
    assert!(!session.game_in_viewport(), "the types are written first");

    assert!(set_intensity(&mut session, lamp, 6.0));
    wait_until(&mut session, |s, _| s.game_in_viewport());

    let file = session.play_scene_file().expect("the file of Play");
    let played = SceneDocument::load(&file).expect("the scene of Play");
    let light = played.get_entity(lamp).expect("the lamp").components["PointLight"].clone();
    assert_eq!(light.get("intensity").and_then(Value::as_f64), Some(6.0));
    assert!(session.stop());
}

#[test]
fn req_editor_261_with_the_game_in_its_own_window_the_scene_is_locked() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, lamp) = session_with_lamp(&dir);
    session.preferences.play.in_window = true;
    assert!(session.play());
    assert!(session.plays_in_window() && !session.scene_editable());

    assert!(!set_intensity(&mut session, lamp, 4.0));
    let notices = session.take_notices();
    let why = notices
        .iter()
        .find(|notice| notice.level == NoticeLevel::Warn);
    let why = why.expect("a warning").message.clone();
    assert!(
        why.contains("its own window") && why.contains("Viewport"),
        "{why}"
    );
    assert!(!session.begin_transform_drag(lamp));
    assert!(session.stop());
    assert_eq!(intensity(&session, lamp), Some(1.0));
}

#[test]
fn req_editor_262_stop_keeps_the_edits_and_one_step_takes_them_back() {
    let dir = TempDir::new().expect("temp dir");
    let (session, lamp) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(set_intensity(&mut session, lamp, 4.0));
    assert!(set_intensity(&mut session, lamp, 5.0));

    assert!(session.stop());
    assert_eq!(session.play_state(), PlayState::Editing);
    assert_eq!(intensity(&session, lamp), Some(5.0), "kept");
    let notices = session.take_notices();
    assert!(notices
        .iter()
        .any(|n| n.message.contains(UNDO_PLAY_CHANGES)));
    assert!(session.can_undo_play_changes());

    assert!(session.undo_play_changes());
    assert_eq!(intensity(&session, lamp), Some(1.0), "as before Play");
    assert!(!session.can_undo_play_changes(), "once");
    assert!(session.undo(), "Undo takes back the step");
    assert_eq!(intensity(&session, lamp), Some(5.0));
    // Then the steps of the Play, and those of before it.
    assert!(session.undo() && session.undo());
    assert_eq!(intensity(&session, lamp), Some(1.0));
    assert!(session.undo(), "the creation of the lamp, before Play");
    assert_eq!(session.active_document().map(|d| d.entities.len()), Some(0));
}

#[test]
fn req_editor_262_a_later_change_ends_the_step_that_takes_the_edits_back() {
    let dir = TempDir::new().expect("temp dir");
    let (session, lamp) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(set_intensity(&mut session, lamp, 4.0));
    assert!(session.stop());
    assert!(session.can_undo_play_changes());
    assert!(session.create_entity("After"));
    assert!(!session.can_undo_play_changes());
    assert!(!session.undo_play_changes());
}

#[test]
fn req_editor_262_without_keep_edits_stop_puts_the_scene_back() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, lamp) = session_with_lamp(&dir);
    session.set_keep_play_edits(false);
    let dirty = session.is_active_scene_dirty();
    let mut session = play_in_viewport(session);
    assert!(set_intensity(&mut session, lamp, 4.0));
    wait_for_edits(&mut session, 1);

    assert!(session.stop());
    assert_eq!(intensity(&session, lamp), Some(1.0));
    assert_eq!(session.is_active_scene_dirty(), dirty);
    assert!(!session.can_undo_play_changes());
    assert!(!session.can_redo(), "the history of before Play");
    assert!(session.undo(), "the creation of the lamp, before Play");
    assert_eq!(session.active_document().map(|d| d.entities.len()), Some(0));
}

#[test]
fn req_editor_262_the_edit_menu_takes_back_the_changes_of_the_play() {
    let dir = TempDir::new().expect("temp dir");
    let (session, lamp) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(set_intensity(&mut session, lamp, 4.0));
    let mut harness = harness_of(EditorShell::new(session));
    harness.run();
    harness.get_by_label("Edit").click();
    harness.run();
    assert!(
        !is_disabled(&harness, "Undo Change PointLight of 'Cube'"),
        "Undo during Play"
    );
    assert!(is_disabled(&harness, UNDO_PLAY_CHANGES), "not during Play");
    harness.key_press(egui::Key::Escape);
    harness.run();

    assert!(harness.state_mut().session.stop());
    harness.run();
    click_menu(&mut harness, "Edit", UNDO_PLAY_CHANGES);
    assert_eq!(intensity(&harness.state().session, lamp), Some(1.0));
    let notices: Vec<_> = harness.state_mut().session.take_notices();
    assert!(!has(
        &notices.into_iter().map(|n| (n.level, n.message)).collect(),
        NoticeLevel::Warn,
        "Cannot"
    ));
}

/// How many entities `edit` adds, removes and changes.
fn counts(edit: &SceneEdit) -> (usize, usize, usize) {
    (edit.added.len(), edit.removed.len(), edit.changed.len())
}

/// The changes of an edit that moves the entity `id` to `position`, and changes nothing else.
fn moving(id: Uuid, position: Vec3) -> Vec<EntityEdit> {
    let only = EntityEdit {
        id,
        position: Some(position),
        ..Default::default()
    };
    vec![only]
}

/// Checks the six edits of the creation of `new` at `created`, its move to `moved`, two Undo
/// and two Redo: one edit for each step, in their order, each about `new` alone, with the
/// place that the step gives it.
fn assert_steps_reach_the_game(got: &[SceneEdit], new: Uuid, created: Vec3, moved: Vec3) {
    assert_eq!(got.len(), 6, "one edit for each step: {got:?}");
    let (add, remove, change) = ((1, 0, 0), (0, 1, 0), (0, 0, 1));
    let order = [add, change, change, remove, add, change];
    let kinds: Vec<_> = got.iter().map(counts).collect();
    assert_eq!(kinds, order, "the remove before the add again: {got:?}");
    for at in [0, 4] {
        let entity = &got[at].added[0];
        let place = (entity.id, entity.transform.position);
        assert_eq!(place, (new, created), "added as it was created: {got:?}");
    }
    assert_eq!(got[3].removed, [new], "the creation's undo: {got:?}");
    let changes = [1, 2, 5].map(|at| got[at].changed.clone());
    let expected = [moving(new, moved), moving(new, created), moving(new, moved)];
    assert_eq!(
        changes, expected,
        "the move, its undo and its redo: {got:?}"
    );
}

#[test]
fn req_editor_266_redo_after_a_creation_reaches_the_game_for_the_same_id() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session_with_lamp(&dir);
    let mut session = play_in_viewport(session);
    assert!(session.create_entity("New"));
    let document = session.active_document().expect("a scene");
    let entity = document.entities.last().expect("the new entity");
    let (new, created) = (entity.id, entity.transform.position);
    assert!(session.set_entity_transform(new, Transform::from_xyz(1.0, 2.0, 3.0), None));

    for _ in 0..2 {
        assert!(session.undo());
    }
    for _ in 0..2 {
        assert!(session.redo());
    }

    // The creation, the move, the move's undo, the creation's undo, its redo and the move's
    // redo: since #962 the game gets the adds and removes too (REQ-EDITOR-264).
    let got = wait_for_edits(&mut session, 6);
    let moved = got.iter().filter(|edit| !edit.changed.is_empty());
    let ids: Vec<Uuid> = moved.map(|edit| edit.changed[0].id).collect();
    assert_eq!(
        ids,
        [new, new, new],
        "the move, its undo and its redo: {got:?}"
    );
    let added: Vec<Uuid> = got
        .iter()
        .flat_map(|e| e.added.iter().map(|a| a.id))
        .collect();
    assert_eq!(added, [new, new], "the creation and its redo: {got:?}");
    let removed: Vec<Uuid> = got.iter().flat_map(|e| e.removed.iter().copied()).collect();
    assert_eq!(removed, [new], "the creation's undo: {got:?}");
    let moved = Vec3::new(1.0, 2.0, 3.0);
    assert_steps_reach_the_game(&got, new, created, moved);
    let document = session.active_document().expect("a scene");
    assert!(
        document.get_entity(new).is_some(),
        "the same entity is back"
    );
    let place = document
        .get_entity(new)
        .map(|entity| entity.transform.position);
    assert_eq!(
        place,
        Some(moved),
        "the editor has it where the game was told"
    );
    assert!(session.stop());
}

#[test]
fn req_editor_287_the_actions_reach_a_game_in_the_viewport() {
    use crate::picture_sun::{click, environment, pair, picture, SET, TURN};
    for (action, kind, key) in [
        (SET, "DirectionalLight", "direction"),
        (TURN, "Skybox", "rotation"),
    ] {
        let dir = TempDir::new().expect("folder");
        let mut s = session_playing_with(&dir, Some(GAME));
        let path = std::path::Path::new("Content/sun.hdr");
        picture(&root_of(&s).join(path), &[(36., 24.)]);
        pair(
            s.active_document_mut().expect("scene"),
            path,
            30.,
            Vec3::NEG_X,
        );
        let mut h = environment(play_in_viewport(s));
        click(&mut h, action);
        let s = &mut h.state_mut().session;
        assert!(s.undo());
        assert!(s.redo());
        let edits = wait_for_edits(s, 3);
        assert!(patch(&edits[0], kind).get(key).is_some());
        assert_ne!(patch(&edits[0], kind), patch(&edits[1], kind));
        assert_eq!(patch(&edits[0], kind), patch(&edits[2], kind));
        assert!(s.stop());
    }
}

#[test]
fn req_editor_287_locked_scene_takes_priority() {
    let dir = TempDir::new().expect("folder");
    let mut s = session_playing_with(&dir, Some("program_that_plays"));
    s.add_sun();
    s.preferences.play.in_window = true;
    // The Viewport stub exits without a channel. This windowless stub stays in Play.
    assert!(s.play());
    wait_until(&mut s, super::plays);
    assert!(!s.scene_editable());
    let mut h = crate::picture_sun::environment(s);
    crate::picture_sun::unavailable(&h, "Scene editing is locked");
    assert!(!h.state().session.scene_editable());
    assert!(h.state_mut().session.stop());
}

#[test]
fn req_editor_280_pose_edits_and_undo_reach_the_running_game() {
    let dir = TempDir::new().expect("project");
    let (mut session, id) = session_with_lamp(&dir);
    let shape = |x| {
        ComponentData(json!({
            "shape":{"Box":{"half_extents":[0.5,0.5,0.5]}},
            "local_position":[x,0.,0.],
            "local_rotation_degrees":[0.,0.,0.]
        }))
    };
    session
        .active_document_mut()
        .expect("scene")
        .get_entity_mut(id)
        .expect("entity")
        .components
        .insert("Collider".to_owned(), shape(0.));
    let mut session = play_in_viewport(session);
    assert!(session.set_component(id, "Collider", shape(2.), None));
    assert!(session.undo());
    assert!(session.redo());
    let got = wait_for_edits(&mut session, 3);
    for (edit, x) in got.iter().zip([2., 0., 2.]) {
        assert_eq!(edit.changed[0].id, id);
        assert_eq!(
            patch(edit, "Collider"),
            &json!({"local_position":[x,0.,0.]})
        );
    }
    assert!(session.stop());
}
