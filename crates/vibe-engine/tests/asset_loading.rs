//! Loading as a system: the stores and their states (REQ-ASSET-005), the events
//! (REQ-ASSET-006) and failures (REQ-ASSET-008).
//!
//! The tests run an app without a window. The files are in memory, behind a reader that the
//! test gives and that counts.

mod asset_files;

use asset_files::*;
use vibe_engine::assets::{GltfScene, HdrImage};
use vibe_engine::ecs::{EventReader, Query, Res, ResMut, With};
use vibe_engine::prelude::*;
use vibe_engine::resource;

/// REQ-ASSET-005, criteria 1, 3 and 4.
#[test]
fn req_asset_005_the_store_answers_loaded_with_the_data_or_failed_with_the_reason() {
    let files = Files::good();
    let mut app = app(&files);
    let world = app.world_mut();
    world.spawn(Mesh::asset(MODEL));
    world.spawn(textured("textures/stone.png", Some(MISSING)));
    world.spawn(sky(DAY));

    settle(&mut app);

    let models = app.world().resource::<Assets<GltfScene>>();
    let model = handle::<GltfScene>(&app, MODEL);
    assert_eq!(models.load_state(&model), LoadState::Loaded);
    assert_eq!(models.get(&model).map(|scene| scene.meshes.len()), Some(1));

    let images = app.world().resource::<Assets<EncodedImage>>();
    let stone = handle::<EncodedImage>(&app, "textures/stone.png");
    assert_eq!(images.load_state(&stone), LoadState::Loaded);
    let size = images
        .get(&stone)
        .map(|image| (image.width(), image.height()));
    assert_eq!(size, Some((4, 2)));

    let missing = handle::<EncodedImage>(&app, MISSING);
    let reason = images.load_state(&missing);
    assert!(reason
        .error()
        .is_some_and(|reason| reason.contains("no such file")));
    assert!(images.get(&missing).is_none());

    let skies = app.world().resource::<Assets<HdrImage>>();
    let day = handle::<HdrImage>(&app, DAY);
    assert_eq!(skies.load_state(&day), LoadState::Loaded);
    assert_eq!(skies.get(&day).map(|picture| picture.width), Some(8));
}

/// REQ-ASSET-005, criterion 2.
#[test]
fn req_asset_005_the_state_is_known_in_the_frame_of_the_handle() {
    fn look(
        mut seen: ResMut<Seen>,
        watched: Query<&MaterialAssets, With<Watched>>,
        images: Res<Assets<EncodedImage>>,
    ) {
        for handles in watched.iter() {
            for texture in [handles.base_color(), handles.normal()]
                .into_iter()
                .flatten()
            {
                seen.0.push(format!("{:?}", images.load_state(&texture)));
            }
        }
    }
    let mut app = app(&Files::good());
    app.insert_resource(Seen::default());
    app.add_system_in(Phase::Update, spawn_watched);
    app.add_system_in(Phase::Collect, look);

    settle(&mut app);

    // Two states in each frame, from the frame of the handle on. A thread can be so fast
    // that the first of them is already the last.
    let seen = &app.world().resource::<Seen>().0;
    assert!(seen.iter().all(|state| state != "NotLoaded"), "{seen:?}");
    let last = &seen[seen.len() - 2..];
    assert_eq!(last[0], "Loaded");
    assert!(last[1].starts_with("Failed"), "{seen:?}");
}

/// REQ-ASSET-005, criterion 5.
#[test]
fn req_asset_005_a_handle_without_an_entity_can_ask() {
    let mut app = app(&Files::good());
    let mut names = app.world_mut().resource_mut::<AssetNames>();
    let wood: Handle<EncodedImage> = names.handle(WOOD);
    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(images.load_state(&wood), LoadState::NotLoaded);
    assert!(images.get(&wood).is_none());

    app.world_mut()
        .spawn(textured("./textures//wood.png", None));
    settle(&mut app);

    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(images.load_state(&wood), LoadState::Loaded);
}

/// REQ-ASSET-005, criterion 6, as far as a test can see it: the files are read in the frame
/// in which they are named, by the systems of an app that draws nothing. REQ-ASSET-004,
/// criterion 4: the picture that the model and a material both name is read once.
#[test]
fn req_asset_005_the_loading_system_reads_each_file_once() {
    let files = Files::good();
    let mut app = app(&files);
    let world = app.world_mut();
    world.spawn(Mesh::asset(MODEL));
    world.spawn(textured(WOOD, None));
    world.spawn(sky(DAY));

    settle(&mut app);
    for _ in 0..3 {
        app.update();
    }

    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    for file in [MODEL, WOOD, DAY] {
        assert_eq!(files.reads_of(file), 1, "{file}");
    }
}

/// The events of each frame, with the state that the store gave when the event was read.
#[derive(Default)]
struct Heard(Vec<Vec<String>>);
resource!(Heard);

