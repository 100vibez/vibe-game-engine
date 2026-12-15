//! A convex polygon without points creates no collider and is reported (REQ-PHYS-007,
//! criterion 5: criteria 1, 5, 6, 7 and 8 of REQ-PHYS-012), and so does a collider of no
//! segments (REQ-PHYS-029, criterion 7).

use std::sync::{Mutex, MutexGuard, Once};

use glam::Vec2;
use vibe_core::ecs::Entity;
use vibe_core::{App, Transform};

use super::{app, counts, hit_from_above, physics, steps};
use crate::{Collider, ColliderShape, RigidBodyType};

const PLACE: Vec2 = Vec2::new(5.0, 0.0);

/// The warnings of the test that runs now.
static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The log is one for the process, so the tests that read it run one at a time.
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

fn no_points() -> ColliderShape {
    ColliderShape::ConvexPolygon { points: Vec::new() }
}

/// Polygons that cannot be built: the one of criterion 5, and two more that the library
/// cannot make a polygon of either.
fn polygons_that_cannot_be_built() -> Vec<ColliderShape> {
    let polygon = |points| ColliderShape::ConvexPolygon { points };
    vec![
        no_points(),
        polygon(vec![Vec2::ZERO, Vec2::X]),
        polygon(vec![Vec2::ZERO, Vec2::X, Vec2::X * 2.0]),
    ]
}

fn spawn(app: &mut App, shape: ColliderShape) -> Entity {
    app.world_mut().spawn((
        Transform::from_xyz(PLACE.x, PLACE.y, 0.0),
        RigidBodyType::Static,
        Collider::new(shape),
    ))
}

#[test]
fn req_phys_007_a_polygon_without_points_gives_no_collider_and_one_warning() {
    let _turn = turn();
    for shape in polygons_that_cannot_be_built() {
        let name = format!("{shape:?}");
        let mut app = app();
        let good = app
            .world_mut()
            .spawn((Transform::from_xyz(-5.0, 0.0, 0.0), Collider::circle(0.5)));
        steps(&mut app, 1);
        let before = counts(&app);
        warnings();

        let entity = spawn(&mut app, shape);
        let other = app
            .world_mut()
            .spawn((Transform::from_xyz(0.0, 9.0, 0.0), Collider::circle(0.5)));
        steps(&mut app, 3);

        // Criteria 1 and 6: no collider, and nothing for a ray to hit.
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
        assert!(warnings[0].contains("ConvexPolygon"), "{warnings:?}");
    }
}

#[test]
fn req_phys_007_a_polygon_with_points_replaces_one_without() {
    let _turn = turn();
    let mut app = app();
    let entity = spawn(&mut app, no_points());
    steps(&mut app, 1);
    assert_eq!(physics(&app).collider_handle(entity), None);

    // Criterion 8: a triangle can be built.
    let points = vec![
        Vec2::new(-0.5, -0.5),
        Vec2::new(0.5, -0.5),
        Vec2::new(0.0, 0.5),
    ];
    let triangle = ColliderShape::ConvexPolygon { points };
    app.world_mut().insert(entity, Collider::new(triangle));
    steps(&mut app, 1);

    let physics = physics(&app);
    let collider = physics.collider_handle(entity).expect("a collider now");
    let parent = physics.colliders().get(collider).and_then(|c| c.parent());
    assert_eq!(parent, physics.body_handle(entity));
    assert_eq!(hit_from_above(&app, PLACE), Some(entity));
    assert_eq!(warnings().len(), 1);
}

#[test]
fn req_phys_029_no_segments_give_no_collider_and_one_warning() {
    let _turn = turn();
    let mut app = app();
    let none = ColliderShape::Segments {
        segments: Vec::new(),
    };
    let entity = spawn(&mut app, none);
    steps(&mut app, 3);

    assert_eq!(physics(&app).collider_handle(entity), None);
    assert_eq!(hit_from_above(&app, PLACE), None);
    let warnings = warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("Segments"), "{warnings:?}");
}
