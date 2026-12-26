//! What a collider made from a model does before the model is loaded, and when no shape can
//! be made of it (REQ-PHYS-027).
//!
//! The tests run an app without a window, with frames of one fixed step. The models are
//! glTF files made in the test, in memory. The log is one for the process, so the tests
//! run one at a time.

mod model_files;

use std::sync::{Mutex, MutexGuard, Once};

use model_files::*;
use vibe_engine::assets::{Assets, LoadState, Model};
use vibe_engine::ecs::Entity;
use vibe_engine::physics::{MeshOfModel, ModelShape};
use vibe_engine::prelude::*;

const CRATE: &str = "models/crate.gltf";
const FLOOR: &str = "models/floor.gltf";
const WIDE_FLOOR: &str = "models/wide_floor.gltf";
const MISSING: &str = "models/missing.gltf";

/// The lines of the log of the test that runs now.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static TURN: Mutex<()> = Mutex::new(());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let mut lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
            lines.push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Takes the turn of a test and empties the log.
fn turn() -> MutexGuard<'static, ()> {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Collect).expect("no other logger in this test program");
        log::set_max_level(log::LevelFilter::Info);
    });
    let turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
    lines();
    turn
}

/// The lines of the log since the last call.
fn lines() -> Vec<String> {
    let mut lines = LINES.lock().unwrap_or_else(|held| held.into_inner());
    std::mem::take(&mut *lines)
}

fn files() -> Files {
    let files = Files::default();
    files.write(
        CRATE,
        model(&[cuboid("Crate", [0.5, 0.5, 0.5])], &[(0, [0.0; 3])]),
    );
    files.write(
        FLOOR,
        model(&[grid("Floor", 1.0, 1, 0.0)], &[(0, [0.0; 3])]),
    );
    files.write(
        WIDE_FLOOR,
        model(&[grid("Floor", 6.0, 1, 0.0)], &[(0, [0.0; 3])]),
    );
    files
}

fn spawn_crate(app: &mut App, collider: Collider, mesh: Mesh) -> Entity {
    let place = Transform::from_xyz(0.0, 3.0, 0.0);
    app.world_mut()
        .spawn((place, mesh, RigidBodyType::Dynamic, collider))
}

fn model_colliders(app: &App) -> &ModelColliders {
    app.world().resource::<ModelColliders>()
}

#[test]
fn req_phys_027_a_body_waits_for_the_model_of_its_collider() {
    let _turn = turn();
    let files = files();
    files.close();
    let mut app = app(&files);
    let crate_box = spawn_crate(&mut app, Collider::model_convex_hull(), Mesh::asset(CRATE));

    steps(&mut app, 60);

    assert!(collider(&app, crate_box).is_none());
    assert!(!body(&app, crate_box).is_enabled());
    assert_eq!(
        transform(&app, crate_box).position,
        Vec3::new(0.0, 3.0, 0.0)
    );
    assert_eq!(model_colliders(&app).waiting(), 1);

    files.open();
    settle(&mut app);
    assert!(collider(&app, crate_box).is_some());
    assert!(body(&app, crate_box).is_enabled());
    assert_eq!(model_colliders(&app).waiting(), 0);
    steps(&mut app, 30);
    assert!(
        transform(&app, crate_box).position.y < 2.5,
        "the crate falls"
    );
}

#[test]
fn req_phys_027_a_missing_file_gives_no_collider_and_one_log_line() {
    let _turn = turn();
    let mut app = app(&files());
    let drawn = spawn_crate(&mut app, Collider::model_trimesh(), Mesh::asset(MISSING));
    let own = Collider::new(ColliderShape::ModelConvexHull(ModelShape::file(MISSING)));
    let named = spawn_crate(&mut app, own, Mesh::cube());

    settle(&mut app);
    steps(&mut app, 30);

    for entity in [drawn, named] {
        assert!(collider(&app, entity).is_none());
        assert!(body(&app, entity).is_enabled(), "the body does not wait");
    }
    assert_eq!(model_colliders(&app).waiting(), 0);
    let lines = lines();
    let about_the_file: Vec<_> = lines.iter().filter(|line| line.contains(MISSING)).collect();
    assert_eq!(about_the_file.len(), 1, "{lines:?}");
}

