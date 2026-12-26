//! An asset that nothing uses is removed after a wait (REQ-ASSET-010), and a game can keep
//! an asset loaded without an entity (REQ-ASSET-011).
//!
//! The tests run an app without a window. The files are in memory, behind a reader that
//! counts. The clock stands still, but for the frames that a test gives a length.

mod asset_files;

use std::time::Duration;

use asset_files::*;
use vibe_engine::assets::{HdrImage, Model};
use vibe_engine::core::Clock;
use vibe_engine::ecs::{Res, ResMut};
use vibe_engine::prelude::*;

const STONE: &str = "textures/stone.png";

/// An app whose frames have no length, with the given wait.
fn app_with_wait(files: &Files, wait: Duration) -> App {
    Game::new()
        .resource(files.reader())
        .resource(Clock::with_frames_of(Duration::ZERO))
        .resource(AssetRemovalWait(wait))
        .into_app()
}

/// Runs one frame that is this long.
fn pass(app: &mut App, seconds: u64) {
    let frame = |app: &mut App, length| {
        let mut clock = app.world_mut().resource_mut::<Clock>();
        clock.set_max_frame(Duration::MAX);
        clock.set_frame(length);
    };
    frame(app, Duration::from_secs(seconds));
    app.update();
    frame(app, Duration::ZERO);
}

fn pictures(app: &App) -> usize {
    app.world().resource::<Assets<EncodedImage>>().len()
}

fn models(app: &App) -> usize {
    app.world().resource::<Assets<Model>>().len()
}

fn model_state(app: &App, name: &str) -> LoadState {
    let models = app.world().resource::<Assets<Model>>();
    models.load_state(&handle(app, name))
}

/// Criteria 1, 2 and 7: when the entity that names an asset is despawned, and when the
/// component that names it is removed, the asset stays for the wait and is then removed.
#[test]
fn req_asset_010_an_asset_without_a_use_is_removed_when_the_wait_is_over() {
    let mut app = app_with_wait(&Files::good(), Duration::from_secs(3));
    let despawned = app.world_mut().spawn(textured(WOOD, None));
    let changed = app.world_mut().spawn(textured(STONE, None));
    settle(&mut app);
    assert_eq!(pictures(&app), 2);

    // Time alone removes nothing: both are used.
    pass(&mut app, 100);
    assert_eq!(pictures(&app), 2);

    app.world_mut().despawn(despawned);
    app.world_mut().remove::<Material>(changed);
    pass(&mut app, 0);
    pass(&mut app, 2);
    assert_eq!(pictures(&app), 2, "the wait is not over");

    pass(&mut app, 1);
    assert_eq!(pictures(&app), 0);
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
    assert_eq!(image_state(&app, STONE), LoadState::NotLoaded);
}

/// Criterion 1: an asset that two entities name is used until the second one is gone.
#[test]
fn req_asset_010_an_asset_is_used_while_one_entity_names_it() {
    let mut app = app_with_wait(&Files::good(), Duration::ZERO);
    let first = app.world_mut().spawn(textured(WOOD, None));
    let second = app.world_mut().spawn(textured(WOOD, Some(WOOD)));
    settle(&mut app);

    app.world_mut().despawn(first);
    pass(&mut app, 10);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);

    // The same name in two places of one component is two uses.
    *app.world_mut().get_mut::<Material>(second).expect("it") = textured(WOOD, None);
    pass(&mut app, 10);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);

    app.world_mut().despawn(second);
    pass(&mut app, 0);
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
}

/// Criterion 3: an asset that is used again before the wait is over is kept, and its file
/// is not read again. The wait starts again when that use ends.
#[test]
fn req_asset_010_an_asset_that_is_used_again_in_time_is_kept() {
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    let first = app.world_mut().spawn(textured(WOOD, None));
    settle(&mut app);

    app.world_mut().despawn(first);
    pass(&mut app, 0);
    pass(&mut app, 2);
    let second = app.world_mut().spawn(textured(WOOD, None));
    pass(&mut app, 100);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert_eq!(files.reads_of(WOOD), 1);
    assert!(!has::<WaitingForAssets>(&app, second));

    app.world_mut().despawn(second);
    pass(&mut app, 0);
    pass(&mut app, 2);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    pass(&mut app, 1);
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
}

