//! The system has its order among those of the engine (REQ-CORE-011).

use vibe_core::Phase;
use vibe_physics_2d::PhysicsPlugin;

use super::super::TileCollidersPlugin;
use crate::Game;

#[test]
fn req_phys_029_the_colliders_of_tiles_are_made_after_the_assets_in_their_order() {
    let mut app = Game::new()
        .plugin(PhysicsPlugin)
        .plugin(TileCollidersPlugin)
        .into_app();
    app.check_order(true);

    let derive = app
        .systems()
        .into_iter()
        .find(|(phase, _)| *phase == Phase::Derive)
        .map(|(_, names)| names)
        .expect("the phase Derive");
    let at = |name: &str| derive.iter().position(|system| system.contains(name));
    let made = at("make_tile_colliders").expect("the system of the plugin");
    assert!(
        at("remove_unused").is_some_and(|removal| removal < made),
        "{derive:?}"
    );
    // The physics in 2D and in 3D have no order between them; nothing else is unordered.
    let unordered = app.unordered_systems();
    assert!(
        unordered
            .iter()
            .all(|(phase, _)| *phase == Phase::FixedStep),
        "{unordered:?}"
    );
}
