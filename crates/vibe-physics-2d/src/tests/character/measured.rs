//! How the ground is measured in 2D, by the code that both controllers share (REQ-PHYS-030;
//! REQ-PHYS-022, criterion 4; issue #1418).

use super::*;

const SKIN: f32 = 0.02;
/// How far from its skin a character may rest: 0.1 mm, and 2 µm for the rounding.
const BAND: f32 = 1.02e-4;

/// Puts a character at `at`, gives it 80 steps to settle, and checks that it is grounded and
/// still in the next eight. Gives its place.
fn settles(app: &mut App, collider: Collider, at: Transform) -> Vec2 {
    steps(app, 1);
    let walker = app.world_mut().spawn((
        at,
        RigidBodyType::KinematicPositionBased,
        collider,
        CharacterController::default(),
        CharacterMotion::default(),
    ));
    steps(app, 80);
    let path = track(app, walker, 8);
    let is_grounded = state(app, walker).grounded;
    app.world_mut().despawn(walker);
    assert!(is_grounded, "from {}: {path:?}", at.position);
    assert!(path.iter().all(|place| *place == path[0]), "{path:?}");
    path[0]
}

#[test]
fn req_phys_030_a_round_character_deep_in_the_ground_comes_out() {
    let mut app = super::super::app();
    floor(&mut app);
    let shapes = [
        (Collider::capsule(HALF_HEIGHT, RADIUS), STANDING),
        (Collider::circle(0.4), 0.42),
    ];
    for (collider, rest) in shapes {
        for depth in [0.05, 0.3, 0.32, 0.33, 0.35, 0.42, 0.43, 0.5, 0.92] {
            let at = Transform::from_xyz(0.3, rest - depth, 0.0);
            let off = settles(&mut app, collider.clone(), at).y - rest;
            assert!(off.abs() <= BAND, "from {depth} m: {off}");
        }
    }
}

#[test]
fn req_phys_030_a_capsule_deep_in_a_ramp_comes_out() {
    let mut app = super::super::app();
    ramp(&mut app, 30.0);
    let rest = on_ramp(30.0, 3.0);
    let normal = Vec2::new(-0.5, f32::sqrt(0.75));
    for depth in [0.05, 0.3, 0.35, 0.5, 0.92] {
        let at = Transform::from_position((rest - Vec2::Y * depth).extend(0.0));
        let place = settles(&mut app, Collider::capsule(HALF_HEIGHT, RADIUS), at);
        let off = (place - rest).dot(normal);
        assert!(off.abs() <= BAND, "from {depth} m: {off}");
    }
}

// A capsule that lies on its side has its round bottom along all of its length.
#[test]
fn req_phys_030_a_capsule_that_lies_rests_at_its_radius() {
    let mut app = super::super::app();
    floor(&mut app);
    for degrees in [90.0_f32, 60.0] {
        let turn = Quat::from_rotation_z(degrees.to_radians());
        let rest = HALF_HEIGHT * degrees.to_radians().cos() + RADIUS + SKIN;
        for over in [0.0, 0.2] {
            let at = Transform::from_xyz(0.3, rest + over, 0.0).with_rotation(turn);
            let collider = Collider::capsule(HALF_HEIGHT, RADIUS);
            let off = settles(&mut app, collider, at).y - rest;
            assert!(off.abs() <= BAND, "{degrees}° from {over} m over it: {off}");
        }
    }
}

// Support ends where the contact with a rim is steeper than 5 %: 0.4 mm before this capsule and
// its skin have left the deck.
#[test]
fn req_phys_030_a_rim_holds_a_character_until_its_contact_is_steep() {
    let mut app = super::super::app();
    let deck = block(&mut app, Vec2::ZERO, Vec2::new(1.0, 0.1));
    for down in [0.27, 0.29] {
        for (inside, holds) in [(0.002, true), (0.0007, true), (0.0003, false), (0.0, false)] {
            let stands = Vec2::new(0.0, 0.1 + STANDING);
            let walker = character(&mut app, stands);
            steps(&mut app, 10);
            let at = stands + Vec2::new(1.0 + RADIUS + SKIN - inside, -down);
            let transform = app.world_mut().get_mut::<Transform>(walker);
            transform.expect("a character").position = at.extend(0.0);
            steps(&mut app, 1);
            let state = state(&app, walker);
            app.world_mut().despawn(walker);
            let what = format!("{inside} m inside, {down} m down: {state:?}");
            assert_eq!(state.ground, holds.then_some(deck), "{what}");
        }
    }
}
