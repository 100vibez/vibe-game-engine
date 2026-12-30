//! A wall of triangles that has a top, and the box of a car that slides along it
//! (REQ-PHYS-047, issue #1725).
#![allow(dead_code)]

use glam::{Quat, Vec3};
use vibe_core::Transform;
use vibe_physics::prelude::*;
use vibe_physics::CookedShape;

use crate::common::*;

/// Eight rings of a wall 0.55 m thick and 1.83 m high that bends by 0.3 degrees a metre: the
/// corners of each ring in the order face bottom, back bottom, back top, face top. Taken
/// from the retaining wall of a route on which a car was stopped at a seam of its face.
pub const RINGS: [[[f32; 3]; 4]; 8] = [
    [
        [-1.9290161, -0.43026733, 1.3619995],
        [-1.7101746, -0.43026733, 1.8665771],
        [-1.7101746, 1.3997345, 1.8665771],
        [-1.9290161, 1.3997345, 1.3619995],
    ],
    [
        [-0.9928894, -0.44843292, 0.9530945],
        [-0.77142334, -0.44843292, 1.456543],
        [-0.77142334, 1.3815689, 1.456543],
        [-0.9928894, 1.3815689, 0.9530945],
    ],
    [
        [-0.059020996, -0.4677353, 0.5393982],
        [0.16503906, -0.4677353, 1.0417175],
        [0.16503906, 1.3622665, 1.0417175],
        [-0.059020996, 1.3622665, 0.5393982],
    ],
    [
        [0.8725586, -0.4881668, 0.1210022],
        [1.0991821, -0.4881668, 0.62216187],
        [1.0991821, 1.341835, 0.62216187],
        [0.8725586, 1.341835, 0.1210022],
    ],
    [
        [1.8018494, -0.5097275, -0.302063],
        [2.0310059, -0.5097275, 0.1979065],
        [2.0310059, 1.3202744, 0.1979065],
        [1.8018494, 1.3202744, -0.302063],
    ],
    [
        [2.7288208, -0.53240967, -0.72976685],
        [2.9604797, -0.53240967, -0.23092651],
        [2.9604797, 1.2975922, -0.23092651],
        [2.7288208, 1.2975922, -0.72976685],
    ],
    [
        [3.6535034, -0.5561905, -1.1620483],
        [3.8876648, -0.5561905, -0.6643677],
        [3.8876648, 1.2738037, -0.6643677],
        [3.6535034, 1.2738037, -1.1620483],
    ],
    [
        [4.575897, -0.58109283, -1.5988464],
        [4.8125, -0.58109283, -1.102356],
        [4.8125, 1.248909, -1.102356],
        [4.575897, 1.248909, -1.5988464],
    ],
];

/// The corners and the triangles of a mesh.
pub type Mesh = (Vec<Vec3>, Vec<[u32; 3]>);

/// The wall: all four sides of the tube, or only the sides named (0 bottom, 1 back, 2 top,
/// 3 the face that the box slides along).
pub fn tube(sides: &[u32]) -> Mesh {
    let vertices = RINGS.iter().flatten().map(|at| Vec3::from(*at)).collect();
    let mut indices = Vec::new();
    for ring in 0..7 {
        let (a, b) = (4 * ring, 4 * ring + 4);
        for &side in sides {
            let next = (side + 1) % 4;
            indices.push([b + next, a + next, a + side]);
            indices.push([b + side, b + next, a + side]);
        }
    }
    (vertices, indices)
}