/// Criteria 4 and 8: an asset that is used again after it was removed is read again, under
/// the handle that it had. Until then the handle answers that the asset is not loaded.
#[test]
fn req_asset_010_an_asset_that_is_used_again_later_is_read_again() {
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    let entity = app.world_mut().spawn(textured(WOOD, None));
    settle(&mut app);
    let kept: Handle<EncodedImage> = handle(&app, WOOD);

    app.world_mut().despawn(entity);
    pass(&mut app, 0);
    pass(&mut app, 3);
    // Another asset is loaded in the meantime: the old handle does not answer for it.
    app.world_mut().spawn(textured(STONE, None));
    settle(&mut app);
    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(images.load_state(&kept), LoadState::NotLoaded);
    assert!(images.get(&kept).is_none());
    assert_eq!(images.len(), 1);

    let again = app.world_mut().spawn(textured(WOOD, None));
    settle(&mut app);
    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(handle::<EncodedImage>(&app, WOOD), kept);
    assert_eq!(images.load_state(&kept), LoadState::Loaded);
    assert!(images.get(&kept).is_some());
    assert_eq!(files.reads_of(WOOD), 2);
    assert!(!has::<WaitingForAssets>(&app, again));
}

/// What a system saw of the two pictures: how many were loaded.
fn count_loaded(images: Res<Assets<EncodedImage>>, mut seen: ResMut<Seen>) {
    seen.0.push(images.len().to_string());
}

/// Criteria 5 and 6: with a wait of zero, the assets whose last use ended in a frame are
/// removed in that frame, all at one point: a system in `Update` sees all of them, and a
/// system in `Collect` sees none.
#[test]
fn req_asset_010_a_wait_of_zero_removes_in_the_frame_at_one_point() {
    assert_eq!(AssetRemovalWait::default().0, Duration::from_secs(5));

    let mut app = app_with_wait(&Files::good(), Duration::ZERO);
    let wood = app.world_mut().spawn(textured(WOOD, None));
    let stone = app.world_mut().spawn(textured(STONE, None));
    let sky = app.world_mut().spawn(sky(DAY));
    settle(&mut app);
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Update, count_loaded);
    app.add_system_in(Phase::Collect, count_loaded);

    for entity in [wood, stone, sky] {
        app.world_mut().despawn(entity);
    }
    pass(&mut app, 0);
    assert_eq!(app.world().resource::<Seen>().0, ["2", "0"]);
    assert!(app.world().resource::<Assets<HdrImage>>().is_empty());
}

/// Criteria 1 and 2 for a model: it uses the pictures that its file names. They stay while
/// the model is used, though no component names them, and go with the model. A picture
/// that a `Material` names too stays.
#[test]
fn req_asset_010_a_model_uses_the_pictures_of_its_file() {
    let files = Files::good();
    files.write(
        "models/other.gltf",
        triangle("../textures/stone.png").into_bytes(),
    );
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    let first = app.world_mut().spawn(Mesh::asset(MODEL));
    let second = app.world_mut().spawn(Mesh::asset("models/other.gltf"));
    app.world_mut().spawn(textured(STONE, None));
    settle(&mut app);
    assert_eq!((models(&app), pictures(&app)), (2, 2));

    pass(&mut app, 100);
    assert_eq!((models(&app), pictures(&app)), (2, 2));

    app.world_mut().despawn(first);
    app.world_mut().despawn(second);
    pass(&mut app, 0);
    pass(&mut app, 2);
    assert_eq!((models(&app), pictures(&app)), (2, 2));
    pass(&mut app, 1);
    assert_eq!((models(&app), pictures(&app)), (0, 1));
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
    assert_eq!(image_state(&app, STONE), LoadState::Loaded);

    // The model is read again, with its picture.
    app.world_mut().spawn(Mesh::asset(MODEL));
    settle(&mut app);
    assert_eq!(model_state(&app, MODEL), LoadState::Loaded);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert_eq!((files.reads_of(MODEL), files.reads_of(WOOD)), (2, 2));
}

/// An asset whose last use ends while its file is read is removed when it is loaded and
/// its wait is over, not before.
#[test]
fn req_asset_010_an_asset_that_is_loading_is_removed_when_it_is_loaded() {
    let files = Files::good();
    files.close();
    let mut app = app_with_wait(&files, Duration::ZERO);
    let entity = app.world_mut().spawn(textured(WOOD, None));
    pass(&mut app, 0);
    app.world_mut().despawn(entity);
    pass(&mut app, 10);
    assert_eq!(image_state(&app, WOOD), LoadState::Loading);

    files.open();
    settle(&mut app);
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
    assert_eq!(pictures(&app), 0);
    assert_eq!(files.reads_of(WOOD), 1);
}

/// An asset that failed has no data to remove. It keeps its state, and its file is not
/// read again (REQ-ASSET-008, criterion 3).
#[test]
fn req_asset_010_an_asset_that_failed_keeps_its_state() {
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::ZERO);
    let entity = app.world_mut().spawn(textured(MISSING, None));
    settle(&mut app);
    assert!(image_state(&app, MISSING).is_failed());

    app.world_mut().despawn(entity);
    pass(&mut app, 10);
    assert!(image_state(&app, MISSING).is_failed());

    app.world_mut().spawn(textured(MISSING, None));
    settle(&mut app);
    assert!(image_state(&app, MISSING).is_failed());
    assert_eq!(files.reads_of(MISSING), 1);
}

