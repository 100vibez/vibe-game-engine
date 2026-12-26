//! An asset is named by the identity in its `.vmeta`, and is found where its file is now
//! (REQ-ASSET-014).

mod asset_files;
#[path = "asset_identity/kinds.rs"]
mod kinds;
#[path = "asset_identity/roots.rs"]
mod roots;

use std::fs;
use std::path::{Path, PathBuf};

use asset_files::*;
use uuid::Uuid;
use vibe_engine::assets::project::{Project, ProjectPacks};
use vibe_engine::assets::{
    load_or_create_vmeta, vmeta_path_for, AssetGuid, AssetReader, AssetRoot, AssetTypeId, HdrImage,
    IdentityName, Model, ProjectDescriptor,
};
use vibe_engine::core::Name;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};

/// A folder in the temporary folder that no other test uses, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("vibe-identity-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the folder is made");
        Self(folder)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes an asset and its `.vmeta`, and gives the name with its identity and with `hint`.
fn write(root: &Path, name: &str, bytes: &[u8]) -> String {
    let file = root.join(name);
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    fs::write(&file, bytes).expect("the asset is written");
    let metadata = load_or_create_vmeta(&file, AssetTypeId::Unknown).expect("it is written");
    identity(metadata.guid, name)
}

fn identity(guid: AssetGuid, hint: &str) -> String {
    IdentityName::new(guid).with_hint(hint).to_string()
}

/// Moves an asset together with its `.vmeta`.
fn move_asset(root: &Path, from: &str, to: &str) {
    let (from, to) = (root.join(from), root.join(to));
    fs::create_dir_all(to.parent().expect("a folder")).expect("the folder is made");
    fs::rename(&from, &to).expect("the asset is moved");
    fs::rename(vmeta_path_for(&from), vmeta_path_for(&to)).expect("its metadata is moved");
}

/// A folder with a model, the picture that the model names, a second picture and a sky, and the
/// identities of the model, the second picture and the sky.
fn content(test: &str) -> (Folder, [String; 3]) {
    let folder = Folder::new(test);
    let root = folder.path();
    write(root, WOOD, &one_colour_png([90, 60, 30, 255]));
    let model = write(root, MODEL, triangle("../textures/wood.png").as_bytes());
    let stone = write(root, "textures/stone.png", &png());
    let day = write(root, DAY, &hdr());
    (folder, [model, stone, day])
}

fn game(root: &Path) -> App {
    Game::new().resource(AssetRoot::new(root)).into_app()
}

fn reason_of(app: &App, name: &str) -> String {
    let state = image_state(app, name);
    state.error().unwrap_or("not failed").to_owned()
}

/// Spawns one user of each of the three assets and checks that they are loaded.
fn all_load(app: &mut App, [model, stone, day]: &[String; 3]) {
    let world = app.world_mut();
    world.spawn(Mesh::asset(model));
    world.spawn(textured(stone, None));
    world.spawn(sky(day));

    settle(app);

    let models = app.world().resource::<Assets<Model>>();
    let found = models
        .get(&handle(app, model))
        .map(|model| model.meshes.len());
    assert_eq!(found, Some(1));
    assert_eq!(image_state(app, stone), LoadState::Loaded);
    let skies = app.world().resource::<Assets<HdrImage>>();
    assert_eq!(skies.load_state(&handle(app, day)), LoadState::Loaded);
}

/// Criteria 1 and 4: a component names an asset by its identity, with a hint or without, and by
/// its path. All are one handle, and the file is read once.
#[test]
fn req_asset_014_a_path_and_an_identity_are_one_asset() {
    let (folder, [_, stone, _]) = content("one");
    let files = Files::good();
    let mut app = Game::new()
        .resource(AssetRoot::new(folder.path()))
        .resource(AssetReader::new({
            let (files, root) = (files.reader(), folder.path().to_owned());
            move |file: &Path| files.read(file.strip_prefix(&root).unwrap_or(file))
        }))
        .into_app();
    let bare = stone.split('?').next().expect("a name").to_owned();
    let names = [&stone, &bare, "textures/stone.png"];
    for name in names {
        app.world_mut().spawn(textured(name, None));
    }

    settle(&mut app);

    let handles = names.map(|name| handle::<EncodedImage>(&app, name));
    assert!(handles.iter().all(|handle| *handle == handles[0]));
    assert_eq!(image_state(&app, &bare), LoadState::Loaded);
    assert_eq!(files.reads_of("textures/stone.png"), 1);
}

/// Criteria 2 and 3: after a move of a file and its `.vmeta`, the same names find it in the next
/// run. The hints are old then.
#[test]
fn req_asset_014_a_moved_asset_is_found_by_the_same_name() {
    let (folder, names) = content("moved");
    all_load(&mut game(folder.path()), &names);
    // The model names its picture by a path against its own folder.
    move_asset(folder.path(), MODEL, "chess/white king.gltf");
    move_asset(
        folder.path(),
        "textures/stone.png",
        "chess/board #2/stein ö.png",
    );
    move_asset(folder.path(), DAY, "day.hdr");

    all_load(&mut game(folder.path()), &names);
}