fn listen(
    mut heard: ResMut<Heard>,
    mut loaded: EventReader<AssetLoaded>,
    mut failed: EventReader<AssetFailed>,
    images: Res<Assets<EncodedImage>>,
) {
    let name = |name: &Option<vibe_engine::assets::AssetPath>| {
        name.as_ref()
            .map_or("no name", |name| name.as_str())
            .to_owned()
    };
    let mut frame = Vec::new();
    for event in loaded.read() {
        let state = images.load_state(&event.asset.typed());
        frame.push(format!("loaded {} {state:?}", name(&event.name)));
    }
    for event in failed.read() {
        let is_failed = images.load_state(&event.asset.typed()).is_failed();
        let reason = &event.reason;
        frame.push(format!(
            "failed {} ({reason}) {is_failed}",
            name(&event.name)
        ));
    }
    frame.sort();
    heard.0.push(frame);
}

/// REQ-ASSET-006, criteria 1 to 5. REQ-ASSET-008, criterion 2: one report for a failed
/// asset, however many entities use it and however many frames pass.
#[test]
fn req_asset_006_each_change_of_state_gives_one_event() {
    let mut app = app(&Files::good());
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Collect, listen);
    let world = app.world_mut();
    world.spawn(textured(WOOD, Some(MISSING)));
    world.spawn(textured("./textures/wood.png", Some(MISSING)));

    settle(&mut app);
    app.update();
    app.world_mut().spawn(textured(WOOD, Some(MISSING)));
    settle(&mut app);
    app.update();

    // One event for each asset, in all the frames together. The frames after are silent.
    let heard = &app.world().resource::<Heard>().0;
    let mut all = heard.concat();
    all.sort();
    let events = [
        "failed textures/missing.png (no such file) true",
        "loaded textures/wood.png Loaded",
    ];
    assert_eq!(all, events);
    assert!(heard[heard.len() - 1].is_empty());
}

/// REQ-ASSET-006: an asset that code puts into a store gives the same event.
#[test]
fn req_asset_006_an_asset_that_code_adds_gives_an_event() {
    let mut app = app(&Files::good());
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Collect, listen);
    app.update();

    let picture = EncodedImage::new(png()).expect("a picture");
    app.world_mut()
        .resource_mut::<Assets<EncodedImage>>()
        .add(picture);
    app.update();

    let heard = &app.world().resource::<Heard>().0;
    assert_eq!(heard[1], ["loaded no name Loaded"]);
}

/// REQ-ASSET-008, criteria 1 and 3: a file that is missing, one that cannot be read and one
/// that cannot be decoded fail, each is asked for once, and the program goes on.
#[test]
fn req_asset_008_a_failed_asset_is_not_read_again() {
    let files = Files::good();
    files.write("textures/broken.png", b"this is no picture".to_vec());
    files.write("models/broken.gltf", b"{ this is no model".to_vec());
    files.write("sky/broken.hdr", b"this is no sky".to_vec());
    let mut app = app(&files);
    let world = app.world_mut();
    world.spawn(Mesh::asset("models/broken.gltf"));
    world.spawn(Mesh::asset("models/none.gltf"));
    world.spawn(textured("textures/broken.png", Some(MISSING)));
    world.spawn(textured("textures/broken.png", Some(MISSING)));
    world.spawn(sky("sky/broken.hdr"));

    settle(&mut app);
    for _ in 0..4 {
        app.update();
    }

    assert!(image_state(&app, "textures/broken.png").is_failed());
    assert!(image_state(&app, MISSING).is_failed());
    let models = app.world().resource::<Assets<GltfScene>>();
    for model in ["models/broken.gltf", "models/none.gltf"] {
        assert!(
            models.load_state(&handle(&app, model)).is_failed(),
            "{model}"
        );
    }
    let skies = app.world().resource::<Assets<HdrImage>>();
    assert!(skies
        .load_state(&handle(&app, "sky/broken.hdr"))
        .is_failed());
    for file in [
        "textures/broken.png",
        MISSING,
        "models/broken.gltf",
        "models/none.gltf",
        "sky/broken.hdr",
    ] {
        assert_eq!(files.reads_of(file), 1, "{file}");
    }
}

/// REQ-ASSET-008: a model whose picture is missing is loaded, and the picture is failed.
#[test]
fn req_asset_008_a_model_is_loaded_without_a_picture_that_failed() {
    let files = Files::default();
    files.write(MODEL, triangle("gone.png").into_bytes());
    let mut app = app(&files);
    let entity = app.world_mut().spawn(Mesh::asset(MODEL));

    settle(&mut app);
    settle(&mut app);

    let models = app.world().resource::<Assets<GltfScene>>();
    assert_eq!(models.load_state(&handle(&app, MODEL)), LoadState::Loaded);
    assert!(image_state(&app, "models/gone.png").is_failed());
    assert_eq!(files.reads_of("models/gone.png"), 1);
    assert!(!has::<FailedAssets>(&app, entity));
}
