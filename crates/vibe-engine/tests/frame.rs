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
    assert!(has(Phase::Update, "fly_camera_system"), "{systems:?}");
    assert!(has(Phase::Draw, "render::setup"), "{systems:?}");
    assert_eq!(systems_of(&systems, Phase::Draw).len(), 1, "{systems:?}");
    assert!(has(Phase::Input, "drop_read_events"), "{systems:?}");
    assert_eq!(systems_of(&systems, Phase::Input).len(), 1, "{systems:?}");
    assert!(systems_of(&systems, Phase::Collect).is_empty());
}

#[test]
fn req_core_011_no_two_systems_of_the_engine_change_the_same_data_with_no_order() {
    let mut app = Game::new().plugin(FlyCameraPlugin).into_app();
    app.check_order(true);

    let unordered = app.unordered_systems();

    assert!(unordered.is_empty(), "{unordered:?}");
}