/// Criteria 5 and 6, and a file that is gone while its `.vmeta` is there, as content that is
/// fetched is: each is an asset that failed, with an error that says what is wrong.
#[test]
fn req_asset_014_an_identity_that_gives_no_asset_is_an_error_that_names_it() {
    let (folder, [_, stone, _]) = content("wrong");
    let root = folder.path();
    let unknown = AssetGuid::new();
    // The hint is the path of a file that is there. It must not be taken.
    let gone = identity(unknown, WOOD);
    let missing = write(root, "textures/fetched.png", &png());
    fs::remove_file(root.join("textures/fetched.png")).expect("the file is removed");
    let (file, copy) = (root.join("textures/stone.png"), root.join("copy.png"));
    fs::copy(&file, &copy).expect("a copy");
    fs::copy(vmeta_path_for(&file), vmeta_path_for(&copy)).expect("a copy");
    let mut app = game(root);
    for name in [&gone, &missing, &stone] {
        app.world_mut().spawn(textured(name, None));
    }

    settle(&mut app);

    let parts = [
        (&gone, vec![unknown.to_string(), WOOD.to_owned()]),
        (
            &missing,
            vec!["textures/fetched.png".to_owned(), "is missing".to_owned()],
        ),
        (
            &stone,
            vec!["textures/stone.png".to_owned(), "copy.png".to_owned()],
        ),
    ];
    for (name, parts) in parts {
        let reason = reason_of(&app, name);
        assert!(parts.iter().all(|part| reason.contains(part)), "{reason}");
    }
}

fn with<T: serde::Serialize>(name: &str, component: &str, value: &T) -> EntityData {
    let data = ComponentData::from_value(value).expect("the component is written");
    EntityData::with_id(Uuid::new_v4(), name).with_component(component, data)
}

fn save(root: &Path, name: &str, entities: Vec<EntityData>) -> String {
    let mut scene = SceneDocument::new(name);
    scene.entities = entities;
    let text = scene.to_json().expect("the scene is written");
    write(root, name, text.as_bytes())
}

fn names_of(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&Name>();
    let mut names: Vec<_> = query
        .iter(world)
        .map(|name| name.as_str().to_owned())
        .collect();
    names.sort();
    names
}

/// A project whose first scene shows a model and an instance of a second scene, both by their
/// identities. The second scene shows a picture so.
fn make_project(root: &Path) -> String {
    let content = root.join("Content");
    write(&content, WOOD, &one_colour_png([90, 60, 30, 255]));
    let model = write(&content, MODEL, triangle("../textures/wood.png").as_bytes());
    let stone = write(&content, "textures/stone.png", &png());
    let board = with("Board", "Material", &textured(&stone, None));
    let room = save(root, "Content/Scenes/Room.vscene", vec![board]);
    let king = with("King", "Mesh", &Mesh::asset(&model));
    let place = EntityData::with_id(Uuid::new_v4(), "Place").with_instance(room);
    save(root, "Content/Scenes/Start.vscene", vec![king, place]);
    let mut project = ProjectDescriptor::new("Game");
    project.startup.default_scene = Some("Scenes/Start.vscene".to_owned());
    let saved = project.save(&root.join("Game.vproject"));
    saved.expect("the project file is written");
    stone
}

fn game_on(folder: &Path) -> Game {
    Game::new().project(Project::open(folder).expect("the project opens"))
}

/// Criteria 3 and 7: the scenes of a project name each other and their assets by identity. After
/// a move of all of them the same scenes run from the files, and from the packs that are built
/// of them, where no `.vmeta` is.
#[test]
fn req_asset_014_a_project_runs_after_a_move_from_its_files_and_from_its_packs() {
    let folder = Folder::new("project");
    let (root, out) = (folder.path().join("Game"), folder.path().join("Build"));
    fs::create_dir_all(&root).expect("the folder is made");
    let stone = make_project(&root);
    move_asset(
        &root,
        "Content/Scenes/Room.vscene",
        "Content/Rooms/Hall.vscene",
    );
    move_asset(
        &root,
        "Content/textures/stone.png",
        "Content/Rooms/board.png",
    );
    move_asset(
        &root,
        &format!("Content/{MODEL}"),
        "Content/Pieces/king.gltf",
    );

    let report = game_on(&root)
        .build_packs(&out)
        .expect("the packs are built");

    let mut packed = report.assets.names.clone();
    packed.sort();
    let expected = ["Pieces/king.gltf", "Rooms/board.png", WOOD];
    assert_eq!(packed, expected.map(|name| format!("Content/{name}")));
    assert_eq!(report.packs, ProjectPacks::in_folder(&out));
    fs::copy(root.join("Game.vproject"), out.join("Game.vproject")).expect("copied");
    for folder in [&root, &out] {
        let mut app = game_on(folder).into_app();
        settle(&mut app);
        settle(&mut app);
        let names = names_of(&mut app);
        for name in ["Board", "King", "Place"] {
            assert!(names.iter().any(|found| found == name), "{names:?}");
        }
        let place = folder.display();
        assert_eq!(image_state(&app, &stone), LoadState::Loaded, "{place}");
        assert_eq!(
            handle::<EncodedImage>(&app, &stone),
            handle::<EncodedImage>(&app, "Content/Rooms/board.png")
        );
    }
}

