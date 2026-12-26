//! A collider made from a model follows the data that a game puts under the handle of the
//! model (REQ-PHYS-027).
//!
//! The tests run an app without a window, with frames of one fixed step. The models are
//! glTF files made in the test, in memory.

mod model_files;

use model_files::*;
use vibe_engine::assets::{Assets, Handle, Model};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;

const LOW: &str = "models/low.gltf";
const HIGH: &str = "models/high.gltf";
const LARGE: &str = "models/large.gltf";

/// The height of the surface of `HIGH` and of `LARGE`. That of `LOW` is 0.
const HEIGHT: f32 = 2.0;

/// A floor at the height 0, one at `HEIGHT`, and one there that takes long to cook.
fn files() -> Files {
    let files = Files::default();
    let floors = [(LOW, 1, 0.0), (HIGH, 1, HEIGHT), (LARGE, 200, HEIGHT)];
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
