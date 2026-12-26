//! A game changes a store of assets while the engine reads a file for the same handle
//! (REQ-ASSET-030, criterion 8).
//!
//! The tests run an app without a window. The files are in memory, behind a reader that a
//! test can make wait.

mod asset_files;

use std::io::Cursor;

use asset_files::*;
use vibe_engine::assets::Model;
use vibe_engine::prelude::*;

const STONE: &str = "textures/stone.png";

/// A picture of the game's own, of 16 pixels in each direction.
fn own_picture() -> EncodedImage {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([30, 30, 200, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    EncodedImage::new(bytes).expect("a picture")
}

fn models(app: &mut App) -> &mut Assets<Model> {
    let models = app.world_mut().resource_mut::<Assets<Model>>();
    models.into_inner()
}

fn images(app: &mut App) -> &mut Assets<EncodedImage> {
    let images = app.world_mut().resource_mut::<Assets<EncodedImage>>();
    images.into_inner()
}

/// The game takes the picture out while an entity names it, and frames pass until the
/// engine reads its file again. The reader waits, so the read does not end.
fn remove_and_start_reading(app: &mut App, files: &Files) -> Handle<EncodedImage> {
    let stone = handle::<EncodedImage>(app, STONE);
    files.close();
    assert!(images(app).remove(&stone).is_some());
    for _ in 0..5 {
        app.update();
        if image_state(app, STONE) == LoadState::Loading {
            return stone;
        }
    }
    panic!("the file is not read again");
}

#[test]
fn req_asset_030_a_file_that_is_read_does_not_replace_what_a_game_put_there_meanwhile() {
    let files = Files::good();
    let mut app = app(&files);
    app.world_mut().spawn(textured(STONE, None));
    settle(&mut app);
    assert_eq!(files.reads_of(STONE), 1);
    let stone = remove_and_start_reading(&mut app, &files);

    // The game puts a picture of its own under the handle. Then the read ends.
    images(&mut app).insert_with_id(stone.id(), own_picture());
    files.open();
    settle(&mut app);
    assert_eq!(files.reads_of(STONE), 2, "the file was read");
    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    let kept = images(&mut app).get(&stone).expect("a picture");
    assert_eq!(
        (kept.width(), kept.height()),
        (16, 16),
        "the game's picture"
    );
}

#[test]
fn req_asset_030_a_file_that_cannot_be_read_does_not_fail_what_a_game_put_there_meanwhile() {
    let files = Files::good();
    let mut app = app(&files);
    app.world_mut().spawn(textured(STONE, None));
    settle(&mut app);
    let stone = remove_and_start_reading(&mut app, &files);

    files.write(STONE, b"not a picture".to_vec());
    images(&mut app).insert_with_id(stone.id(), own_picture());
    files.open();
    settle(&mut app);
    assert_eq!(files.reads_of(STONE), 2, "the file was read");
    assert_eq!(image_state(&app, STONE), LoadState::Loaded);
    assert!(images(&mut app).get(&stone).is_some());
}

/// A model waits for the pictures of its file after it is read. Data that the game puts
/// under its handle in that time stays too.
#[test]
fn req_asset_030_a_model_that_waits_for_its_pictures_does_not_replace_what_a_game_put_there() {
    let files = Files::good();
    let mut app = app(&files);
    app.world_mut().spawn(Mesh::asset(MODEL));
    settle(&mut app);
    let model = handle::<Model>(&app, MODEL);
    let wood = handle::<EncodedImage>(&app, WOOD);
    let mut own = models(&mut app).get(&model).expect("the model").clone();
    assert_ne!(own.emissive_luminance, 7.0);
    own.emissive_luminance = 7.0;

    // The game takes the model and its picture out. The model is read again, and waits for
    // its picture, whose read does not end.
    files.hold(WOOD);
    assert!(models(&mut app).remove(&model).is_some());
    assert!(images(&mut app).remove(&wood).is_some());
    for _ in 0..5000 {
        app.update();
        if files.reads_of(MODEL) == 2 && image_state(&app, WOOD) == LoadState::Loading {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let state = |app: &mut App| models(app).load_state(&model);
    assert_eq!(
        state(&mut app),
        LoadState::Loading,
        "it waits for its picture"
    );

    models(&mut app).insert_with_id(model.id(), own);
    files.open();
    settle(&mut app);
    assert_eq!(image_state(&app, WOOD), LoadState::Loaded);
    assert_eq!(state(&mut app), LoadState::Loaded);
    let kept = models(&mut app).get(&model).expect("a model");
    assert_eq!(kept.emissive_luminance, 7.0, "the game's model");
}