/// Criteria 5 and 6 for a pack: an identity that gives no asset stops the build of the packs.
#[test]
fn req_asset_014_a_build_with_an_identity_that_gives_no_asset_fails() {
    let folder = Folder::new("build");
    let (root, out) = (folder.path().join("Game"), folder.path().join("Build"));
    fs::create_dir_all(&root).expect("the folder is made");
    make_project(&root);
    let stone = root.join("Content/textures/stone.png");
    let guid = fs::read_to_string(vmeta_path_for(&stone)).expect("the metadata");
    let copy = root.join("Content/copy.png");
    fs::copy(&stone, &copy).expect("a copy");
    fs::copy(vmeta_path_for(&stone), vmeta_path_for(&copy)).expect("a copy");

    let shared = game_on(&root).build_packs(&out).expect_err("two assets");
    for file in [&stone, &copy] {
        fs::remove_file(vmeta_path_for(file)).expect("removed");
    }
    let unknown = game_on(&root).build_packs(&out).expect_err("no asset");

    let shared = shared.to_string();
    assert!(shared.contains("Content/copy.png"), "{shared}");
    assert!(shared.contains("Content/textures/stone.png"), "{shared}");
    let unknown = unknown.to_string();
    let guid = guid
        .split('"')
        .find(|part| part.len() == 36)
        .expect("a GUID");
    assert!(unknown.contains(guid), "{unknown}");
}

/// The names of the entities after the game changed to the scene `name`, or why it did not.
fn after_change(folder: &Path, name: &str, in_background: bool) -> Result<Vec<String>, String> {
    let mut app = game_on(folder).into_app();
    app.update();
    let scene = SceneSource::File(name.into());
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let request = if in_background {
        scenes.change_to_in_background(scene)
    } else {
        scenes.change_to(scene)
    };
    for _ in 0..500 {
        app.update();
        match app.world().resource::<Scenes>().state(request) {
            SceneState::Loaded(_) => return Ok(names_of(&mut app)),
            SceneState::Failed(error) => return Err(error.to_string()),
            _ => std::thread::sleep(std::time::Duration::from_millis(2)),
        }
    }
    Err("not loaded in time".to_owned())
}

/// REQ-EDITOR-299, criterion 7: a game asks for a scene by its identity, as a component of the
/// game can name it. The scene is found after a move, from its file and from a build.
#[test]
fn req_editor_299_a_game_changes_to_a_scene_by_its_identity() {
    let folder = Folder::new("change");
    let (root, out) = (folder.path().join("Game"), folder.path().join("Build"));
    fs::create_dir_all(&root).expect("the folder is made");
    make_project(&root);
    let lamp = with("Lamp", "Material", &Material::default());
    let tower = save(&root, "Content/Scenes/Tower.vscene", vec![lamp]);
    move_asset(
        &root,
        "Content/Scenes/Tower.vscene",
        "Content/Levels/High #1.vscene",
    );
    game_on(&root)
        .build_packs(&out)
        .expect("the packs are built");
    fs::copy(root.join("Game.vproject"), out.join("Game.vproject")).expect("copied");
    let unknown = identity(AssetGuid::new(), "Content/Scenes/Gone.vscene");

    for folder in [&root, &out] {
        for in_background in [false, true] {
            let place = format!("{} {in_background}", folder.display());
            let names = after_change(folder, &tower, in_background);
            assert_eq!(names, Ok(vec!["Lamp".to_owned()]), "{place}");
            let error = after_change(folder, &unknown, in_background).expect_err("no scene");
            assert!(error.contains("no asset has the GUID"), "{error}");
            assert!(error.contains("Content/Scenes/Gone.vscene"), "{error}");
        }
    }
}

/// REQ-EDITOR-299, criterion 7, for a world: it is opened by the identity of its scene.
#[test]
fn req_editor_299_a_game_opens_a_world_by_its_identity() {
    let folder = Folder::new("world");
    let root = folder.path();
    let lamp = with("Lamp", "Material", &Material::default());
    let town = save(root, "worlds/town.vscene", vec![lamp]);
    move_asset(root, "worlds/town.vscene", "worlds/city.vscene");
    let open = |name: &str| {
        let mut app = game(root);
        app.update();
        let world = app.world_mut().resource_mut::<Worlds>().open(name);
        settle(&mut app);
        (
            app.world().resource::<Worlds>().state(world),
            names_of(&mut app),
        )
    };

    let (state, names) = open(&town);
    let (unknown, _) = open(&identity(AssetGuid::new(), "worlds/gone.vscene"));

    assert!(state.is_open());
    assert_eq!(names, ["Lamp"]);
    assert!(unknown.is_failed());
}
