//! REQ-EDITOR-074: each field of a described component is changed with a field of its kind.

use serde_json::json;
use tempfile::TempDir;
use vibe_editor::session::NewComponent;
use vibe_editor::shell::EditorShell;
use vibe_scene::ComponentData;

use super::*;

/// Drags the field `label` sideways by `distance` points, in several frames.
fn drag_sideways(harness: &mut Shell, label: &str, distance: f32) {
    let start = harness.get_by_label(label).rect().center();
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(start + egui::vec2(distance * step as f32 / 4.0, 0.0));
        harness.run();
    }
    harness.drop_at(start + egui::vec2(distance, 0.0));
    harness.run();
}

#[test]
fn req_editor_074_numbers_flags_and_texts_are_changed() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    let steps = undo_count(&harness);

    type_number(&mut harness, "Door Speed", "4.5");
    type_number(&mut harness, "Door Keys", "3");
    click(&mut harness, "Door Locked");
    harness.get_by_label("Door Label").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("Door Label").type_text("Gate");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();

    let door = door_of_game(&harness);
    assert_eq!((door.speed, door.keys, door.locked), (4.5, 3, true));
    assert_eq!(door.label, "Gate");
    assert!(
        data(&harness, "Door")["keys"].is_u64(),
        "a whole number stays whole"
    );
    assert_eq!(undo_count(&harness), steps + 4);
}

#[test]
fn req_editor_074_a_choice_is_made_from_a_list() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    assert_eq!(value(&harness, "Door State"), "Closed");
    assert_eq!(
        items_of(&mut harness, "Door State"),
        ["Closed", "Open", "Locked"]
    );

    choose(&mut harness, "Door State", "Locked");
    assert_eq!(value(&harness, "Door State"), "Locked");
    assert_eq!(door_of_game(&harness).state, DoorState::Locked);
}

#[test]
fn req_editor_074_a_vector_has_a_field_per_axis() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    assert_eq!(number(&harness, "Door Offset Y"), 1.0);

    type_number(&mut harness, "Door Offset Z", "-2");
    assert_eq!(door_of_game(&harness).offset, [0.0, 1.0, -2.0]);

    let steps = undo_count(&harness);
    drag_sideways(&mut harness, "Door Offset X", 40.0);
    assert!(door_of_game(&harness).offset[0] > 0.5);
    assert_eq!(undo_count(&harness), steps + 1, "one drag is one step");
}

#[test]
fn req_editor_074_a_colour_has_a_picker_and_parts_from_0_to_1() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    harness.get_by_label("Door Tint picker");
    harness.get_by_label("Door Look Color picker");
    assert_eq!(number(&harness, "Door Tint A"), 1.0);
    assert!(
        harness.query_by_label("Door Look Color A").is_none(),
        "three parts"
    );

    type_number(&mut harness, "Door Tint G", "0.25");
    type_number(&mut harness, "Door Tint B", "7");
    type_number(&mut harness, "Door Look Color R", "-1");

    let door = door_of_game(&harness);
    assert_eq!(door.tint, [1.0, 0.25, 1.0, 1.0]);
    assert_eq!(door.look.color, [0.0, 0.5, 0.5]);
}

#[test]
fn req_editor_074_a_list_of_numbers_grows_and_shrinks() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    let steps = undo_count(&harness);

    type_number(&mut harness, "Door Stops 2", "45");
    click(&mut harness, "Add a number to Door Stops");
    assert_eq!(data(&harness, "Door")["stops"], json!([0, 45, 45]));
    type_number(&mut harness, "Door Stops 3", "180");
    assert_eq!(door_of_game(&harness).stops, [0, 45, 180]);

    click(&mut harness, "Remove the last number of Door Stops");
    click(&mut harness, "Remove the last number of Door Stops");
    assert_eq!(door_of_game(&harness).stops, [0]);
    assert_eq!(undo_count(&harness), steps + 5);
}

#[test]
fn req_editor_074_a_field_with_fields_shows_each_of_them() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);

    type_number(&mut harness, "Door Look Size", "3");
    let door = door_of_game(&harness);
    assert_eq!(door.look.size, 3.0);
    assert_eq!(door.look.color, Look::default().color);
}

