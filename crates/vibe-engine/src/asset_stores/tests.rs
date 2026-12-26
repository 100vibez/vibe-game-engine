//! The picture files of a model, when a game puts another model under its handle
//! (REQ-ASSET-030). The files are in memory, and the app has no window.

use std::io::{self, Cursor};
use std::path::Path;

use vibe_assets::{
    AssetId, AssetNames, AssetReader, Assets, EncodedImage, Handle, HdrImage, Model,
};
use vibe_core::App;
use vibe_renderer::Mesh;
use vibe_text::FontFile;

use super::Stores;
use crate::asset_loading::Named;
use crate::asset_queue::AssetQueue;

const MODEL: &str = "models/crate.gltf";
const WOOD: &str = "models/wood.png";
/// The corners of a triangle as 9 numbers of 32 bits, its 3 indices of 16 bits and 2 bytes
/// that fill up, in base 64.
const BUFFER: &str = "AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAAAAABAAIAAAA=";

fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 2, image::Rgba([200, 30, 30, 255]))
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG in memory");
    bytes
}

/// A model of one triangle whose material shows the picture file `wood.png` beside it.
fn gltf() -> Vec<u8> {
    let uri = format!("data:application/octet-stream;base64,{BUFFER}");
    let model = serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": 44, "uri": uri}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 36},
            {"buffer": 0, "byteOffset": 36, "byteLength": 6},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
             "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
            {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        "textures": [{"source": 0}],
        "images": [{"uri": "wood.png"}],
        "nodes": [{"mesh": 0}],
        "scenes": [{"nodes": [0]}],
        "scene": 0,
    });
    model.to_string().into_bytes()
}

fn read(file: &Path) -> io::Result<Vec<u8>> {
    match file.extension().and_then(|ending| ending.to_str()) {
        Some("gltf") => Ok(gltf()),
        Some("png") => Ok(png()),
        _ => Err(io::ErrorKind::NotFound.into()),
    }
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

fn models(app: &mut App) -> &mut Assets<Model> {
    app.world_mut().resource_mut::<Assets<Model>>().into_inner()
}

// REQ-ASSET-030, criterion 4
#[test]
fn req_asset_030_another_model_under_a_handle_does_not_show_the_picture_files_of_the_one_before() {
    let mut app = crate::Game::new()
        .resource(AssetReader::new(read))
        .into_app();
    app.world_mut().spawn(Mesh::asset(MODEL));
    settle(&mut app);
    let names = app.world().resource::<AssetNames>();
    let model: Handle<Model> = names.find(MODEL).expect("the model has a handle");
    let wood: Handle<EncodedImage> = names.find(WOOD).expect("its picture has a handle");
    let picture_of = |app: &App| {
        let stores = Stores::of(app.world());
        let data = stores.shared_model(model.id()).expect("the model");
        stores.image_of(model.id(), &data, 0)
    };
    assert_eq!(picture_of(&app), Some(wood.id()), "as it was loaded");

    // The game changes the model in place and leaves its textures as they are.
    let loaded = models(&mut app).get_mut(&model).expect("the model");
    loaded.emissive_luminance = 2.0;
    let from_file = loaded.clone();
    assert_eq!(picture_of(&app), Some(wood.id()), "still the same file");

    // Another model under the handle, which brings its picture with it.
    let mut own = from_file.clone();
    own.textures[0].path = None;
    own.textures[0].data = png();
    models(&mut app).insert_with_id(model.id(), own);
    assert_eq!(picture_of(&app), None, "its texture is its own bytes");

    // And one that names that file again.
    models(&mut app).insert_with_id(model.id(), from_file);
    assert_eq!(picture_of(&app), Some(wood.id()));
}

// REQ-ASSET-030, criterion 7
#[test]
fn req_asset_030_the_renderer_sees_a_store_that_a_game_filled_at_its_start() {
    let id = AssetId::generate();
    let picture = || EncodedImage::new(png()).expect("a picture");
    let mut prepared = Assets::new();
    prepared.insert_with_id(id, picture());
    let mut shown = Assets::new();
    shown.insert_with_id(id, picture());
    let (models, skies, fonts) = (
        Assets::<Model>::new(),
        Assets::<HdrImage>::new(),
        Assets::<FontFile>::new(),
    );
    let seen = Stores::new(&models, &shown, &skies, &fonts).outdated();
    assert!(!Stores::new(&models, &shown, &skies, &fonts).is_outdated(Named::Image(id), seen));

    let now = Stores::new(&models, &prepared, &skies, &fonts);
    assert_ne!(now.outdated(), seen, "the renderer looks at its copies");
    assert!(now.is_outdated(Named::Image(id), seen));
}
