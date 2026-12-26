//! A collider made from a model follows the data that a game puts under the handle of the
//! model (REQ-PHYS-027, criterion 7).
//!
//! The tests run an app without a window, with frames of one fixed step. The models are
//! glTF files made in the test, in memory.

mod model_files;

use model_files::*;
use vibe_engine::assets::{Assets, Handle, LoadState, Model};
use vibe_engine::ecs::{Entity, EventReader, ResMut};
use vibe_engine::physics::{CollisionStarted, CollisionStopped, MeshOfModel, ModelShape};
use vibe_engine::prelude::*;

const LOW: &str = "models/low.gltf";
const HIGH: &str = "models/high.gltf";
const LARGE: &str = "models/large.gltf";

/// The height of the surface of `HIGH` and of `LARGE`. That of `LOW` is 0.
const HEIGHT: f32 = 2.0;
/// The height of the surface of `models/step.gltf`.
const STEP: f32 = 0.1;

/// A floor at the height 0, one at `HEIGHT`, and one there that takes long to cook.
fn files() -> Files {
    let files = Files::default();
    let floors = [
        (LOW, 1, 0.0),
        ("models/step.gltf", 1, STEP),
        (HIGH, 1, HEIGHT),
        (LARGE, 200, HEIGHT),
    ];
    for (name, cuts, height) in floors {
        let mesh = grid("Floor", 4.0, cuts, height);
        files.write(name, model(&[mesh], &[(0, [0.0; 3])]));
    }
    files
}

/// A floor at `x` with the triangles of a model.
fn spawn_floor(app: &mut App, name: &str, x: f32) -> Entity {
    let place = Transform::from_xyz(x, 0.0, 0.0);
    let floor = (place, Mesh::asset(name), RigidBodyType::Static);
    app.world_mut().spawn((floor, Collider::model_trimesh()))
}

/// The handle of the model that an entity draws, and the data of the store.
fn drawn(app: &App, entity: Entity) -> (Handle<Model>, Model) {
    let assets = app.world().get::<MeshAssets>(entity).expect("a model");
    let handle = assets.model();
    let models = app.world().resource::<Assets<Model>>();
    let model = models.get(&handle).expect("the model is loaded").clone();
    (handle, model)
}

/// An app with a floor at 0 made from `LOW`, the handle of that model, and the data of
/// another file.
fn low_floor(other: &str) -> (App, Entity, Handle<Model>, Model) {
    let mut app = app(&files());
    let floor = spawn_floor(&mut app, LOW, 0.0);
    let source = spawn_floor(&mut app, other, 100.0);
    settle(&mut app);
    let (handle, _) = drawn(&app, floor);
    let (_, data) = drawn(&app, source);
    assert_eq!(height(&app, 0.0), Some(0.0));
    (app, floor, handle, data)
}

fn height(app: &App, x: f32) -> Option<f32> {
    hit_from_above(app, x + 0.3, 0.2).map(|(_, height)| height)
}

fn put(app: &mut App, handle: &Handle<Model>, data: Model) {
    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    models.insert_with_id(handle.id(), data);
}

#[test]
fn req_phys_027_colliders_follow_a_model_that_a_game_replaces() {
    let (mut app, _, handle, high) = low_floor(HIGH);

    put(&mut app, &handle, high);
    spawn_floor(&mut app, LOW, 10.0);
    settle(&mut app);

    assert_eq!(height(&app, 10.0), Some(HEIGHT), "one that is made later");
    assert_eq!(height(&app, 0.0), Some(HEIGHT), "one that was there");
}

// A game prepares a store of models at its start and puts it in the place of the engine's
// later, after the engine has looked at newer changes of the first (issue #1435).
#[test]
fn req_phys_027_colliders_follow_a_store_that_was_filled_before() {
    let (mut app, floor, handle, high) = low_floor(HIGH);
    let mut prepared = Assets::<Model>::new();
    prepared.insert_with_id(handle.id(), high);
    // The engine sees a change that is newer than the prepared store.
    let (_, low) = drawn(&app, floor);
    put(&mut app, &handle, low);
    settle(&mut app);
    assert_eq!(height(&app, 0.0), Some(0.0));

    app.insert_resource(prepared);
    settle(&mut app);

    assert_eq!(height(&app, 0.0), Some(HEIGHT));
}

#[test]
fn req_phys_027_colliders_follow_a_model_that_a_game_changes_in_place() {
    let (mut app, _, handle, high) = low_floor(HIGH);

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    *models.get_mut(&handle).expect("loaded") = high;
    settle(&mut app);

    assert_eq!(height(&app, 0.0), Some(HEIGHT));
}

