//! Colliders whose shape is made from the meshes of a model (REQ-PHYS-025), and that follow
//! the scale of their entity (REQ-PHYS-026).
//!
//! The tests run an app without a window, with frames of one fixed step. The models are
//! glTF files made in the test, in memory.

mod model_files;

use model_files::*;
use serde_json::json;
use vibe_engine::component_registry;
use vibe_engine::ecs::Entity;
use vibe_engine::physics::{MeshOfModel, ModelShape};
use vibe_engine::prelude::*;

const FLOOR: &str = "models/floor.gltf";
const CRATE: &str = "models/crate.gltf";
const STEPS: &str = "models/steps.gltf";
const PYRAMID: &str = "models/pyramid.gltf";
const LEVEL: &str = "models/level.gltf";

/// The models of the tests.
fn files() -> Files {
    let files = Files::default();
    files.write(
        FLOOR,
        model(&[grid("Floor", 1.0, 8, 0.0)], &[(0, [0.0; 3])]),
    );
    let crate_mesh = cuboid("Crate", [1.0, 0.25, 0.5]);
    files.write(CRATE, model(&[crate_mesh], &[(0, [0.0; 3])]));
    // Two squares side by side: one at the height 0 around x = 0.5, one at the height 1
    // around x = 1.5.
    let low = grid("Low", 1.0, 1, 0.0);
    let high = grid("High", 1.0, 1, 1.0);
    files.write(
        STEPS,
        model(&[low, high], &[(0, [0.5, 0.0, 0.0]), (1, [1.5, 0.0, 0.0])]),
    );
    files.write(PYRAMID, model(&[pyramid()], &[(0, [0.0; 3])]));
    // A floor at the origin, a pillar that a node puts at x = 5, and a block that no node
    // places.
    let level = [
        grid("Floor", 2.0, 2, 0.0),
        cuboid("Pillar", [0.5, 1.0, 0.5]),
        cuboid("Block", [0.5, 3.0, 0.5]),
    ];
    files.write(LEVEL, model(&level, &[(0, [0.0; 3]), (1, [5.0, 1.0, 0.0])]));
    files
}

