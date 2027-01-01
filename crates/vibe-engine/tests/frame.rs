//! The systems of the engine in the phases of the frame (REQ-CORE-010, REQ-CORE-011).

use vibe_engine::prelude::*;

fn systems_of(systems: &[(Phase, Vec<String>)], phase: Phase) -> &[String] {
    systems
        .iter()
        .find(|(found, _)| *found == phase)
        .map(|(_, names)| names.as_slice())
        .expect("every phase is in the list")
}

#[test]
fn req_core_010_the_systems_of_the_engine_are_in_their_phases() {
    let mut app = Game::new().plugin(FlyCameraPlugin).into_app();

    let systems = app.systems();

    let has = |phase, name: &str| {
        systems_of(&systems, phase)
            .iter()
            .any(|system| system.contains(name))
    };
    assert!(has(Phase::Derive, "propagate_transforms"), "{systems:?}");
    // REQ-PHYS-028: colliders made from models get their shapes after the assets are loaded.
    for system in [
        "load_assets",
        "note_model_colliders",
        "make_model_colliders",
    ] {
        assert!(has(Phase::Derive, system), "{system} in {systems:?}");
    }
    assert!(has(Phase::Update, "fly_camera_system"), "{systems:?}");
    assert!(has(Phase::Draw, "render::setup"), "{systems:?}");
    assert_eq!(systems_of(&systems, Phase::Draw).len(), 1, "{systems:?}");
    for system in [
        "advance_time",
        "drop_read_events",
        "note_camera_view",
        "note_resize",
        "follow_window",
        "write_keyboard",
        "take_menu_input",
        "free_cursor_for_menu",
    ] {
        assert!(has(Phase::Input, system), "{system} in {systems:?}");
    }
    // Resolve the load boundary before playback and recording set the frame length
    // for the clock (REQ-INPUT-020, REQ-INPUT-015, REQ-INPUT-013).
    let input = systems_of(&systems, Phase::Input);
    // What the gamepads did is sorted between the two, so that the recording that plays comes
    // after it and the one that is made has it (REQ-INPUT-021).
    let first = [
        "live::prepare",
        "gamepad_line::walk",
        "play_input",
        "record_input",
        "advance_time",
    ];
    for (place, name) in first.into_iter().enumerate() {
        assert!(input[place].contains(name), "{name} in {input:?}");
    }
    // The window is told about its cursor (REQ-INPUT-011).
    let collect = systems_of(&systems, Phase::Collect);
    assert_eq!(collect.len(), 1, "{systems:?}");
    assert!(collect[0].contains("tell_window"), "{systems:?}");
}

#[test]
fn req_core_011_no_two_systems_of_the_engine_change_the_same_data_with_no_order() {
    let mut app = Game::new().plugin(FlyCameraPlugin).into_app();
    app.check_order(true);

    let unordered = app.unordered_systems();

    assert!(unordered.is_empty(), "{unordered:?}");
}
