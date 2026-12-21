//! The file of a surface of the world (`.vsurface`) as an asset that a `Surface` names:
//! loading, waiting, failing, holding, packs and scene files (REQ-AUDIO-010).

mod asset_files;

use std::io::Cursor;

use asset_files::*;
use serde_json::json;
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetRoot};
use vibe_engine::audio::{Hit, ModeShape};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, FieldKind, SceneDocument, SceneSources};
use vibe_engine::{assets_of_scenes, component_registry};

const WOOD_SURFACE: &str = "surfaces/wood.vsurface";
const TEXT: &str = include_str!("../../../assets/surfaces/wood.vsurface");

fn surface_files() -> Files {
    let files = Files::good();
    files.write(WOOD_SURFACE, TEXT.as_bytes().to_vec());
    files
}

fn surface_state(app: &App, name: &str) -> LoadState {
    let surfaces = app.world().resource::<Assets<SurfaceSounds>>();
    surfaces.load_state(&handle(app, name))
}

// REQ-AUDIO-010, criterion 7
#[test]
fn req_audio_010_an_entity_waits_for_the_file_of_its_surface() {
    let files = surface_files();
    files.close();
    let mut app = app(&files);
    let entity = app.world_mut().spawn(Surface::new(WOOD_SURFACE));
    app.update();
    assert!(has::<WaitingForAssets>(&app, entity));
    let handles = app.world().get::<SurfaceAssets>(entity).copied();
    let handles = handles.expect("the handle of the surface");
    assert_eq!(
        handles.sounds(),
        handle::<SurfaceSounds>(&app, WOOD_SURFACE)
    );
    files.open();
    settle(&mut app);
    app.update();
    assert_eq!(surface_state(&app, WOOD_SURFACE), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity) && !has::<FailedAssets>(&app, entity));
    let surfaces = app.world().resource::<Assets<SurfaceSounds>>();
    let wood = surfaces.get(&handles.sounds()).expect("the surface");
    let impact = wood.impact.expect("an impact");
    assert_eq!(impact.modes, ModeShape::Plate);
    let hit = Hit {
        speed: 2.0,
        size: impact.size,
        seed: 1,
    };
    assert!(!impact.render(hit, 48_000).is_empty());
    assert_eq!(files.reads_of(WOOD_SURFACE), 1);
}

// REQ-AUDIO-010, criterion 7
#[test]
fn req_audio_010_a_surface_that_is_wrong_fails_once_with_the_line() {
    let wrong = "surfaces/wrong.vsurface";
    let files = surface_files();
    files.write(
        wrong,
        b"[impact]\nfundamental = 200.0\nsize = 'big'\n".to_vec(),
    );
    let mut app = app(&files);
    let reasons = [
        (wrong, "line 3: invalid type"),
        ("surfaces/missing.vsurface", "no such file"),
    ];
    let entities = reasons.map(|(name, _)| app.world_mut().spawn(Surface::new(name)));
    settle(&mut app);
    for ((name, reason), entity) in reasons.into_iter().zip(entities) {
        let LoadState::Failed(found) = surface_state(&app, name) else {
            panic!("{name} did not fail");
        };
        assert!(found.contains(reason), "{name}: {found}");
        assert!(has::<FailedAssets>(&app, entity), "{name}");
        app.update();
        assert_eq!(files.reads_of(name), 1);
    }
}

// REQ-AUDIO-010, criterion 7
#[test]
fn req_audio_010_a_game_holds_a_surface_without_an_entity() {
    let files = surface_files();
    let mut app = app(&files);
    let held: Handle<SurfaceSounds> = {
        let world = app.world_mut();
        let mut names = world.remove_resource::<AssetNames>().expect("the names");
        let mut holds = world.resource_mut::<AssetHolds>();
        let held = holds.hold(&mut names, WOOD_SURFACE);
        world.insert_resource(names);
        held
    };
    settle(&mut app);
    let surfaces = app.world().resource::<Assets<SurfaceSounds>>();
    assert!(surfaces.get(&held).is_some());
}

fn level() -> SceneDocument {
    let mut scene = SceneDocument::new("Level");
    let surface = ComponentData::from(json!({ "file": WOOD_SURFACE }));
    let lid = EntityData::with_id(Uuid::from_u128(1), "Lid");
    scene.entities = vec![lid.with_component("Surface", surface)];
    scene
}

// REQ-AUDIO-010, criterion 8
#[test]
fn req_audio_010_the_file_of_a_surface_goes_into_the_pack_of_a_scene() {
    let files = surface_files();
    let root = AssetRoot::default();
    let sources = SceneSources::new(move |_| Ok(level()));
    let found = assets_of_scenes(&["a.vscene"], &sources, &root, &files.reader());
    let found = found.expect("the assets are found");
    let names: Vec<&str> = found.names().collect();
    assert_eq!(names, [WOOD_SURFACE]);
    assert_eq!(
        found
            .named_by(WOOD_SURFACE)
            .map(|by| by.entity_name.as_str()),
        Some("Lid")
    );

    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&root, &files.reader(), &names, &mut pack, &mut index)
        .expect("the pack is built");
    let mut app = Game::new()
        .scene_document(level())
        .asset_pack_bytes(pack.into_inner(), index)
        .into_app();
    settle(&mut app);
    app.update();
    assert_eq!(surface_state(&app, WOOD_SURFACE), LoadState::Loaded);
}

// REQ-AUDIO-010, criterion 8
#[test]
fn req_audio_010_a_scene_file_gives_back_the_surface_and_the_editor_offers_its_files() {
    let mut app = Game::new().scene_document(level()).into_app();
    app.update();
    let world = app.world_mut();
    let mut surfaces = world.query::<&Surface>();
    assert_eq!(
        surfaces.iter(world).collect::<Vec<_>>(),
        [&Surface::new(WOOD_SURFACE)]
    );
    let types = component_registry().component_types();
    let surface = types.get("Surface").expect("the type is described");
    assert_eq!(
        surface.kind_of("file"),
        Some(&FieldKind::asset(&["vsurface"]))
    );
}

#[test]
fn req_audio_027_water_surface_round_trip() {
    let name = "surfaces/water.vsurface";
    let files = Files::good();
    let text = include_str!("../../../assets/surfaces/water.vsurface");
    files.write(name, text.as_bytes().to_vec());
    let mut scene = SceneDocument::new("Pool");
    scene.entities = vec![EntityData::with_id(Uuid::from_u128(1), "Pool")
        .with_component("Surface", ComponentData::from(json!({"file": name})))];
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(
        &AssetRoot::default(),
        &files.reader(),
        &[name],
        &mut pack,
        &mut index,
    )
    .expect("water pack");
    let mut packed = Game::new()
        .scene_document(scene)
        .asset_pack_bytes(pack.into_inner(), index)
        .into_app();
    settle(&mut packed);
    packed.update();
    let mut loose = app(&files);
    loose.world_mut().spawn(Surface::new(name));
    settle(&mut loose);
    loose.update();
    let hit = Hit {
        speed: 3.0,
        size: 0.4,
        seed: 1,
    };
    let samples = |app: &App| {
        let stores = app.world().resource::<Assets<SurfaceSounds>>();
        let surface = stores.get(&handle(app, name)).expect("water");
        let desc = surface.impact.expect("impact");
        assert_eq!(desc.modes, ModeShape::Water);
        desc.render(hit, 48000)
    };
    assert_eq!(samples(&packed), samples(&loose));
}
