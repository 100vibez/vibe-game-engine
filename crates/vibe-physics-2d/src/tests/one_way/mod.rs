//! Colliders that are solid from one side only (REQ-PHYS-031): dynamic bodies here, and
//! characters in `character.rs`.

mod character;

use glam::{Quat, Vec2};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};

use super::{app, app_without_gravity, steps};
use crate::{Collider, ColliderShape, OneWay, PassOneWay, RigidBodyType, Velocity};

/// Half the side of the test box.
const HALF: f32 = 0.25;

/// A static platform, solid from above, with its centre and half-extents.
fn platform(app: &mut App, centre: Vec2, half: Vec2) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(centre.extend(0.0)),
        RigidBodyType::Static,
        Collider::cuboid(half.x, half.y),
        OneWay::default(),
    ))
}

/// A line from x = -3 to 3 at height `y`, solid from above, as a tile layer makes.
fn line(app: &mut App, y: f32) -> Entity {
    let segments = vec![[Vec2::new(-3.0, y), Vec2::new(3.0, y)]];
    app.world_mut().spawn((
        Transform::IDENTITY,
        Collider::new(ColliderShape::Segments { segments }),
        OneWay::default(),
    ))
}

/// A dynamic box of 0.5 × 0.5 at `at` with a velocity.
fn moving_box(app: &mut App, at: Vec2, velocity: Vec2) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(at.extend(0.0)),
        RigidBodyType::Dynamic,
        Collider::cuboid(HALF, HALF),
        Velocity::new(velocity, 0.0),
    ))
}

/// Where an entity is in the plane.
fn place(app: &App, entity: Entity) -> Vec2 {
    let transform = app.world().get::<Transform>(entity);
    transform.expect("the entity is there").position.truncate()
}

/// Runs `count` steps, and gives the place of the entity after each.
fn track(app: &mut App, entity: Entity, count: u32) -> Vec<Vec2> {
    (0..count)
        .map(|_| {
            steps(app, 1);
            place(app, entity)
        })
        .collect()
}

/// The path of a box that falls from 2 m onto a platform 0.2 thick whose top is at 0.1,
/// one-way or not.
fn landing(one_way: bool) -> Vec<Vec2> {
    let mut app = app();
    let platform = platform(&mut app, Vec2::ZERO, Vec2::new(2.0, 0.1));
    if !one_way {
        app.world_mut().remove::<OneWay>(platform);
    }
    let body = moving_box(&mut app, Vec2::new(0.0, 2.0), Vec2::ZERO);
    track(&mut app, body, 120)
}

#[test]
fn req_phys_031_a_body_lands_on_a_one_way_platform_from_above() {
    // As on a platform that is solid from every side: the solver lets it sink in a little
    // in the step in which it lands.
    let one_way = landing(true);
    let solid = landing(false);

    for (at, expected) in one_way.iter().zip(&solid) {
        assert!(at.abs_diff_eq(*expected, 1.0e-3), "{at} {expected}");
    }
    assert!(
        (one_way[119].y - 0.1 - HALF).abs() < 0.01,
        "{}",
        one_way[119]
    );
}

#[test]
fn req_phys_031_a_body_passes_through_from_below_and_lands_on_top() {
    let mut app = app();
    platform(&mut app, Vec2::ZERO, Vec2::new(2.0, 0.1));
    // Thrown up from 1 m under the platform at 8 m/s: it rises to about 2.3 m.
    let body = moving_box(&mut app, Vec2::new(0.0, -1.0), Vec2::new(0.0, 8.0));

    let path = track(&mut app, body, 150);

    let top = path.iter().map(|at| at.y).fold(f32::MIN, f32::max);
    assert!(top > 2.0, "{top}");
    assert!((path[149].y - 0.1 - HALF).abs() < 0.01, "{}", path[149]);
}

#[test]
fn req_phys_031_a_body_passes_through_from_the_side() {
    let mut app = app_without_gravity();
    platform(&mut app, Vec2::ZERO, Vec2::new(1.0, 0.5));
    let body = moving_box(&mut app, Vec2::new(-3.0, 0.0), Vec2::new(4.0, 0.0));

    steps(&mut app, 120);

    let at = place(&app, body);
    assert!((at.x - 5.0).abs() < 0.05, "{at}");
    assert!(at.y.abs() < 0.01, "{at}");
}

