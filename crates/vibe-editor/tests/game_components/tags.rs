//! REQ-EDITOR-077: the tags of an entity are added and removed in the Inspector.

use tempfile::TempDir;
use vibe_scene::Tags;

use super::*;

fn tags(harness: &Shell) -> Vec<String> {
    let session = &harness.state().session;
    let document = session.active_document().expect("a scene");
    let gate = document.get_entity(id_of(session, "Gate")).expect("Gate");
    gate.tags.clone()
}

/// Types `text` into the field for a new tag and presses `key`.
fn type_tag(harness: &mut Shell, text: &str, key: egui::Key) {
    harness.get_by_label("New tag").focus();
    harness.run();
    harness.get_by_label("New tag").type_text(text);
    harness.run();
    harness.key_press(key);
    harness.run();
}

#[test]
fn req_editor_077_enter_adds_a_tag_and_a_game_reads_it() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    let steps = undo_count(&harness);

    type_tag(&mut harness, " exit ", egui::Key::Enter);
    type_tag(&mut harness, "level-1", egui::Key::Enter);
    assert_eq!(tags(&harness), ["exit", "level-1"]);
    assert_eq!(undo_count(&harness), steps + 2);
    assert_eq!(value(&harness, "New tag"), "", "the field is empty again");
    harness.get_by_label("Remove the tag exit");

    let (world, gate, _) = spawn(&harness);
    let read = world.get::<Tags>(gate).expect("tags");
    assert_eq!(read, &Tags::new(["exit", "level-1"]));
}

#[test]
fn req_editor_077_an_empty_tag_a_tag_twice_and_escape_add_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    type_tag(&mut harness, "exit", egui::Key::Enter);
    let steps = undo_count(&harness);

    type_tag(&mut harness, "   ", egui::Key::Enter);
    type_tag(&mut harness, "exit", egui::Key::Enter);
    type_tag(&mut harness, "door", egui::Key::Escape);
    assert_eq!(tags(&harness), ["exit"]);
    assert_eq!(undo_count(&harness), steps);
}

#[test]
fn req_editor_077_a_tag_is_removed_and_undo_brings_it_back() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    type_tag(&mut harness, "a", egui::Key::Enter);
    type_tag(&mut harness, "b", egui::Key::Enter);

    click(&mut harness, "Remove the tag a");
    assert_eq!(tags(&harness), ["b"]);
    assert!(harness.query_by_label("Remove the tag a").is_none());
    assert!(harness.state_mut().session.undo());
    harness.run();
    assert_eq!(tags(&harness), ["a", "b"]);
    harness.get_by_label("Remove the tag a");
}

#[test]
fn req_editor_077_tags_are_not_changed_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    type_tag(&mut harness, "a", egui::Key::Enter);
    assert!(harness.state_mut().session.play());
    harness.run();

    assert!(is_disabled(&harness, "New tag"));
    assert!(is_disabled(&harness, "Remove the tag a"));
    let gate = id_of(&harness.state().session, "Gate");
    let session = &mut harness.state_mut().session;
    assert!(!session.add_entity_tag(gate, "b"));
    assert!(!session.remove_entity_tag(gate, "a"));
}
