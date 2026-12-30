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
        [-1.929_016_1, -0.430_267_33, 1.361_999_5],
        [-1.710_174_6, -0.430_267_33, 1.866_577_1],
        [-1.710_174_6, 1.399_734_5, 1.866_577_1],
        [-1.929_016_1, 1.399_734_5, 1.361_999_5],
    ],
    [
        [-0.992_889_4, -0.448_432_92, 0.953_094_5],
        [-0.771_423_34, -0.448_432_92, 1.456_543],
        [-0.771_423_34, 1.381_568_9, 1.456_543],
        [-0.992_889_4, 1.381_568_9, 0.953_094_5],
    ],
    [
        [-0.059_020_996, -0.467_735_3, 0.539_398_2],
        [0.165_039_06, -0.467_735_3, 1.041_717_5],
        [0.165_039_06, 1.362_266_5, 1.041_717_5],
        [-0.059_020_996, 1.362_266_5, 0.539_398_2],
    ],
    [
        [0.872_558_6, -0.488_166_8, 0.121_002_2],
        [1.099_182_1, -0.488_166_8, 0.622_161_87],
        [1.099_182_1, 1.341_835, 0.622_161_87],
        [0.872_558_6, 1.341_835, 0.121_002_2],
    ],
    [
        [1.801_849_4, -0.509_727_5, -0.302_063],
        [2.031_005_9, -0.509_727_5, 0.197_906_5],
        [2.031_005_9, 1.320_274_4, 0.197_906_5],
        [1.801_849_4, 1.320_274_4, -0.302_063],
    ],
    [
        [2.728_820_8, -0.532_409_67, -0.729_766_85],
        [2.960_479_7, -0.532_409_67, -0.230_926_51],
        [2.960_479_7, 1.297_592_2, -0.230_926_51],
        [2.728_820_8, 1.297_592_2, -0.729_766_85],
    ],
    [
        [3.653_503_4, -0.556_190_5, -1.162_048_3],
        [3.887_664_8, -0.556_190_5, -0.664_367_7],
        [3.887_664_8, 1.273_803_7, -0.664_367_7],
        [3.653_503_4, 1.273_803_7, -1.162_048_3],
    ],
    [
        [4.575_897, -0.581_092_83, -1.598_846_4],
        [4.812_5, -0.581_092_83, -1.102_356],
        [4.812_5, 1.248_909, -1.102_356],
        [4.575_897, 1.248_909, -1.598_846_4],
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