fn hold<T: HeldAsset>(app: &mut App, name: &str) -> Handle<T> {
    let world = app.world_mut();
    let mut names = world.remove_resource::<AssetNames>().expect("the names");
    let handle = world.resource_mut::<AssetHolds>().hold(&mut names, name);
    world.insert_resource(names);
    handle
}

fn end<T: HeldAsset>(app: &mut App, handle: Handle<T>) {
    app.world_mut().resource_mut::<AssetHolds>().end(handle);
}

/// Criteria 1 and 2: a system holds an asset by name and gets its handle, and the asset
/// becomes loaded with no entity that names it. A model that is held has its pictures.
#[test]
fn req_asset_011_a_held_asset_is_loaded_without_an_entity() {
    fn hold_them(mut holds: ResMut<AssetHolds>, mut names: ResMut<AssetNames>) {
        if names.is_empty() {
            let model: Handle<Model> = holds.hold(&mut names, MODEL);
            let sky: Handle<HdrImage> = holds.hold(&mut names, DAY);
            assert_eq!(names.find(MODEL), Some(model));
            assert_eq!(names.find(DAY), Some(sky));
        }
    }
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::ZERO);
    app.add_system_in(Phase::Update, hold_them);
    settle(&mut app);
    pass(&mut app, 100);

    assert_eq!(model_state(&app, MODEL), LoadState::Loaded);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    let skies = app.world().resource::<Assets<HdrImage>>();
    assert_eq!(skies.load_state(&handle(&app, DAY)), LoadState::Loaded);
    assert_eq!(files.reads_of(MODEL), 1);
}

/// Criteria 3 and 4: an asset that is held is not removed, also when an entity that named
/// it is gone. When the hold ends, the asset is removed after the wait.
#[test]
fn req_asset_011_a_held_asset_stays_until_the_hold_ends() {
    let mut app = app_with_wait(&Files::good(), Duration::from_secs(3));
    let held: Handle<EncodedImage> = hold(&mut app, WOOD);
    let entity = app.world_mut().spawn(textured(WOOD, None));
    settle(&mut app);
    assert_eq!(handle::<EncodedImage>(&app, WOOD), held);

    app.world_mut().despawn(entity);
    pass(&mut app, 0);
    pass(&mut app, 100);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);

    end(&mut app, held);
    pass(&mut app, 0);
    pass(&mut app, 2);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    pass(&mut app, 1);
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
}

/// Criterion 5: two holds of one asset need two ends. An end without a hold changes
/// nothing.
#[test]
fn req_asset_011_two_holds_need_two_ends() {
    let mut app = app_with_wait(&Files::good(), Duration::ZERO);
    let first: Handle<EncodedImage> = hold(&mut app, WOOD);
    let second: Handle<EncodedImage> = hold(&mut app, "./textures//wood.png");
    assert_eq!(first, second);
    settle(&mut app);
    assert_eq!(app.world().resource::<AssetHolds>().count(first), 2);

    end(&mut app, first);
    pass(&mut app, 10);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);

    end(&mut app, second);
    pass(&mut app, 0);
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
    assert_eq!(app.world().resource::<AssetHolds>().count(first), 0);

    // One more end than holds: a later use is counted as it is.
    end(&mut app, first);
    let entity = app.world_mut().spawn(textured(WOOD, None));
    settle(&mut app);
    pass(&mut app, 10);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity));
}

/// Criterion 6: a hold of a name whose file is missing gives a handle, and the state of
/// the asset is failed.
#[test]
fn req_asset_011_a_hold_of_a_missing_file_gives_a_handle_and_fails() {
    let mut app = app_with_wait(&Files::good(), Duration::ZERO);
    let held: Handle<EncodedImage> = hold(&mut app, MISSING);
    settle(&mut app);
    pass(&mut app, 10);
    let images = app.world().resource::<Assets<EncodedImage>>();
    assert!(images.load_state(&held).is_failed());
}

/// REQ-ASSET-030, criterion 5: a game takes a picture out of its store while an entity
/// still names its file. The file is read again, as for an asset that was removed after its
/// wait and is used again.
#[test]
fn req_asset_030_a_file_that_is_still_named_is_read_again_after_a_game_removed_it() {
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    app.world_mut().spawn(textured(STONE, None));
    settle(&mut app);
    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    assert_eq!(files.reads_of(STONE), 1);

    let stone = handle::<EncodedImage>(&app, STONE);
    let mut images = app.world_mut().resource_mut::<Assets<EncodedImage>>();
    assert!(images.remove(&stone).is_some());
    assert_eq!(image_state(&app, STONE), LoadState::NotLoaded);
    pass(&mut app, 0);
    settle(&mut app);
    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    assert_eq!(files.reads_of(STONE), 2);
}