#[test]
fn req_phys_027_colliders_follow_a_model_that_a_game_takes_out_and_puts_back() {
    let (mut app, _, handle, high) = low_floor(HIGH);

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    models.remove(&handle);
    models.insert_with_id(handle.id(), high);
    settle(&mut app);

    assert_eq!(height(&app, 0.0), Some(HEIGHT));
}

#[test]
fn req_phys_027_a_collider_keeps_its_shape_until_the_new_one_is_cooked() {
    let (mut app, _, handle, large) = low_floor(LARGE);

    put(&mut app, &handle, large);
    let mut before = 0;
    while height(&app, 0.0) != Some(HEIGHT) {
        assert_eq!(height(&app, 0.0), Some(0.0), "the shape of before is there");
        before += 1;
        assert!(before < 100_000, "the collider did not follow");
        app.update();
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    assert!(before > 1, "the new shape takes more than a frame");
}

#[test]
fn req_phys_027_a_shape_of_data_that_was_replaced_meanwhile_does_not_stay() {
    let (mut app, floor, handle, large) = low_floor(LARGE);
    let (_, low) = drawn(&app, floor);

    // The shape of the large model is on its way when the small one comes back.
    put(&mut app, &handle, large);
    app.update();
    assert!(app.world().resource::<ModelColliders>().cooking() > 0);
    put(&mut app, &handle, low);
    settle(&mut app);

    assert_eq!(height(&app, 0.0), Some(0.0));
    spawn_floor(&mut app, LOW, 10.0);
    settle(&mut app);
    assert_eq!(height(&app, 10.0), Some(0.0));
}

#[test]
fn req_phys_027_a_model_that_changes_in_every_frame_gives_colliders() {
    let (mut app, _, handle, high) = low_floor(HIGH);
    put(&mut app, &handle, high);
    spawn_floor(&mut app, LOW, 10.0);

    for _ in 0..5000 {
        let mut models = app.world_mut().resource_mut::<Assets<Model>>();
        assert!(models.get_mut(&handle).is_some());
        app.update();
        if [0.0, 10.0].map(|x| height(&app, x)) == [Some(HEIGHT); 2] {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the colliders were not made");
}

/// Whether a collider whose file is missing gets a shape when the game gives the data.
fn follows_after_a_failure(other_changes: bool) {
    let (mut app, _, low, high) = low_floor(HIGH);
    let floor = spawn_floor(&mut app, "models/none.gltf", 10.0);
    settle(&mut app);
    steps(&mut app, 10);
    assert_eq!(height(&app, 10.0), None);

    let missing = app.world().get::<MeshAssets>(floor).expect("a model");
    let missing = missing.model();
    if other_changes {
        let mut models = app.world_mut().resource_mut::<Assets<Model>>();
        assert!(models.get_mut(&low).is_some());
        steps(&mut app, 3);
    }
    put(&mut app, &missing, high);
    settle_after_a_change(&mut app);

    assert_eq!(height(&app, 10.0), Some(HEIGHT));
}

/// Runs a frame, so that a change is seen, and then until the colliders are made.
fn settle_after_a_change(app: &mut App) {
    app.update();
    settle(app);
}

#[test]
fn req_phys_027_a_collider_whose_model_failed_follows_the_data_that_a_game_gives() {
    follows_after_a_failure(false);
}

#[test]
fn req_phys_027_a_collider_whose_model_failed_follows_also_after_another_model_changed() {
    follows_after_a_failure(true);
}

#[test]
fn req_phys_027_a_model_taken_out_for_good_leaves_no_collider() {
    let (mut app, _, _, high) = low_floor(HIGH);
    // The data of this model comes from the game, and there is no file of it.
    let floor = spawn_floor(&mut app, "models/made.gltf", 10.0);
    settle(&mut app);
    let made = app.world().get::<MeshAssets>(floor).expect("a model");
    let made = made.model();
    put(&mut app, &made, high.clone());
    settle_after_a_change(&mut app);
    assert_eq!(height(&app, 10.0), Some(HEIGHT));

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    models.remove(&made);
    settle_after_a_change(&mut app);
    for _ in 0..20 {
        assert_eq!(height(&app, 10.0), None);
        app.update();
    }

    put(&mut app, &made, high);
    settle_after_a_change(&mut app);
    assert_eq!(height(&app, 10.0), Some(HEIGHT), "data came back");
}

#[test]
fn req_phys_027_a_model_that_a_game_sets_to_failed_leaves_no_collider() {
    let (mut app, _, handle, _) = low_floor(HIGH);

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    models.set_load_state(&handle, LoadState::Failed("gone".to_owned()));
    // The collider loses its shape in this frame, and physics follows in its next step.
    steps(&mut app, 2);

    assert_eq!(height(&app, 0.0), None);
}

#[test]
fn req_phys_027_a_collider_stays_while_the_file_of_its_model_is_read_again() {
    let (mut app, _, handle, _) = low_floor(HIGH);

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    models.remove(&handle);
    // The engine reads the file again, because the floor uses it.
    let mut frames = 0;
    while !app.world().resource::<Assets<Model>>().contains(&handle) {
        frames += 1;
        assert!(frames < 5000, "the file was not read again");
        app.update();
        assert_eq!(height(&app, 0.0), Some(0.0));
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    for _ in 0..50 {
        app.update();
        assert_eq!(height(&app, 0.0), Some(0.0));
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
}

#[test]
fn req_phys_027_a_collider_stays_over_data_of_which_no_shape_can_be_made_for_a_moment() {
    let files = files();
    let wall = grid("Wall", 4.0, 1, HEIGHT);
    files.write("models/wall.gltf", model(&[wall], &[(0, [0.0; 3])]));
    let mut app = app(&files);
    let shape = ModelShape::file(LOW).with_mesh(MeshOfModel::Name("Floor".to_owned()));
    let floor = app.world_mut().spawn((
        Transform::default(),
        Mesh::asset(LOW),
        RigidBodyType::Static,
        Collider::new(ColliderShape::ModelTriMesh(shape)),
    ));
    let sources = ["models/wall.gltf", HIGH].map(|name| spawn_floor(&mut app, name, 100.0));
    settle(&mut app);
    let (handle, _) = drawn(&app, floor);
    let [wall, high] = sources.map(|source| drawn(&app, source).1);

    // The shape of data without the mesh is being made when good data comes.
    put(&mut app, &handle, wall);
    app.update();
    assert!(app.world().resource::<ModelColliders>().cooking() > 0);
    put(&mut app, &handle, high);
    for _ in 0..5000 {
        app.update();
        match height(&app, 0.0) {
            Some(HEIGHT) => return,
            found => assert_eq!(found, Some(0.0), "the shape of before is there"),
        }
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    panic!("the collider did not follow");
}

/// How often two entities began and ceased to touch since the app began.
#[derive(Default)]
struct Touches {
    started: usize,
    stopped: usize,
}
vibe_engine::resource!(Touches);

fn count_touches(
    mut started: EventReader<CollisionStarted>,
    mut stopped: EventReader<CollisionStopped>,
    mut touches: ResMut<Touches>,
) {
    touches.started += started.read().count();
    touches.stopped += stopped.read().count();
}

/// A body that sleeps on a floor of a model wakes when the model becomes one at `to`, and
/// rests there. Returns how often it began and ceased to touch from then on.
fn rests_after_a_change(from: &str, to: &str, at: f32) -> (usize, usize) {
    let mut app = app(&files());
    app.insert_resource(Touches::default());
    app.add_system(count_touches);
    let floor = spawn_floor(&mut app, from, 0.0);
    let source = spawn_floor(&mut app, to, 100.0);
    settle(&mut app);
    let start = height(&app, 0.0).expect("a floor");
    let half = 0.25;
    let place = Transform::from_xyz(0.3, start + half + 0.05, 0.2);
    let falls = (place, RigidBodyType::Dynamic);
    let shape = Collider::cuboid(half, half, half);
    let crate_box = app.world_mut().spawn((falls, shape));
    steps(&mut app, 300);
    assert!(body(&app, crate_box).is_sleeping());
    let before = std::mem::take(&mut *app.world_mut().resource_mut::<Touches>());
    assert_eq!((before.started, before.stopped), (1, 0));

    let (handle, _) = drawn(&app, floor);
    let (_, data) = drawn(&app, source);
    put(&mut app, &handle, data);
    settle_after_a_change(&mut app);
    assert!(!body(&app, crate_box).is_sleeping(), "it wakes");
    steps(&mut app, 600);

    let rests = transform(&app, crate_box).position.y;
    assert!((rests - at - half).abs() < 0.02, "at {rests}, floor {at}");
    let after = app.world().resource::<Touches>();
    (after.started, after.stopped)
}

#[test]
fn req_phys_027_a_sleeping_body_falls_onto_a_floor_that_becomes_lower() {
    let touches = rests_after_a_change(HIGH, LOW, 0.0);
    assert_eq!(
        touches,
        (1, 1),
        "it leaves the old floor and lands on the new"
    );
}

#[test]
fn req_phys_027_a_sleeping_body_is_lifted_by_a_floor_that_becomes_higher() {
    let touches = rests_after_a_change(LOW, "models/step.gltf", STEP);
    assert_eq!(touches, (0, 0), "it touches the floor all the time");
}
