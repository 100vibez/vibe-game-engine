//! REQ-EDITOR-299, criteria 2 and 3: a field of an asset in the Inspector takes the identity,
//! from its list and from a drop, and shows the path that the asset has now.

use std::time::{Duration, Instant};

use egui::{Event, Modifiers, PointerButton};
use serde_json::json;
use tempfile::TempDir;
use vibe_assets::{vmeta_path_for, AssetTypeId, IdentityName, VMeta};

use super::*;

const GATE: &str = "Content/gate.glb";
const FIELD: &str = "Door Model";

/// A shell whose `Gate` has a `Door`, in a project with a model. Gives the name of the model
/// with its identity.
fn shell_with_model(dir: &TempDir) -> (Shell, String) {
    let root = game_project(dir);
    let file = root.join(GATE);
    std::fs::write(&file, b"").expect("a model");
    let metadata = VMeta::generate(AssetTypeId::Mesh);
    metadata.save(vmeta_path_for(&file)).expect("a .vmeta");
    let mut session = session_on_project(dir, &root);
    let gate = id_of(&session, "Gate");
    assert!(session.add_game_component(gate, "Door"));
    let mut harness = harness_of(EditorShell::new(session));
    wait(&mut harness);
    let name = IdentityName::new(metadata.guid).with_hint(GATE);
    (harness, name.to_string())
}

/// Runs until the work in the background is done.
fn wait(harness: &mut Shell) {
    let start = Instant::now();
    while harness.state().session.background_work_runs() {
        assert!(start.elapsed() < Duration::from_secs(20), "the work ends");
        std::thread::sleep(Duration::from_millis(5));
        harness.step();
    }
    harness.run();
}

/// Drags the model from the Assets pane onto the field.
fn drop_the_model(harness: &mut Shell) {
    let from = harness.query_all_by_label("gate.glb");
    let tile = from.max_by(|a, b| a.rect().height().total_cmp(&b.rect().height()));
    let from = tile.expect("the tile of the model").rect().center();
    let to = harness.get_by_label(FIELD).rect().center();
    let press = |harness: &mut Shell, pos, pressed| {
        harness.hover_at(pos);
        harness.step();
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    };
    press(harness, from, true);
    for step in 1..=4_u8 {
        harness.hover_at(from.lerp(to, f32::from(step) / 4.0));
        harness.step();
    }
    press(harness, to, false);
    harness.run();
}

/// Criterion 2.
#[test]
fn req_editor_299_the_list_and_a_drop_on_a_field_write_the_identity() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, name) = shell_with_model(&dir);
    let from_the_list = |harness: &mut Shell| choose(harness, FIELD, GATE);
    for (way, take) in [
        ("the list", from_the_list as fn(&mut Shell)),
        ("a drop", drop_the_model),
    ] {
        let steps = undo_count(&harness);
        take(&mut harness);
        assert_eq!(data(&harness, "Door")["model"], json!(name), "{way}");
        assert_eq!(value(&harness, FIELD), "gate.glb", "{way}");
        assert_eq!(undo_count(&harness), steps + 1, "{way}");
        assert!(harness.state_mut().session.undo());
        harness.run();
        assert_eq!(data(&harness, "Door")["model"], json!(null), "{way}");
        assert_eq!(value(&harness, FIELD), "None", "{way}");
    }
}

/// Criterion 3: another program moved the model while it had the focus. The field shows where it
/// is once the window has the focus again, and says so when it is gone.
#[test]
fn req_editor_299_the_focus_of_the_window_has_the_identities_read_again() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, name) = shell_with_model(&dir);
    choose(&mut harness, FIELD, GATE);
    let project = harness.state().session.project.as_ref();
    let content = project.expect("a project").root.join("Content");
    for end in ["", ".vmeta"] {
        let file = |name: &str| content.join(format!("{name}{end}"));
        std::fs::rename(file("gate.glb"), file("portal.glb")).expect("moved");
    }
    harness.run();
    assert_eq!(
        value(&harness, FIELD),
        "gate.glb",
        "nothing told the editor"
    );

    harness.event(Event::WindowFocused(true));
    harness.step();
    wait(&mut harness);
    assert_eq!(value(&harness, FIELD), "portal.glb");
    assert_eq!(data(&harness, "Door")["model"], json!(name), "no change");

    std::fs::remove_file(content.join("portal.glb.vmeta")).expect("removed");
    harness.event(Event::WindowFocused(true));
    harness.step();
    wait(&mut harness);
    assert_eq!(value(&harness, FIELD), format!("Missing {GATE}"));
}
