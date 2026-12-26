//! What the loading system does with a picture that the renderer could not decode
//! (REQ-ASSET-008, criterion 1). The renderer is not here: the test says what it would say.

use std::io::Cursor;
use std::path::Path;

use vibe_assets::{AssetNames, AssetReader, Assets, EncodedImage, LoadState};
use vibe_core::ecs::{EventReader, ResMut};
use vibe_core::{App, Phase};
use vibe_renderer::Material;

use super::AssetFailed;
use crate::asset_marks::FailedAssets;
use crate::asset_queue::AssetQueue;

const PICTURE: &str = "textures/damaged.png";

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 30, 30, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    bytes
}

/// The reasons of the failures that were sent.
#[derive(Default)]
struct Heard(Vec<String>);
vibe_core::resource!(Heard);

fn listen(mut failed: EventReader<AssetFailed>, mut heard: ResMut<Heard>) {
    heard.0.extend(failed.read().map(|event| {
        let name = event.name.as_ref().map(|name| name.as_str().to_owned());
        format!("{} {}", name.unwrap_or_default(), event.reason)
    }));
}

fn settle(app: &mut App) {
    for _ in 0..5000 {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the assets did not finish loading");
}

#[test]
fn req_asset_008_a_picture_that_the_renderer_could_not_decode_becomes_failed() {
    let reader = AssetReader::new(|_: &Path| Ok(png()));
    let mut app = crate::Game::new().resource(reader).into_app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Collect, listen);
    let entity = app.world_mut().spawn(Material {
        base_color_texture: Some(PICTURE.to_owned()),
        ..Default::default()
    });
    settle(&mut app);
    let handle = app.world().resource::<AssetNames>().find(PICTURE);
    let handle = handle.expect("a handle");
    let state = |app: &App| {
        let images = app.world().resource::<Assets<EncodedImage>>();
        images.load_state(&handle)
    };
    assert_eq!(state(&app), LoadState::Loaded);
    assert!(app.world().get::<FailedAssets>(entity).is_none());

    // The renderer says so when it has drawn a frame. Nothing changes until the loading
    // system runs again.
    let seen = app.world().resource::<Assets<EncodedImage>>().outdated();
    let mut queue = app.world_mut().resource_mut::<AssetQueue>();
    let told = (PICTURE.to_owned(), "bad pixels".to_owned());
    queue.fail_picture(handle.id(), told, seen);
    assert_eq!(state(&app), LoadState::Loaded);

    for _ in 0..3 {
        app.update();
    }
    assert_eq!(state(&app), LoadState::Failed("bad pixels".to_owned()));
    assert!(app.world().resource::<Assets<EncodedImage>>().is_empty());
    assert!(app.world().get::<FailedAssets>(entity).is_some());
    let heard = &app.world().resource::<Heard>().0;
    assert_eq!(heard, &[format!("{PICTURE} bad pixels")]);
}

/// The renderer's word about a picture arrives after the game put other data under the
/// handle. The word is about the data of before: the picture of now stays loaded.
// REQ-ASSET-030, criterion 8
#[test]
fn req_asset_030_a_picture_is_not_failed_for_data_that_a_game_has_replaced() {
    let reader = AssetReader::new(|_: &Path| Ok(png()));
    let mut app = crate::Game::new().resource(reader).into_app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Collect, listen);
    let entity = app.world_mut().spawn(Material {
        base_color_texture: Some(PICTURE.to_owned()),
        ..Default::default()
    });
    settle(&mut app);
    let handle = app.world().resource::<AssetNames>().find(PICTURE);
    let handle = handle.expect("a handle");

    let seen = app.world().resource::<Assets<EncodedImage>>().outdated();
    let mut queue = app.world_mut().resource_mut::<AssetQueue>();
    let told = (PICTURE.to_owned(), "bad pixels".to_owned());
    queue.fail_picture(handle.id(), told, seen);
    let other = EncodedImage::new(png()).expect("a picture");
    let mut images = app.world_mut().resource_mut::<Assets<EncodedImage>>();
    images.insert_with_id(handle.id(), other);
    for _ in 0..3 {
        app.update();
    }

    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(images.load_state(&handle), LoadState::Loaded);
    assert!(images.get(&handle).is_some());
    assert!(app.world().get::<FailedAssets>(entity).is_none());
    assert!(app.world().resource::<Heard>().0.is_empty());
}
