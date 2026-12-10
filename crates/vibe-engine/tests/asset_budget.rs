//! Assets are read off the main thread, and taken into the stores within a budget
//! (REQ-ASSET-009).
//!
//! The tests run an app without a window. The files are in memory, behind a reader that
//! waits until the test lets it go.

mod asset_files;

use std::time::Duration;

use asset_files::*;
use vibe_engine::assets::GltfScene;
use vibe_engine::ecs::{Res, ResMut};
use vibe_engine::prelude::*;

fn loaded_pictures(app: &App) -> usize {
    app.world().resource::<Assets<EncodedImage>>().len()
}

/// Five pictures, and an app with one entity for each and with the given budget.
fn five_pictures(budget: Duration) -> (App, Files) {
    let files = Files::default();
    let mut app = Game::new()
        .resource(files.reader())
        .resource(AssetBudget(budget))
        .into_app();
    for index in 0..5 {
        let name = format!("textures/{index}.png");
        files.write(&name, png());
        app.world_mut().spawn(textured(&name, None));
    }
    (app, files)
}

/// Criterion 1, and REQ-ASSET-007 with a file that is slow: while the reader has not
/// returned, frames go on, the asset is loading and its entity waits.
#[test]
fn req_asset_009_frames_go_on_while_a_file_is_read() {
    let files = Files::good();
    files.close();
    let mut app = app(&files);
    let entity = app.world_mut().spawn(textured(WOOD, None));

    for _ in 0..5 {
        app.update();
        assert_eq!(image_state(&app, WOOD), LoadState::Loading);
        assert!(has::<WaitingForAssets>(&app, entity));
    }
    assert_eq!(app.world().resource::<AssetQueue>().reading(), 1);

    files.open();
    settle(&mut app);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity));
    assert_eq!(files.reads_of(WOOD), 1);
}

/// Criteria 2, 4 and 5: with a budget of zero and five finished assets, one asset becomes
/// loaded in each of the next five frames.
#[test]
fn req_asset_009_a_budget_of_zero_takes_one_asset_in_each_frame() {
    let (mut app, files) = five_pictures(Duration::ZERO);
    files.close();
    app.update();
    assert_eq!(loaded_pictures(&app), 0);

    files.open();
    wait_for_finished(&mut app, 5);
    for frame in 1..=5 {
        app.update();
        assert_eq!(loaded_pictures(&app), frame);
    }
    assert!(app.world().resource::<AssetQueue>().is_idle());
}

/// Criteria 3 and 4: the budget is a setting. With a large one, every finished asset is
/// taken in one frame.
#[test]
fn req_asset_009_a_large_budget_takes_every_finished_asset() {
    let (mut app, files) = five_pictures(Duration::from_secs(60));
    files.close();
    app.update();

    files.open();
    wait_for_finished(&mut app, 5);
    app.update();
    assert_eq!(loaded_pictures(&app), 5);
}

/// The default of the budget, as its documentation states it.
#[test]
fn req_asset_009_the_default_budget_is_two_milliseconds() {
    assert_eq!(AssetBudget::default().0, Duration::from_millis(2));
}

/// What a system in `Collect` saw of the model and of the picture that its file names.
#[derive(Default)]
struct States(Vec<(LoadState, LoadState)>);
vibe_engine::resource!(States);

/// A model becomes loaded when the pictures that its file names are loaded or failed, also
/// with a budget that takes one asset in a frame. So an entity never shows a model without
/// its pictures.
#[test]
fn req_asset_009_a_model_is_loaded_after_its_pictures() {
    fn look(
        mut states: ResMut<States>,
        names: Res<AssetNames>,
        models: Res<Assets<GltfScene>>,
        images: Res<Assets<EncodedImage>>,
    ) {
        let model = names.find(MODEL).map(|model| models.load_state(&model));
        let wood = names.find(WOOD).map(|wood| images.load_state(&wood));
        states
            .0
            .push((model.unwrap_or_default(), wood.unwrap_or_default()));
    }
    let files = Files::good();
    let mut app = Game::new()
        .resource(files.reader())
        .resource(AssetBudget(Duration::ZERO))
        .into_app();
    app.insert_resource(States::default());
    app.add_system_in(Phase::Collect, look);
    let entity = app.world_mut().spawn(Mesh::asset(MODEL));

    settle(&mut app);

    let states = &app.world().resource::<States>().0;
    let last = states.last().expect("a frame");
    assert_eq!(*last, (LoadState::Loaded, LoadState::Loaded));
    for (model, wood) in states {
        assert!(!model.is_loaded() || wood.is_loaded(), "{states:?}");
    }
    assert!(states.iter().any(|(model, _)| model.is_loading()));
    assert!(!has::<WaitingForAssets>(&app, entity));
    assert_eq!((files.reads_of(MODEL), files.reads_of(WOOD)), (1, 1));
}

/// A model whose picture is missing is loaded, in the frame in which the picture fails.
#[test]
fn req_asset_009_a_model_does_not_wait_for_a_picture_that_failed() {
    let files = Files::default();
    files.write(MODEL, triangle("gone.png").into_bytes());
    let mut app = app(&files);
    app.world_mut().spawn(Mesh::asset(MODEL));

    settle(&mut app);

    let models = app.world().resource::<Assets<GltfScene>>();
    assert_eq!(models.load_state(&handle(&app, MODEL)), LoadState::Loaded);
    assert!(image_state(&app, "models/gone.png").is_failed());
}