#[test]
fn req_phys_027_a_shape_that_cannot_be_made_is_reported_once() {
    let _turn = turn();
    let mut app = app(&files());
    let mesh = MeshOfModel::Name("Lid".to_owned());
    let shape = ModelShape::file(CRATE).with_mesh(mesh);
    let no_mesh = spawn_crate(
        &mut app,
        Collider::new(ColliderShape::ModelTriMesh(shape)),
        Mesh::cube(),
    );
    let no_model = spawn_crate(&mut app, Collider::model_trimesh(), Mesh::cube());

    settle(&mut app);
    steps(&mut app, 30);

    let lines = lines();
    for (entity, reason) in [
        (no_mesh, "the model has no mesh 'Lid'"),
        (no_model, "draws no model"),
    ] {
        assert!(collider(&app, entity).is_none());
        assert!(body(&app, entity).is_enabled());
        let named = format!("{entity:?}");
        let about = lines.iter().filter(|line| line.contains(&named));
        let about: Vec<_> = about.collect();
        assert_eq!(about.len(), 1, "{lines:?}");
        assert!(about[0].contains(reason), "{about:?}");
    }
}

#[test]
fn req_phys_027_the_collider_follows_the_model_that_the_entity_draws() {
    let _turn = turn();
    let mut app = app(&files());
    let place = Transform::default();
    let floor = (place, Mesh::asset(FLOOR), RigidBodyType::Static);
    let floor = app.world_mut().spawn((floor, Collider::model_trimesh()));
    settle(&mut app);
    assert_eq!(hit_from_above(&app, 2.0, 0.0), None);

    let mut mesh = app.world_mut().get_mut::<Mesh>(floor).expect("a mesh");
    *mesh = Mesh::asset(WIDE_FLOOR);
    settle(&mut app);
    assert_eq!(
        hit_from_above(&app, 2.0, 0.0).map(|(entity, _)| entity),
        Some(floor)
    );

    *app.world_mut().get_mut::<Mesh>(floor).expect("a mesh") = Mesh::cube();
    settle(&mut app);
    assert!(collider(&app, floor).is_none(), "the entity draws no model");
    assert!(lines().iter().any(|line| line.contains("draws no model")));
}

#[test]
fn req_phys_027_removing_a_collider_that_waits_lets_the_body_go() {
    let _turn = turn();
    let files = files();
    files.close();
    let mut app = app(&files);
    let crate_box = spawn_crate(&mut app, Collider::model_convex_hull(), Mesh::asset(CRATE));
    steps(&mut app, 5);
    assert!(!body(&app, crate_box).is_enabled());

    app.world_mut().remove::<Collider>(crate_box);
    steps(&mut app, 30);

    assert!(body(&app, crate_box).is_enabled());
    assert_eq!(model_colliders(&app).waiting(), 0);
    files.open();
}

#[test]
fn req_phys_034_the_first_cooked_shape_uses_the_latest_offset() {
    let _turn = turn();
    let files = files();
    files.close();
    let mut app = app(&files);
    let at = app.world_mut().spawn((
        Transform::default(),
        RigidBodyType::Static,
        Collider::new(ColliderShape::ModelTriMesh(ModelShape::file(CRATE)))
            .with_local_pose(Vec3::X, Vec3::ZERO),
    ));
    steps(&mut app, 3);
    assert!(collider(&app, at).is_none());
    app.world_mut()
        .get_mut::<Collider>(at)
        .expect("waiting")
        .local_position = Vec3::X * 5.;
    files.open();
    settle(&mut app);
    assert_eq!(hit_from_above(&app, 5., 0.).expect("latest").0, at);
    assert!(hit_from_above(&app, 1., 0.).is_none());
}

#[test]
fn req_phys_027_a_model_without_data_is_reported_once() {
    let _turn = turn();
    let mut app = app(&files());
    let floor = (Mesh::asset(FLOOR), RigidBodyType::Static);
    let floor = (Transform::default(), floor, Collider::model_trimesh());
    let floor = app.world_mut().spawn(floor);
    settle(&mut app);
    lines();
    let assets = app.world().get::<MeshAssets>(floor).expect("a model");
    let handle = assets.model();

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    models.set_load_state(&handle, LoadState::Failed("gone".to_owned()));
    steps(&mut app, 30);

    assert!(collider(&app, floor).is_none());
    let named = format!("{floor:?}");
    let lines = lines();
    let about: Vec<_> = lines.iter().filter(|line| line.contains(&named)).collect();
    assert_eq!(about.len(), 1, "{lines:?}");
    assert!(about[0].contains(FLOOR), "{about:?}");
    assert!(about[0].contains("has no data"), "{about:?}");
}
