//! The shape of a collider made from a model is cooked without holding up the frames, and
//! once for the entities that share it (REQ-PHYS-028).
//!
//! The tests run an app without a window, with frames of one fixed step. The models are
//! glTF files made in the test, in memory. The times are measured in the test, on the
//! machine that runs it, and printed.

mod model_files;

use std::sync::Arc;
use std::time::{Duration, Instant};

use model_files::*;
use vibe_engine::physics::CookedShape;
use vibe_engine::prelude::*;

const LARGE: &str = "models/large.gltf";
const SMALL: &str = "models/small.gltf";

/// A floor of 400 x 400 squares: 320 000 triangles and 160 801 vertices.
const CUTS: u32 = 400;

/// The time that cooking the mesh takes when it is done here, on the thread of the test.
fn cooked_here(mesh: &MeshData) -> Duration {
    let vertices: Vec<Vec3> = mesh.positions.iter().map(|at| Vec3::from(*at)).collect();
    let triangles: Vec<[u32; 3]> = mesh.indices.as_chunks::<3>().0.to_vec();
    let start = Instant::now();
    let cooked = CookedShape::triangles(vertices, triangles);
    let time = start.elapsed();
    assert!(cooked.is_ok());
    time
}

#[test]
fn req_phys_028_a_large_mesh_is_cooked_without_holding_up_a_frame() {
    let mesh = grid("Large", 100.0, CUTS, 0.0);
    let cooking = cooked_here(&mesh);
    let files = Files::default();
    files.write(LARGE, model(&[mesh], &[(0, [0.0; 3])]));
    let mut app = app(&files);
    // The scale makes physics copy the shape when it makes the collider, which it does on
    // the thread of the frame.
    let place = Transform::default().with_scale(Vec3::new(2.0, 1.0, 2.0));
    let floor = (place, Mesh::asset(LARGE), RigidBodyType::Static);
    let floor = app.world_mut().spawn((floor, Collider::model_trimesh()));

    let mut longest = Duration::ZERO;
    let mut frames = 0;
    while collider(&app, floor).is_none() {
        assert!(frames < 100_000, "the collider was not made");
        let start = Instant::now();
        app.update();
        longest = longest.max(start.elapsed());
        frames += 1;
        std::thread::sleep(Duration::from_micros(200));
    }

    eprintln!("cooking alone: {cooking:?}; longest of {frames} frames: {longest:?}");
    assert!(
        longest < cooking / 2,
        "{longest:?} is not under half of {cooking:?}"
    );
    let hit = hit_from_above(&app, 99.0, -99.0).map(|(entity, _)| entity);
    assert_eq!(hit, Some(floor), "the scaled floor reaches 100 m");
}

#[test]
fn req_phys_028_entities_with_the_same_model_share_one_shape() {
    let files = Files::default();
    files.write(SMALL, model(&[cuboid("Small", [0.5; 3])], &[(0, [0.0; 3])]));
    let mut app = app(&files);
    let floors: Vec<_> = (0..3)
        .map(|index| {
            let place = Transform::from_xyz(index as f32 * 2.0, 0.0, 0.0);
            let floor = (place, Mesh::asset(SMALL), RigidBodyType::Static);
            app.world_mut().spawn((floor, Collider::model_trimesh()))
        })
        .collect();
    let hull = (Transform::from_xyz(10.0, 0.0, 0.0), Mesh::asset(SMALL));
    let hull = app.world_mut().spawn((hull, Collider::model_convex_hull()));

    settle(&mut app);

    let data = |entity| {
        let collider = collider(&app, entity).expect("a collider");
        Arc::clone(&collider.shared_shape().0)
    };
    let first = data(floors[0]);
    for floor in &floors[1..] {
        assert!(
            Arc::ptr_eq(&first, &data(*floor)),
            "the floors share one shape"
        );
    }
    assert!(
        !Arc::ptr_eq(&first, &data(hull)),
        "the hull is a shape of its own"
    );
}
