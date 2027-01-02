//! A kart beside a wall, and the walls and banks that the tests of the vehicle put there.
#![allow(dead_code)]

use glam::Vec3;
use vibe_core::Transform;
use vibe_physics::prelude::*;

use crate::common::*;
use crate::kart::*;

/// A kart whose wheels stand 0.1 m further out: the tyres on the right reach to x = 1.01 and
/// 1.03 m, and the shell still ends at 0.8 m.
pub fn wide() -> Vehicle {
    let mut tune = tune();
    for wheel in &mut tune.wheels {
        wheel.centre.x += 0.1 * wheel.centre.x.signum();
    }
    tune
}

/// What a kart did beside a wall.
#[derive(Debug)]
pub struct Seen {
    /// The largest load of a wheel, in N.
    pub most: f32,
    /// The least load of a wheel after the first half second, in N.
    pub least: f32,
    /// The least height of the normal of the ground of a wheel.
    pub upright: f32,
    /// How far the body rose and how far it fell, in m.
    pub height: (f32, f32),
    /// In how many of the steps all four wheels stood on the road.
    pub on_the_road: u32,
}

/// A kart with `tune` rolls for `count` steps at `speed` along a wall that stands at
/// x = 0.85 m, on a road.
pub fn beside_a_wall(wall: Collider, tune: Vehicle, speed: f32, count: u32) -> Seen {
    let mut app = app();
    let road = road(&mut app, Vec3::ZERO);
    app.world_mut().spawn((Transform::IDENTITY, wall));
    steps(&mut app, 1);
    let entity = kart_with(&mut app, Transform::from_xyz(0.0, 0.0, 0.6), tune);
    let forward = Velocity::linear(Vec3::NEG_Z * speed);
    app.world_mut().insert(entity, forward);
    let given = app
        .world()
        .get::<Vehicle>(entity)
        .map(|kart| kart.wheels.len());
    let mut seen = Seen {
        most: 0.0,
        least: f32::MAX,
        upright: 1.0,
        height: (0.0, 0.0),
        on_the_road: 0,
    };
    for step in 0..count {
        steps(&mut app, 1);
        let wheels = &state(&app, entity).wheels;
        assert_eq!(Some(wheels.len()), given, "wheels seen in step {step}");
        for wheel in wheels {
            seen.most = seen.most.max(wheel.load);
            if step >= 30 {
                seen.least = seen.least.min(wheel.load);
            }
            if wheel.ground.is_some() {
                seen.upright = seen.upright.min(wheel.normal.y);
            }
        }
        if wheels.iter().all(|wheel| wheel.ground == Some(road)) {
            seen.on_the_road += 1;
        }
        let height = body_position(&app, entity).y;
        seen.height = (seen.height.0.max(height), seen.height.1.min(height));
    }
    seen
}

/// A strip of triangles 40 m long in the plane x = 0.85 m, between two heights: its front
/// looks toward the kart (-x) or away from it.
pub fn strip(low: f32, high: f32, toward_the_kart: bool) -> Collider {
    let mut vertices = Vec::new();
    for column in 0..=40 {
        let z = 10.0 - column as f32;
        vertices.extend([Vec3::new(0.85, low, z), Vec3::new(0.85, high, z)]);
    }
    let mut indices = Vec::new();
    for column in 0..40 {
        let near = 2 * column;
        let cell = [[near, near + 1, near + 3], [near, near + 3, near + 2]];
        indices.extend(cell.map(|[a, b, c]| {
            if toward_the_kart {
                [a, b, c]
            } else {
                [a, c, b]
            }
        }));
    }
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

/// A bank beside the kart: one face of two triangles from x = 0.82 to 1.42 m and 40 m long,
/// that rises away from the kart by `degrees` (falls, when negative) and goes through the
/// point `through`, given as (x, y). Its front looks up: toward the kart when it rises.
pub fn bank(degrees: f32, through: (f32, f32)) -> Collider {
    bank_from(10.0, degrees, through)
}

/// The same bank from `start` on along z, to -30 m: from 0 on only the front wheel on the
/// right is over it.
pub fn bank_from(start: f32, degrees: f32, through: (f32, f32)) -> Collider {
    let rise = degrees.to_radians().tan();
    let corners = [
        (0.82_f32, start),
        (1.42, start),
        (1.42, -30.0),
        (0.82, -30.0),
    ];
    let vertices = corners
        .map(|(x, z)| Vec3::new(x, through.1 + (x - through.0) * rise, z))
        .to_vec();
    let indices = vec![[0, 1, 2], [0, 2, 3]];
    Collider::new(ColliderShape::TriMesh { vertices, indices })
}

/// A point that a bank of `degrees` goes through so that it is `away` m from the middle of
/// the tyre of the front wheel on the right of the kart, when that middle is `height` m over
/// the road: the point of the bank that is nearest to it.
pub fn nearest_to_the_tyre(degrees: f32, height: f32, away: f32) -> (f32, f32) {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    (0.61 + away * sine, height - away * cosine)
}
