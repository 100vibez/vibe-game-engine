//! The tiles of a layer of a tile map as an asset: loading, waiting, failing, packs and scene
//! files (REQ-ASSET-028).

mod asset_files;
mod sheet_files;

use std::io::Cursor;

use asset_files::*;
use serde_json::json;
use sheet_files::*;
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetRoot};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, FieldKind, SceneDocument, SceneSources};
use vibe_engine::{assets_of_scenes, component_registry};

const NAME: &str = "TileLayer";
const MAP: &str = "levels/ground.vtiles";
const TILES: &str = "tiles = '''\n0 1 .\n4 5 7xr\n'''\n";

fn tile_files() -> asset_files::Files {
    let files = sheet_files();
    files.write(MAP, TILES.as_bytes().to_vec());
    files
}

fn tiles_state(app: &App, name: &str) -> LoadState {
    let tiles = app.world().resource::<Assets<TileGrid>>();
    tiles.load_state(&handle(app, name))
}

// REQ-ASSET-028, criterion 3
#[test]
fn req_asset_028_an_entity_waits_for_the_tiles_the_sheet_and_its_picture() {
    let files = tile_files();
    files.close();
    let mut app = still_app(&files);
    let entity = app.world_mut().spawn(TileLayer::new(MAP, HERO));
    app.update();
    assert!(has::<WaitingForAssets>(&app, entity));
    let handles = app.world().get::<TileLayerAssets>(entity).copied();
    let handles = handles.expect("the handles of the layer");
    assert_eq!(handles.map(), Some(handle::<TileGrid>(&app, MAP)));
    assert_eq!(handles.sheet(), Some(handle::<Sheet>(&app, HERO)));
    files.open();
    settle(&mut app);
    app.update();
    assert_eq!(tiles_state(&app, MAP), LoadState::Loaded);
    assert_eq!(image_state(&app, PICTURE), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity) && !has::<FailedAssets>(&app, entity));
    let grid = app.world().resource::<Assets<TileGrid>>();
    let grid = grid.get(&handle(&app, MAP)).expect("the tiles");
    assert_eq!((grid.columns(), grid.rows()), (3, 2));
    assert_eq!(files.reads_of(MAP), 1);
}

// REQ-ASSET-028, criteria 2 and 3
#[test]
fn req_asset_028_tiles_that_are_wrong_fail_once_with_the_line() {
    let wrong = "levels/wrong.vtiles";
    let files = tile_files();
    files.write(wrong, b"tiles = '''\n0 1\n2\n'''\n".to_vec());
    let mut app = still_app(&files);
    let reasons = [
        (wrong, "line 3: the row has 1 tiles"),
        ("levels/missing.vtiles", "no such file"),
    ];
    let entities = reasons.map(|(name, _)| app.world_mut().spawn(TileLayer::new(name, HERO)));
    settle(&mut app);
    for ((name, reason), entity) in reasons.into_iter().zip(entities) {
        let LoadState::Failed(found) = tiles_state(&app, name) else {
            panic!("{name} did not fail");
        };
        assert!(found.contains(reason), "{name}: {found}");
        assert!(has::<FailedAssets>(&app, entity), "{name}");
        app.update();
        assert_eq!(files.reads_of(name), 1);
    }
}

fn level() -> SceneDocument {
    let mut scene = SceneDocument::new("Level");
    let layer = ComponentData::from(json!({ "map": MAP, "sheet": HERO }));
    let ground = EntityData::with_id(Uuid::from_u128(1), "Ground");
    scene.entities = vec![ground.with_component(NAME, layer)];
    scene
}

fn sources(scene: SceneDocument) -> SceneSources {
    SceneSources::new(move |_| Ok(scene.clone()))
}

// REQ-ASSET-028, criterion 4
#[test]
fn req_asset_028_the_tiles_the_sheet_and_its_picture_go_into_the_pack_of_a_scene() {
    let files = tile_files();
    let root = AssetRoot::default();
    let found = assets_of_scenes(&["a.vscene"], &sources(level()), &root, &files.reader());
    let found = found.expect("the assets are found");
    let names: Vec<&str> = found.names().collect();
    assert_eq!(names, [MAP, PICTURE, HERO]);
    for name in &names {
        let by = found.named_by(name).expect("an entity");
        assert_eq!(by.entity_name, "Ground", "{name}");
    }

    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&root, &files.reader(), &names, &mut pack, &mut index)
        .expect("the pack is built");
    let mut app = Game::new()
        .scene_document(level())
        .asset_pack_bytes(pack.into_inner(), index)
        .into_app();
    settle(&mut app);
    app.update();
    assert_eq!(tiles_state(&app, MAP), LoadState::Loaded);
    let world = app.world_mut();
    let mut waiting = world.query::<(&TileLayer, Option<&WaitingForAssets>)>();
    let layers: Vec<_> = waiting.iter(world).collect();
    assert_eq!(layers.len(), 1);
    assert!(layers[0].1.is_none(), "the layer does not wait");
}

// REQ-ASSET-028, criterion 5
#[test]
fn req_asset_028_a_scene_file_gives_back_the_layer_and_the_editor_offers_its_files() {
    let mut app = Game::new().scene_document(level()).into_app();
    app.update();
    let world = app.world_mut();
    let mut layers = world.query::<&TileLayer>();
    assert_eq!(
        layers.iter(world).collect::<Vec<_>>(),
        [&TileLayer::new(MAP, HERO)]
    );

    let types = component_registry().component_types();
    let layer = types.get(NAME).expect("the type is described");
    assert_eq!(layer.kind_of("map"), Some(&FieldKind::asset(&["vtiles"])));
    assert_eq!(layer.kind_of("sheet"), Some(&FieldKind::asset(&["vsheet"])));
    assert_eq!(layer.default["tile_size"], json!([1.0, 1.0]));
    assert!(layer.default.get("changes").is_none());
}