#[test]
fn req_phys_031_a_fast_body_is_held_from_above_and_passes_from_below() {
    for speed in [50.0, 200.0] {
        // Falling: onto a box 0.2 thick and onto a line of segments.
        let mut app = app();
        platform(&mut app, Vec2::new(-5.0, 0.0), Vec2::new(2.0, 0.1));
        line(&mut app, 0.1);
        let onto_box = moving_box(&mut app, Vec2::new(-5.0, 20.0), Vec2::new(0.0, -speed));
        let onto_line = moving_box(&mut app, Vec2::new(0.0, 20.0), Vec2::new(0.0, -speed));
        steps(&mut app, 120);
        for body in [onto_box, onto_line] {
            let at = place(&app, body);
            assert!((at.y - 0.1 - HALF).abs() < 0.01, "{speed}: {at}");
        }

        // Rising: through both, as a box beside them that meets nothing.
        let mut app = app_without_gravity();
        platform(&mut app, Vec2::new(-5.0, 0.0), Vec2::new(2.0, 0.1));
        line(&mut app, 0.1);
        let through_box = moving_box(&mut app, Vec2::new(-5.0, -5.0), Vec2::new(0.0, speed));
        let through_line = moving_box(&mut app, Vec2::new(0.0, -5.0), Vec2::new(0.0, speed));
        let free = moving_box(&mut app, Vec2::new(5.0, -5.0), Vec2::new(0.0, speed));
        steps(&mut app, 12);
        let expected = place(&app, free).y;
        assert!(expected > 1.0, "{speed}: {expected}");
        for body in [through_box, through_line] {
            let at = place(&app, body);
            assert!((at.y - expected).abs() < 1.0e-3, "{speed}: {at}");
        }
    }
}

#[test]
fn req_phys_031_a_body_with_pass_one_way_drops_through_and_goes_on_without_it() {
    let mut app = app();
    platform(&mut app, Vec2::ZERO, Vec2::new(2.0, 0.1));
    // A floor whose top is at y = -3.
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -3.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(5.0, 0.5),
    ));
    let body = moving_box(&mut app, Vec2::new(0.0, 0.1 + HALF), Vec2::ZERO);
    steps(&mut app, 30);
    assert!((place(&app, body).y - 0.1 - HALF).abs() < 0.01);

    app.world_mut().insert(body, PassOneWay);
    steps(&mut app, 6);
    app.world_mut().remove::<PassOneWay>(body);
    steps(&mut app, 90);

    let at = place(&app, body);
    assert!((at.y + 3.0 - HALF).abs() < 0.01, "{at}");
}

/// Where a box ends up that moves at 4 m/s along `direction` from 3 m before a wall 1 m
/// thick at the origin, that is one-way by `side` and turned by `angle` about z.
fn against_a_wall(side: OneWay, angle: f32, direction: Vec2) -> Vec2 {
    let mut app = app_without_gravity();
    let turned = Quat::from_rotation_z(angle);
    app.world_mut().spawn((
        Transform::IDENTITY.with_rotation(turned),
        RigidBodyType::Static,
        Collider::cuboid(0.5, 0.5),
        side,
    ));
    let body = moving_box(&mut app, -direction * 3.0, direction * 4.0);
    steps(&mut app, 120);
    place(&app, body)
}

#[test]
fn req_phys_031_the_normal_says_the_solid_side_and_turns_with_the_entity() {
    let right = OneWay::new(Vec2::X);
    // Solid from the right: a box from the right stops at it, one from the left passes.
    let from_right = against_a_wall(right, 0.0, Vec2::NEG_X);
    assert!((from_right.x - 0.5 - HALF).abs() < 0.02, "{from_right}");
    let from_left = against_a_wall(right, 0.0, Vec2::X);
    assert!(from_left.x > 4.9, "{from_left}");
    // +Y turned by a quarter turn is -X: solid from the left.
    let quarter = std::f32::consts::FRAC_PI_2;
    let turned = against_a_wall(OneWay::default(), quarter, Vec2::X);
    assert!((turned.x + 0.5 + HALF).abs() < 0.02, "{turned}");
}