/// REQ-ASSET-030, criterion 5, for a model: it uses the pictures of its file once, however
/// often it is read, and they go with it also when the game took the model out before.
#[test]
fn req_asset_030_a_model_that_a_game_removed_uses_its_pictures_once() {
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    let entity = app.world_mut().spawn(Mesh::asset(MODEL));
    settle(&mut app);
    assert_eq!((models(&app), pictures(&app)), (1, 1));
    let model = handle::<Model>(&app, MODEL);
    let take_out = |app: &mut App| {
        let mut models = app.world_mut().resource_mut::<Assets<Model>>();
        assert!(models.remove(&model).is_some());
    };

    // Still used: the model is read again, and its picture stays.
    take_out(&mut app);
    pass(&mut app, 0);
    settle(&mut app);
    assert_eq!(model_state(&app, MODEL), LoadState::Loaded);
    assert_eq!((files.reads_of(MODEL), files.reads_of(WOOD)), (2, 1));
    pass(&mut app, 100);
    assert_eq!((models(&app), pictures(&app)), (1, 1));

    // Taken out again, and the entity goes: nothing reads it, and its picture goes after
    // the wait.
    take_out(&mut app);
    app.world_mut().despawn(entity);
    pass(&mut app, 0);
    pass(&mut app, 2);
    assert_eq!((models(&app), pictures(&app)), (0, 1));
    pass(&mut app, 1);
    pass(&mut app, 0);
    assert_eq!((models(&app), pictures(&app)), (0, 0));
    assert_eq!(image_state(&app, WOOD), LoadState::NotLoaded);
    assert_eq!((files.reads_of(MODEL), files.reads_of(WOOD)), (2, 1));
}

/// REQ-ASSET-030, criterion 5, for data that a game made under a name that is no file: the
/// engine reads nothing while the data is there. Taken out while an entity names it, the
/// asset is looked for as a file and fails; the game's data under the handle loads it again.
#[test]
fn req_asset_030_data_that_a_game_made_fails_when_it_is_taken_out_while_used() {
    const MADE: &str = "made/shape.gltf";
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    app.world_mut().spawn(Mesh::asset(MODEL));
    settle(&mut app);
    let shape = app.world().resource::<Assets<Model>>();
    let shape = shape.get(&handle(&app, MODEL)).expect("a model").clone();
    let made = app.world_mut().resource_mut::<AssetNames>().handle(MADE);
    let put = |app: &mut App| {
        let mut models = app.world_mut().resource_mut::<Assets<Model>>();
        models.insert_with_id(made.id(), shape.clone());
    };

    put(&mut app);
    app.world_mut().spawn(Mesh::asset(MADE));
    settle(&mut app);
    assert_eq!(model_state(&app, MADE), LoadState::Loaded);
    assert_eq!(files.reads_of(MADE), 0);

    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    assert!(models.remove(&made).is_some());
    pass(&mut app, 0);
    settle(&mut app);
    assert!(model_state(&app, MADE).is_failed());
    assert_eq!(files.reads_of(MADE), 1);

    put(&mut app);
    pass(&mut app, 0);
    settle(&mut app);
    assert_eq!(model_state(&app, MADE), LoadState::Loaded);
    assert_eq!(files.reads_of(MADE), 1);
}

/// REQ-ASSET-030, criterion 5: a model that is read again from a file that now names another
/// picture gives up the picture of before, which stays for the wait from that point.
#[test]
fn req_asset_030_a_picture_that_a_model_names_no_longer_stays_for_the_wait() {
    let files = Files::good();
    let mut app = app_with_wait(&files, Duration::from_secs(3));
    app.world_mut().spawn(Mesh::asset(MODEL));
    settle(&mut app);
    pass(&mut app, 10);
    let states = |app: &App| (image_state(app, WOOD), image_state(app, STONE));
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);

    files.write(MODEL, triangle("../textures/stone.png").into_bytes());
    let model = handle::<Model>(&app, MODEL);
    let mut models = app.world_mut().resource_mut::<Assets<Model>>();
    assert!(models.remove(&model).is_some());
    pass(&mut app, 0);
    settle(&mut app);
    assert_eq!(states(&app), (LoadState::Loaded, LoadState::Loaded));
    pass(&mut app, 2);
    assert_eq!(states(&app), (LoadState::Loaded, LoadState::Loaded));
    pass(&mut app, 1);
    pass(&mut app, 0);
    assert_eq!(states(&app), (LoadState::NotLoaded, LoadState::Loaded));
}