#[test]
fn req_editor_074_a_field_that_is_left_out_shows_its_default() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    let gate = id_of(&harness.state().session, "Gate");
    let only = ComponentData(json!({ "keys": 7 }));
    let session = &mut harness.state_mut().session;
    assert!(session.set_component(gate, "Door", only, None));
    harness.run();

    assert_eq!(number(&harness, "Door Speed"), 2.5);
    assert_eq!(value(&harness, "Door State"), "Closed");
    assert_eq!(number(&harness, "Door Keys"), 7.0);
    type_number(&mut harness, "Door Speed", "1.5");
    assert_eq!(data(&harness, "Door"), json!({ "keys": 7, "speed": 1.5 }));
}

#[test]
fn req_editor_074_every_change_is_undone_and_play_mode_disables_the_fields() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = shell_with_door(&dir);
    choose(&mut harness, "Door State", "Open");
    type_number(&mut harness, "Door Tint R", "0.5");
    let session = &mut harness.state_mut().session;
    assert!(session.undo());
    assert!(session.undo());
    harness.run();
    assert_eq!(data(&harness, "Door"), door_type().default);

    assert!(harness.state_mut().session.play());
    harness.run();
    for label in ["Door Speed", "Door State", "Door Tint R", "Door Stops 1"] {
        assert!(is_disabled(&harness, label), "{label}");
    }
}

#[test]
fn req_editor_074_the_text_components_of_the_engine_have_the_same_fields() {
    let dir = TempDir::new().expect("temp dir");
    let root = game_project(&dir);
    let mut session = session_on_project(&dir, &root);
    let gate = id_of(&session, "Gate");
    assert!(session.add_component(gate, NewComponent::TextOnScreen));
    let mut harness = harness_of(EditorShell::new(session));

    assert_eq!(value(&harness, "Text On Screen Place"), "Top Left");
    // A long list scrolls: the items near its top are seen without scrolling.
    choose(&mut harness, "Text On Screen Place", "Top");
    choose(&mut harness, "Text On Screen Look Align", "Right");
    type_number(&mut harness, "Text On Screen Look Color G", "0.5");
    type_number(&mut harness, "Text On Screen Look Size", "48");

    let (world, gate, warnings) = spawn(&harness);
    assert!(warnings.is_empty(), "{warnings:?}");
    let text = world
        .get::<vibe_renderer::TextOnScreen>(gate)
        .expect("a text");
    assert_eq!(text.place, vibe_renderer::ScreenPlace::Top);
    assert_eq!(text.look.align, vibe_renderer::TextAlign::Right);
    assert_eq!(text.look.color[1], 0.5);
    assert_eq!(text.look.size, 48.0);
}

fn enter_colour(h: &mut Shell, name: &str, value: &str) {
    h.get_by_label(name).click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label(name).type_text(value);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

#[test]
fn req_editor_283_hex_bytes_and_linear_share_one_edit() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = shell_with_door(&dir);
    let steps = undo_count(&h);
    click(&mut h, "Door Tint picker");
    enter_colour(&mut h, "Hex", "80808080");
    let tint = door_of_game(&h).tint;
    assert!((tint[0] - 0.215_861).abs() < 0.000_001);
    assert!((tint[3] - 0.501_961).abs() < 0.000_001);
    enter_colour(&mut h, "sRGB G", "255");
    enter_colour(&mut h, "Linear A", "0");
    assert_eq!(door_of_game(&h).tint, [tint[0], 1.0, tint[2], 0.0]);
    assert_eq!(value(&h, "Hex"), "#80FF8000");
    enter_colour(&mut h, "Hex", "FF0000");
    assert_eq!(door_of_game(&h).tint, [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(undo_count(&h), steps + 1);
}

#[test]
fn req_editor_283_invalid_rgb_stays_open_and_escape_cancels() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = shell_with_door(&dir);
    let steps = undo_count(&h);
    click(&mut h, "Door Look Color picker");
    enter_colour(&mut h, "Hex", "#FF0000FF");
    h.get_by_label("Use six hex digits.");
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(undo_count(&h), steps);
    assert_eq!(door_of_game(&h).look.color, [0.5; 3]);
}

#[test]
fn req_editor_283_visual_choice_preserves_hidden_alpha() {
    let dir = TempDir::new().expect("temp dir");
    let mut h = shell_with_door(&dir);
    click(&mut h, "Door Tint picker");
    enter_colour(&mut h, "Hex", "#FF000000");
    h.get_by_label("Saturation and brightness").click();
    h.run();
    let tint = door_of_game(&h).tint;
    assert_eq!(tint[3], 0.);
    assert!(tint[0] > 0. && tint[0] < 1.);
    assert!(tint[1] > 0.);
}