/// A pyramid on a square from -1 to 1 at the height 0, with its top at the height 2. Its
/// sides are its own triangles; the square under it is left out, so only the convex hull
/// closes it.
fn pyramid() -> MeshData {
    MeshData {
        name: "Pyramid",
        positions: vec![
            [-1.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
            [1.0, 0.0, 1.0],
            [-1.0, 0.0, 1.0],
            [0.0, 2.0, 0.0],
        ],
        indices: vec![0, 4, 1, 1, 4, 2, 2, 4, 3, 3, 4, 0],
    }
}

fn spawn_static(app: &mut App, model: &str, collider: Collider, transform: Transform) -> Entity {
    let world = app.world_mut();
    world.spawn((
        transform,
        Mesh::asset(model),
        RigidBodyType::Static,
        collider,
    ))
}

fn file_shape(model: &str, mesh: Option<MeshOfModel>) -> Collider {
    let mut shape = ModelShape::file(model);
    shape.mesh = mesh;
    Collider::new(ColliderShape::ModelTriMesh(shape))
}

fn height_of(app: &App, x: f32, z: f32) -> Option<f32> {
    hit_from_above(app, x, z).map(|(_, y)| y)
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

// --- REQ-PHYS-025 ---

#[test]
fn req_phys_025_a_ball_lands_on_a_floor_made_from_a_model() {
    let mut app = app(&files());
    let floor = Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::new(10.0, 1.0, 10.0));
    spawn_static(&mut app, FLOOR, Collider::model_trimesh(), floor);
    // The floor is there before the ball: a body falls through a floor that still waits.
    settle(&mut app);
    let ball = app.world_mut().spawn((
        Transform::from_xyz(0.3, 2.0, -0.7),
        RigidBodyType::Dynamic,
        Collider::sphere(0.5),
    ));
    steps(&mut app, 180);

    let at = transform(&app, ball).position;
    assert!(close(at.y, 0.5, 0.02), "the ball rests at {at}");
    assert!(close(at.x, 0.3, 0.02) && close(at.z, -0.7, 0.02), "{at}");
}

#[test]
fn req_phys_025_a_crate_rests_on_a_face_of_its_hull() {
    let mut app = app(&files());
    let ground = Transform::from_xyz(0.0, -0.5, 0.0);
    app.world_mut().spawn((
        ground,
        RigidBodyType::Static,
        Collider::cuboid(20.0, 0.5, 20.0),
    ));
    let tilted = Quat::from_rotation_z(0.6) * Quat::from_rotation_x(0.4);
    let start = Transform::from_xyz(0.0, 3.0, 0.0).with_rotation(tilted);
    let world = app.world_mut();
    let crate_box = (start, Mesh::asset(CRATE), RigidBodyType::Dynamic);
    let crate_box = world.spawn((crate_box, Collider::model_convex_hull()));

    settle(&mut app);
    steps(&mut app, 600);

    let rest = transform(&app, crate_box);
    let up = rest.rotation.inverse() * Vec3::Y;
    let faces = [(Vec3::X, 1.0), (Vec3::Y, 0.25), (Vec3::Z, 0.5)];
    let face = faces.iter().find(|(axis, _)| up.dot(*axis).abs() > 0.999);
    let (_, half) = face.unwrap_or_else(|| panic!("the crate rests on an edge: up is {up}"));
    assert!(close(rest.position.y, *half, 0.02), "{rest:?}");
    assert!(body(&app, crate_box).linvel().length() < 0.01);
}

#[test]
fn req_phys_025_rays_hit_the_surface_of_the_model() {
    let mut app = app(&files());
    let steps_entity = spawn_static(
        &mut app,
        STEPS,
        Collider::model_trimesh(),
        Transform::default(),
    );
    let pyramid_place = Transform::from_xyz(10.0, 0.0, 0.0);
    spawn_static(
        &mut app,
        PYRAMID,
        Collider::model_convex_hull(),
        pyramid_place,
    );
    settle(&mut app);

    let low = hit_from_above(&app, 0.5, 0.2).expect("the low step is hit");
    assert!(low.0 == steps_entity && close(low.1, 0.0, 1e-4), "{low:?}");
    let high = height_of(&app, 1.5, -0.2).expect("the high step is hit");
    assert!(close(high, 1.0, 1e-4), "{high}");
    assert_eq!(height_of(&app, 2.5, 0.0), None, "past the model");
    assert_eq!(height_of(&app, 0.5, 0.7), None, "beside the model");
    // The side of the pyramid, half way from its edge to its top, and not its box.
    let side = height_of(&app, 10.5, 0.0).expect("the pyramid is hit");
    assert!(close(side, 1.0, 1e-3), "{side}");
    let corner = height_of(&app, 10.9, 0.9).expect("the pyramid is hit");
    assert!(close(corner, 0.2, 1e-3), "{corner}");
}

#[test]
fn req_phys_025_one_mesh_is_chosen_by_index_or_name() {
    let mut app = app(&files());
    let shapes = [
        (Some(MeshOfModel::Index(1)), 0.0),
        (Some(MeshOfModel::Name("Pillar".to_owned())), 100.0),
        (None, 200.0),
        (Some(MeshOfModel::Name("Block".to_owned())), 300.0),
    ];
    for (mesh, z) in shapes.clone() {
        let place = Transform::from_xyz(0.0, 0.0, z);
        spawn_static(&mut app, LEVEL, file_shape(LEVEL, mesh), place);
    }
    settle(&mut app);

    for (mesh, z) in &shapes[..2] {
        let pillar = height_of(&app, 5.0, *z).expect("the pillar is hit");
        assert!(close(pillar, 2.0, 1e-4), "{mesh:?}: {pillar}");
        assert_eq!(
            height_of(&app, 0.5, *z),
            None,
            "{mesh:?}: the floor is left out"
        );
    }
    let floor = height_of(&app, 0.5, 200.0).expect("every mesh: the floor");
    assert!(close(floor, 0.0, 1e-4) && height_of(&app, 5.0, 200.0).is_some());
    // No node places the block, so it is at the origin of the model.
    let block = height_of(&app, 0.0, 300.0).expect("the block is hit");
    assert!(close(block, 3.0, 1e-4), "{block}");
}

#[test]
fn req_phys_025_a_collider_names_a_model_file_of_its_own() {
    let mut app = app(&files());
    // The entity draws a cube, and its collider is the floor of the level.
    let world = app.world_mut();
    let shape = ModelShape::file(LEVEL).with_mesh(MeshOfModel::Name("Floor".to_owned()));
    let collider = Collider::new(ColliderShape::ModelTriMesh(shape));
    let entity = world.spawn((
        Transform::default(),
        Mesh::cube(),
        RigidBodyType::Static,
        collider,
    ));
    settle(&mut app);

    let hit = hit_from_above(&app, 0.9, 0.9).expect("the floor of the level is hit");
    assert!(hit.0 == entity && close(hit.1, 0.0, 1e-4), "{hit:?}");
    assert!(app.world().get::<ColliderAssets>(entity).is_some());
}

#[test]
fn req_phys_025_a_scene_names_the_shapes_made_from_models() {
    let mut app = app(&files());
    let entity = |name: &str, collider: serde_json::Value| {
        json!({"id": uuid(name), "name": name, "components": {
            "Mesh": {"source": {"Asset": FLOOR}},
            "RigidBody": "Static",
            "Collider": collider,
        }})
    };
    let scene = json!({"format_version": 3, "id": uuid("scene"), "name": "Models", "entities": [
        entity("own", json!({"shape": {"ModelTriMesh": {}}})),
        entity("file", json!({"shape": {"ModelConvexHull": {"model": PYRAMID, "mesh": 0}},
            "friction": 0.9})),
        entity("named", json!({"shape": {"ModelTriMesh": {"model": LEVEL, "mesh": "Pillar"}}})),
    ]});
    let scene = SceneDocument::from_json(&scene.to_string()).expect("the scene is read");
    let world = app.world_mut();
    world.insert_resource(component_registry());
    let (_, warnings) = SceneSpawner::spawn_reporting(world, &scene).expect("spawned");
    assert!(warnings.is_empty(), "{warnings:?}");

    let world = app.world_mut();
    let shapes: Vec<_> = world
        .query::<&Collider>()
        .iter(world)
        .map(|c| c.shape.clone())
        .collect();
    let read = |shape: &ColliderShape| serde_json::to_value(shape).expect("json");
    let written: Vec<_> = shapes.iter().map(read).collect();
    assert!(written.contains(&json!({"ModelTriMesh": {"model": null, "mesh": null}})));
    assert!(written.contains(&json!({"ModelConvexHull": {"model": PYRAMID, "mesh": 0}})));
    assert!(written.contains(&json!({"ModelTriMesh": {"model": LEVEL, "mesh": "Pillar"}})));

    settle(&mut app);
    assert_eq!(physics(&app).colliders().len(), 3);
}

fn uuid(name: &str) -> String {
    let number = name
        .bytes()
        .fold(7u64, |sum, byte| sum * 31 + u64::from(byte));
    format!(
        "00000000-0000-4000-8000-{:012x}",
        number % 0x1_0000_0000_0000
    )
}

// --- REQ-PHYS-026 ---

#[test]
fn req_phys_026_the_shape_has_the_scale_of_the_entity() {
    let mut app = app(&files());
    let wide = Transform::default().with_scale(Vec3::new(4.0, 1.0, 2.0));
    spawn_static(&mut app, FLOOR, Collider::model_trimesh(), wide);
    let ground = Transform::from_xyz(50.0, -0.5, 0.0);
    app.world_mut().spawn((
        ground,
        RigidBodyType::Static,
        Collider::cuboid(5.0, 0.5, 5.0),
    ));
    let tall = Transform::from_xyz(50.0, 3.0, 0.0).with_scale(Vec3::new(1.0, 4.0, 1.0));
    let world = app.world_mut();
    let crate_box = world.spawn((
        tall,
        Mesh::asset(CRATE),
        RigidBodyType::Dynamic,
        Collider::model_convex_hull(),
    ));

    settle(&mut app);
    steps(&mut app, 300);

    // The floor, 1 m wide in the model, is 4 m along x and 2 m along z.
    assert!(height_of(&app, 1.9, 0.0).is_some() && height_of(&app, 0.0, 0.9).is_some());
    assert_eq!(height_of(&app, 2.1, 0.0), None);
    assert_eq!(height_of(&app, 0.0, 1.1), None);
    // The crate, 0.5 m high in the model, is 2 m high, and rests on its centre at 1 m.
    let rest = transform(&app, crate_box).position;
    assert!(close(rest.y, 1.0, 0.02), "{rest}");
}

#[test]
fn req_phys_026_a_change_of_scale_resizes_the_shape() {
    let mut app = app(&files());
    let floor = spawn_static(
        &mut app,
        FLOOR,
        Collider::model_trimesh(),
        Transform::default(),
    );
    settle(&mut app);
    assert_eq!(height_of(&app, 1.5, 0.0), None);

    let scale = Vec3::new(4.0, 1.0, 4.0);
    app.world_mut()
        .get_mut::<Transform>(floor)
        .expect("a transform")
        .scale = scale;
    steps(&mut app, 1);
    let hit = hit_from_above(&app, 1.5, 0.0).expect("the wider floor is hit");
    assert!(hit.0 == floor && close(hit.1, 0.0, 1e-4), "{hit:?}");

    app.world_mut()
        .get_mut::<Transform>(floor)
        .expect("a transform")
        .scale = Vec3::ONE;
    steps(&mut app, 1);
    assert_eq!(height_of(&app, 1.5, 0.0), None);
}

#[test]
fn req_phys_034_model_instances_keep_independent_poses_after_node_placement() {
    let mut app = app(&files());
    let make = |x| {
        file_shape(LEVEL, Some(MeshOfModel::Name("Pillar".to_owned())))
            .with_local_pose(Vec3::X * x, Vec3::Y * 90.)
    };
    let a = app
        .world_mut()
        .spawn((Transform::default(), RigidBodyType::Static, make(10.)));
    let b = app
        .world_mut()
        .spawn((Transform::default(), RigidBodyType::Static, make(-10.)));
    settle(&mut app);
    for (x, id) in [(10., a), (-10., b)] {
        let hit = hit_from_above(&app, x, -5.).expect("placed pillar");
        assert_eq!(hit.0, id);
        assert!(close(hit.1, 2., 1e-4));
    }
    assert!(hit_from_above(&app, 5., 0.).is_none());
    app.world_mut()
        .get_mut::<Collider>(a)
        .expect("collider")
        .local_position
        .x = 20.;
    steps(&mut app, 1);
    assert!(hit_from_above(&app, 10., -5.).is_none());
    assert_eq!(hit_from_above(&app, 20., -5.).expect("moved").0, a);
    assert_eq!(hit_from_above(&app, -10., -5.).expect("unchanged").0, b);
}