/// The face of the wall with a strip 0.55 m wide at its top and one at its bottom, each
/// folded back from the plane of the face by `degrees`: 90 is the top of the real wall.
pub fn folded(degrees: f32) -> Mesh {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut vertices = Vec::new();
    for ring in RINGS {
        let [low, back_low, _, high] = ring.map(Vec3::from);
        let back = (back_low - low).normalize();
        let up = (high - low).normalize();
        vertices.extend([
            low - (up * cos - back * sin) * 0.55,
            low,
            high,
            high + (up * cos + back * sin) * 0.55,
        ]);
    }
    let mut indices = Vec::new();
    for ring in 0..7 {
        let (a, b) = (4 * ring, 4 * ring + 4);
        for side in 0..3 {
            // The same winding as the face of the tube (from corner 3 to corner 0 there).
            indices.push([b + side, a + side, a + side + 1]);
            indices.push([b + side + 1, b + side, a + side + 1]);
        }
    }
    (vertices, indices)
}

/// A collider of the triangles, cooked as the triangles of a model are.
pub fn cooked((vertices, indices): Mesh) -> Collider {
    let mut collider = Collider::model_trimesh();
    let shape = CookedShape::triangles(vertices, indices).expect("the mesh has triangles");
    let (model, _) = collider
        .shape
        .model_shape_mut()
        .expect("a shape of a model");
    model.set_cooked(shape);
    collider
}

/// The shell of a car of 1,425 kg: a box of 2.2 by 1.1 by 4.4 m.
pub fn shell() -> (Collider, BodyMass) {
    let shell = Collider::cuboid(1.104, 0.546, 2.180_5)
        .with_local_pose(Vec3::new(0.0, 0.666, -0.257_5), Vec3::ZERO);
    let mass = BodyMass::new(1425.0, Vec3::new(2589.0, 2892.0, 628.0))
        .with_centre(Vec3::new(0.0, 0.46, 0.189));
    (shell, mass)
}

/// The shell of the car slides along the face of the wall at 10.4 m/s, its right front
/// corner at the fifth ring. `leaning` is the attitude that it had on the route, nose down
/// by 1.1 degrees and rolled by 0.4; without it the box is level. Returns the speed that it
/// lost in three steps, in m/s.
pub fn lost(wall: Collider, leaning: bool) -> f32 {
    let mut app = app();
    app.world_mut().spawn((Transform::default(), wall));
    steps(&mut app, 1);
    let turned = Quat::from_xyzw(-0.006_415_493, -0.546_751_4, -0.007_878_799, 0.837_233_36);
    let level = Quat::from_rotation_y(-1.156_95);
    let pose = Transform::from_xyz(-0.904_998_8, -0.140_335_08, -0.308_868_4)
        .with_rotation(if leaning { turned } else { level });
    let velocity = Vec3::new(9.532_229, -0.195_738_14, -4.158_015_3);
    let (shell, mass) = shell();
    let car = (
        pose,
        RigidBodyType::Dynamic,
        shell,
        mass,
        Velocity::linear(velocity),
    );
    let entity = app.world_mut().spawn(car);
    steps(&mut app, 3);
    velocity.length() - body(&app, entity).linvel().length()
}

/// A body of a shape goes at a speed straight into the face of the closed tube, `over` m
/// over its top edge (negative: under it), from `from` m before the face, with continuous
/// collision or not. Returns how far behind the face it is after half a second, in m
/// (negative: before the face).
pub fn through(
    wall: Mesh,
    shape: Collider,
    (speed, from, over): (f32, f32, f32),
    ccd: bool,
) -> f32 {
    let mut app = app_without_gravity();
    app.world_mut().spawn((Transform::default(), cooked(wall)));
    steps(&mut app, 1);
    let [low, back_low, _, high] = RINGS[3].map(Vec3::from);
    let [_, _, _, next] = RINGS[4].map(Vec3::from);
    let inward = (back_low - low).normalize();
    let edge = (high + next) / 2.0 + Vec3::Y * over;
    let start = edge - inward * from;
    let body = (
        Transform::from_position(start),
        RigidBodyType::Dynamic,
        shape,
        Velocity::linear(inward * speed),
    );
    let entity = app.world_mut().spawn(body);
    if ccd {
        app.world_mut().insert(entity, Ccd::Enabled);
    }
    steps(&mut app, 30);
    (body_position(&app, entity) - edge).dot(inward)
}
