//! A shape that cannot be built creates no collider and is reported (REQ-PHYS-012).
#![cfg(feature = "3d")]

mod common;

use common::*;
use glam::Vec3;
use std::sync::{Mutex, MutexGuard, Once};
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};
use vibe_physics::prelude::*;

const PLACE: Vec3 = Vec3::new(5.0, 0.0, 0.0);

/// The warnings of the test that runs now.
static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The log is one for the process, so the tests of this file run one at a time.
static TURN: Mutex<()> = Mutex::new(());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() == log::Level::Warn
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let mut warnings = WARNINGS.lock().unwrap_or_else(|held| held.into_inner());
            warnings.push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Takes the turn of a test and empties the list of warnings.
fn turn() -> MutexGuard<'static, ()> {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Collect).expect("no other logger in this test program");
        log::set_max_level(log::LevelFilter::Warn);
    });
    let turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
    warnings();
    turn
}

/// The warnings since the last call.
fn warnings() -> Vec<String> {
    let mut warnings = WARNINGS.lock().unwrap_or_else(|held| held.into_inner());
    std::mem::take(&mut *warnings)
}

fn triangle() -> Vec<Vec3> {
    vec![Vec3::ZERO, Vec3::X, Vec3::Z]
}

/// The shapes of criteria 1 to 4, with the name of their variant.
fn shapes_that_cannot_be_built() -> Vec<(ColliderShape, &'static str)> {
    let hull = |points| ColliderShape::ConvexHull { points };
    let mesh = |vertices, indices| ColliderShape::TriMesh { vertices, indices };
    vec![
        (hull(Vec::new()), "ConvexHull"),
        (hull(vec![Vec3::ZERO, Vec3::X]), "ConvexHull"),
        (mesh(triangle(), Vec::new()), "TriMesh"),
        (mesh(triangle(), vec![[0, 1, 3]]), "TriMesh"),
        (mesh(Vec::new(), vec![[0, 1, 2]]), "TriMesh"),
    ]
}

fn spawn(app: &mut App, shape: ColliderShape) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(PLACE),
        RigidBodyType::Static,
        Collider::new(shape),
    ))
}

#[test]
fn req_phys_012_a_shape_that_cannot_be_built_gives_no_collider_and_one_warning() {
    let _turn = turn();
    for (shape, name) in shapes_that_cannot_be_built() {
        let mut app = app();
        let good = app
            .world_mut()
            .spawn((Transform::from_xyz(-5.0, 0.0, 0.0), Collider::sphere(0.5)));
        steps(&mut app, 1);
        let before = counts(&app);
        warnings();

        let entity = spawn(&mut app, shape);
        let other = app
            .world_mut()
            .spawn((Transform::from_xyz(0.0, 0.0, 9.0), Collider::sphere(0.5)));
        steps(&mut app, 3);

        // Criteria 1 to 4 and 6: no collider, and nothing for a ray to hit.
        assert_eq!(physics(&app).collider_handle(entity), None, "{name}");
        assert_eq!(hit_from_above(&app, PLACE), None, "{name}");
        // Criterion 7: the body, and the collider of another entity of the same update.
        assert!(physics(&app).body_handle(entity).is_some());
        assert!(physics(&app).collider_handle(other).is_some());
        assert!(physics(&app).collider_handle(good).is_some());
        assert_eq!(counts(&app), (before.0 + 1, before.1 + 1), "{name}");
        // Criterion 5: one warning in three steps, with the entity and the variant.
        let warnings = warnings();
        assert_eq!(warnings.len(), 1, "{name}: {warnings:?}");
        assert!(warnings[0].contains(&format!("{entity:?}")), "{warnings:?}");
        assert!(warnings[0].contains(name), "{warnings:?}");
    }
}

#[test]
fn req_phys_012_a_shape_that_can_be_built_replaces_one_that_cannot() {
    let _turn = turn();
    let mut app = app();
    let entity = spawn(&mut app, ColliderShape::ConvexHull { points: Vec::new() });
    steps(&mut app, 1);
    assert_eq!(physics(&app).collider_handle(entity), None);

    app.world_mut().insert(entity, Collider::sphere(0.5));
    steps(&mut app, 1);

    assert_eq!(
        collider(&app, entity).parent(),
        physics(&app).body_handle(entity)
    );
    assert_eq!(hit_from_above(&app, PLACE), Some(entity));
    assert_eq!(warnings().len(), 1);
}

#[test]
fn req_phys_012_a_collider_whose_shape_stops_being_buildable_is_removed() {
    let _turn = turn();
    let mut app = app();
    let entity = spawn(&mut app, ColliderShape::sphere(0.5));
    steps(&mut app, 1);
    assert_eq!(hit_from_above(&app, PLACE), Some(entity));

    let no_hull = ColliderShape::ConvexHull { points: Vec::new() };
    app.world_mut().insert(entity, Collider::new(no_hull));
    steps(&mut app, 2);

    assert_eq!(physics(&app).collider_handle(entity), None);
    assert_eq!(hit_from_above(&app, PLACE), None);
    assert_eq!(counts(&app), (1, 0));
    assert_eq!(warnings().len(), 1);
}

#[test]
fn req_phys_012_shapes_that_can_be_built_give_no_warning() {
    let _turn = turn();
    let mut app = app();
    let hull = ColliderShape::ConvexHull {
        points: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
    };
    let mesh = ColliderShape::TriMesh {
        vertices: triangle(),
        indices: vec![[0, 1, 2]],
    };
    let hull = spawn(&mut app, hull);
    let mesh = spawn(&mut app, mesh);

    steps(&mut app, 1);

    assert!(physics(&app).collider_handle(hull).is_some());
    assert!(physics(&app).collider_handle(mesh).is_some());
    assert_eq!(warnings(), Vec::<String>::new());
}
