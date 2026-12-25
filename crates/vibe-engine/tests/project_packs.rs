//! A game writes the packs of its project (REQ-ASSET-024), and a game started on a build
//! reads its scenes and assets from the packs (REQ-ASSET-025).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run with
//! `App::update`.

mod asset_files;

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vibe_engine::assets::project::{Project, ProjectPacks};
use vibe_engine::assets::{
    read_model, AssetPath, AssetReader, AssetRoot, Model, ProjectDescriptor,
};
use vibe_engine::core::Name;
use vibe_engine::ecs::*;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};
use vibe_engine::{BuildPacksError, Game, InitialSceneError, SceneAssetsError};

/// A component type of the game, which the engine does not know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Spinner {
    speed: f32,
}
vibe_engine::component!(Spinner);

const STONE: &str = "Content/Textures/stone.png";
const STONE_BYTES: &[u8] = b"not a real picture";

/// A folder in the temporary folder that no other test uses, removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("vibe-packs-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the folder is made");
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn with<T: Serialize>(entity: EntityData, name: &str, component: &T) -> EntityData {
    let data = ComponentData::from_value(component).expect("the component is written");
    entity.with_component(name, data)
}

fn write_scene(root: &Path, name: &str, entities: Vec<EntityData>) {
    let mut scene = SceneDocument::new(name);
    scene.entities = entities;
    let file = root.join(format!("Content/Scenes/{name}.vscene"));
    fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
    scene.save(&file).expect("the scene is written");
}

/// A project `Game` in `root` that starts on `Start`, with a floor that shows `picture`
/// and a crate with the game's `Spinner`, and a second scene `Two`.
fn make_project(root: &Path, picture: &str) {
    let material = Material {
        base_color_texture: Some(picture.to_owned()),
        ..Material::default()
    };
    let floor = with(
        EntityData::with_id(Uuid::new_v4(), "Floor"),
        "Material",
        &material,
    );
    let spinner = Spinner { speed: 2.0 };
    let crate_ = with(
        EntityData::with_id(Uuid::new_v4(), "Crate"),
        "Spinner",
        &spinner,
    );
    write_scene(root, "Start", vec![floor, crate_]);
    write_scene(
        root,
        "Two",
        vec![EntityData::with_id(Uuid::new_v4(), "Tree")],
    );
    let stone = root.join(STONE);
    fs::create_dir_all(stone.parent().expect("a folder")).expect("the folder is made");
    fs::write(&stone, STONE_BYTES).expect("the picture is written");
    let mut project = ProjectDescriptor::new("Game");
    project.startup.default_scene = Some("Scenes/Start.vscene".to_owned());
    project
        .save(&root.join("Game.vproject"))
        .expect("the project file is written");
}

fn game_on(folder: &Path) -> Game {
    let project = Project::open(folder).expect("the project opens");
    Game::new()
        .register_component::<Spinner>("Spinner")
        .project(project)
}

/// A build of the project in `root`, in `build`: the packs and the project file.
fn build(root: &Path, build: &Path) -> vibe_engine::ProjectPacksReport {
    let report = game_on(root)
        .build_packs(build)
        .expect("the packs are built");
    fs::copy(root.join("Game.vproject"), build.join("Game.vproject")).expect("copied");
    report
}

fn names(world: &mut World) -> Vec<String> {
    let mut names: Vec<String> = world
        .query::<&Name>()
        .iter(world)
        .map(|name| name.as_str().to_owned())
        .collect();
    names.sort();
    names
}

/// Criteria 1, 2 and 3: the packs hold every scene of the project and the assets that
/// they name, by their paths against the folder of the project.
#[test]
fn req_asset_024_the_packs_hold_the_scenes_and_their_assets() {
    let folder = Folder::new("hold");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    let out = folder.0.join("Build");

    let report = build(&root, &out);

    assert_eq!(report.packs, ProjectPacks::in_folder(&out));
    let scenes: Vec<&str> = report
        .scenes
        .scenes
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(
        scenes,
        ["Content/Scenes/Start.vscene", "Content/Scenes/Two.vscene"]
    );
    assert_eq!(report.assets.names, [STONE]);
    let build = AssetRoot::new(&out);
    let reader =
        AssetReader::of_pack_files(&report.packs.assets, &report.packs.asset_index, &build)
            .expect("the pack of assets opens");
    let read = reader
        .read(build.file_of(STONE))
        .expect("the picture is in the pack");
    assert_eq!(read, STONE_BYTES);
}

/// Criterion 4: a scene that names an asset that is not there stops the build.
#[test]
fn req_asset_024_a_missing_asset_fails_the_build() {
    let folder = Folder::new("missing");
    let root = folder.0.join("Game");
    make_project(&root, "Content/Textures/missing.png");

    let built = game_on(&root).build_packs(&folder.0.join("Build"));

    let error = built.expect_err("the build fails");
    assert!(matches!(
        error,
        BuildPacksError::Assets(SceneAssetsError::Asset { .. })
    ));
    assert!(error.to_string().contains("missing.png"), "{error}");
    let no_project = Game::new().build_packs(&folder.0.join("Build"));
    assert!(matches!(no_project, Err(BuildPacksError::NoProject)));
}

/// A model that only the code of the game names, the picture that it shows, and a sound.
const COIN: &str = "Content/Models/coin.gltf";
const GOLD: &str = "Content/Textures/gold.png";
const WIN: &str = "Content/Sounds/win.ogg";
const WIN_BYTES: &[u8] = b"not a real sound";

/// Writes the files of [`COIN`], [`GOLD`] and [`WIN`] into the project in `root`. No scene
/// names them.
fn write_assets_of_the_code(root: &Path) {
    let coin = asset_files::triangle("../Textures/gold.png").into_bytes();
    for (name, bytes) in [
        (COIN, coin),
        (GOLD, asset_files::png()),
        (WIN, WIN_BYTES.to_vec()),
    ] {
        let file = root.join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("the folder is made");
        fs::write(file, bytes).expect("the file is written");
    }
}

/// Criterion 7: the assets that only the code of the game names are in the pack, a model
/// with the picture that it shows, and are read from the pack alone. Without their names
/// the build leaves them out.
#[test]
fn req_asset_024_the_assets_that_only_the_code_names_are_packed() {
    let folder = Folder::new("code");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    write_assets_of_the_code(&root);
    let out = folder.0.join("Build");
    assert_eq!(build(&root, &out).assets.names, [STONE]);

    let game = game_on(&root)
        .assets_named_by_code([COIN])
        .assets_named_by_code([WIN.to_owned()]);
    let report = game.build_packs(&out).expect("the packs are built");

    assert_eq!(report.assets.names, [COIN, WIN, GOLD, STONE]);
    // The folder of the build has no asset file, so only the pack answers.
    let build = AssetRoot::new(&out);
    let (pack, index) = (&report.packs.assets, &report.packs.asset_index);
    let reader = AssetReader::of_pack_files(pack, index, &build).expect("the pack opens");
    let coin = read_model(&reader, build.file_of(COIN)).expect("the model is in the pack");
    assert_eq!(coin.meshes[0].parts[0].positions.len(), 3);
    let read = |name: &str| reader.read(build.file_of(name));
    assert_eq!(read(GOLD).expect("the picture"), asset_files::png());
    assert_eq!(read(WIN).expect("the sound"), WIN_BYTES);
    // The model of the pack names its picture by the name that the pack has it under.
    let picture = coin.textures[0].path.as_deref().expect("a picture file");
    let picture = picture.strip_prefix(&out).expect("a file of the build");
    assert_eq!(AssetPath::new(picture.to_string_lossy()).as_str(), GOLD);
}

/// Criterion 7, with REQ-ASSET-025: a game on the build, with no file of the project
/// beside it, loads a model that only its code names, with the picture that it shows.
#[test]
fn req_asset_024_a_game_on_the_build_loads_an_asset_that_only_the_code_names() {
    let folder = Folder::new("code_runs");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    write_assets_of_the_code(&root);
    let out = folder.0.join("Build");
    let game = game_on(&root).assets_named_by_code([COIN, WIN]);
    let report = game.build_packs(&out).expect("the packs are built");
    assert_eq!(report.assets.names, [COIN, WIN, GOLD, STONE]);
    fs::copy(root.join("Game.vproject"), out.join("Game.vproject")).expect("copied");
    assert!(!out.join("Content").exists());

    let mut app = game_on(&out).into_app();
    let coin = app.world_mut().spawn(Mesh::asset(COIN));
    asset_files::settle(&mut app);
    asset_files::settle(&mut app);

    let models = app.world().resource::<Assets<Model>>();
    let model = asset_files::handle::<Model>(&app, COIN);
    assert_eq!(models.load_state(&model), LoadState::Loaded);
    assert_eq!(models.get(&model).map(|model| model.meshes.len()), Some(1));
    assert_eq!(asset_files::image_state(&app, GOLD), LoadState::Loaded);
    assert!(!asset_files::has::<FailedAssets>(&app, coin));
}

/// Criterion 7: a name of the code that is absolute, or that leaves the folder of the
/// project, also for a file in the folder, or that is a scene, fails the build with an error
/// that gives the name. Nothing is written.
#[test]
fn req_asset_024_a_name_of_the_code_that_a_build_cannot_take_fails_the_build() {
    let folder = Folder::new("code_refused");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    write_assets_of_the_code(&root);
    let out = folder.0.join("Build");
    let coin_file = root.join(COIN);
    let coin_file = coin_file.to_string_lossy();
    let back = "../Game/Content/Models/coin.gltf";

    for outside in [coin_file.as_ref(), back, "../Elsewhere/coin.gltf"] {
        let game = game_on(&root).assets_named_by_code([COIN, outside]);
        let error = game.build_packs(&out).expect_err("the build fails");
        let refused = matches!(
            &error,
            BuildPacksError::Assets(SceneAssetsError::OutsideTheRoot { name, .. }) if name == outside
        );
        assert!(refused && error.to_string().contains(outside), "{error:?}");
    }
    let scene = "Content/Scenes/Two.vscene";
    let game = game_on(&root).assets_named_by_code([scene]);
    let error = game.build_packs(&out).expect_err("the build fails");
    let refused = matches!(
        &error,
        BuildPacksError::Assets(SceneAssetsError::ListedScene { name }) if name == scene
    );
    assert!(
        refused && error.to_string().contains("content folders"),
        "{error:?}"
    );
    assert!(!out.exists(), "nothing is written");
}

/// Every file of a folder with its bytes, sorted by name.
fn files_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let entries = fs::read_dir(folder).expect("the folder is read");
    let mut files: Vec<(String, Vec<u8>)> = entries
        .map(|entry| entry.expect("an entry").path())
        .map(|file| {
            let name = file.file_name().expect("a name").to_string_lossy();
            (name.into_owned(), fs::read(&file).expect("a file"))
        })
        .collect();
    files.sort();
    files
}

/// A build of `game` into `out` fails, and the files of `out` stay `earlier`.
fn fails_and_leaves(game: Game, out: &Path, earlier: &[(String, Vec<u8>)]) -> BuildPacksError {
    let error = game.build_packs(out).expect_err("the build fails");
    assert!(files_of(out) == earlier, "{error}");
    error
}

/// Criteria 4 and 7: a build that fails for a name of the code, for an asset of a scene or
/// for a scene leaves the files of an earlier build as they were, also when a scene and the
/// names of the code changed since.
#[test]
fn req_asset_024_a_build_that_fails_leaves_an_earlier_build_as_it_was() {
    let folder = Folder::new("earlier");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    write_assets_of_the_code(&root);
    let bare = "Content/Models/bare.gltf";
    let model = asset_files::triangle("../Textures/none.png");
    fs::write(root.join(bare), model).expect("the model is written");
    let out = folder.0.join("Build");
    build(&root, &out);
    let earlier = files_of(&out);
    assert_eq!(earlier.len(), 5);
    // A build that went on would write another pack of scenes, and with a name of the
    // code another pack of assets.
    let bush = EntityData::with_id(Uuid::new_v4(), "Bush");
    write_scene(&root, "Two", vec![bush]);

    let wrong = [
        "Content/Sounds/gone.ogg",
        "Content/Models/gone.gltf",
        bare,
        "../Elsewhere/coin.gltf",
        "Content/Scenes/Two.vscene",
    ];
    for wrong in wrong {
        let game = game_on(&root).assets_named_by_code([COIN, wrong]);
        fails_and_leaves(game, &out, &earlier);
    }
    let wall = Material {
        base_color_texture: Some("Content/Textures/none.png".to_owned()),
        ..Material::default()
    };
    let wall = with(
        EntityData::with_id(Uuid::new_v4(), "Wall"),
        "Material",
        &wall,
    );
    write_scene(&root, "Three", vec![wall]);
    fails_and_leaves(game_on(&root), &out, &earlier);
    fs::remove_file(root.join("Content/Scenes/Three.vscene")).expect("removed");

    // A scene that cannot be built, with a name of the code that would change the assets.
    let odd = root.join("Content/Scenes/Odd.vscene");
    fs::write(&odd, "not a scene").expect("the file is written");
    let game = game_on(&root).assets_named_by_code([COIN]);
    let error = fails_and_leaves(game, &out, &earlier);
    assert!(matches!(error, BuildPacksError::Scenes(_)), "{error}");
    fs::remove_file(odd).expect("removed");

    game_on(&root)
        .build_packs(&out)
        .expect("the packs are built");
    assert!(
        files_of(&out) != earlier,
        "the scene that changed is written"
    );
}

/// Criterion 7: a name of the code whose file is not there fails the build, with an error
/// that names the asset and says that the code of the game names it.
#[test]
fn req_asset_024_a_name_of_the_code_that_is_not_there_fails_the_build() {
    let folder = Folder::new("code_missing");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    write_assets_of_the_code(&root);
    let out = folder.0.join("Build");

    for gone in ["Content/Models/gone.gltf", "Content/Sounds/gone.ogg"] {
        let game = game_on(&root).assets_named_by_code([COIN, gone]);

        let error = game.build_packs(&out).expect_err("the build fails");

        let named = matches!(
            &error,
            BuildPacksError::Assets(SceneAssetsError::Listed { name, .. }) if name == gone
        );
        assert!(named, "{error:?}");
        let text = error.to_string();
        let says = text.contains(gone) && text.contains("the code of the game names");
        assert!(says, "{text}");
        assert!(!ProjectPacks::in_folder(&out).assets.exists());
    }
}

/// Criterion 5: a build without scenes, or whose start scene would not be in the pack, is
/// refused before anything is written.
#[test]
fn req_asset_024_the_start_scene_has_to_be_in_the_pack() {
    let folder = Folder::new("start");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    let out = folder.0.join("Build");
    let built = |root: &Path| game_on(root).build_packs(&out);

    let mut project = ProjectDescriptor::load(&root.join("Game.vproject")).expect("loads");
    project.startup.default_scene = Some("Scenes/Gone.vscene".to_owned());
    project.save(&root.join("Game.vproject")).expect("saved");
    let error = built(&root).expect_err("a start scene that is not there");
    assert!(
        matches!(error, BuildPacksError::StartSceneNotPacked(_)),
        "{error}"
    );
    assert!(error.to_string().contains("Gone.vscene"), "{error}");

    project.startup.default_scene = None;
    project.save(&root.join("Game.vproject")).expect("saved");
    let error = built(&root).expect_err("no start scene");
    assert!(matches!(error, BuildPacksError::NoStartScene), "{error}");

    fs::remove_dir_all(root.join("Content/Scenes")).expect("the scenes are removed");
    let error = built(&root).expect_err("no scene");
    assert!(matches!(error, BuildPacksError::NoScenes), "{error}");
    assert!(!out.exists(), "nothing is written");
}

/// REQ-ASSET-025, criteria 1 to 3: a game on the build starts on the start scene from the
/// pack, with the component of the game, reads its assets from the pack, and changes to a
/// scene that it names by its path in the folder of the project.
#[test]
fn req_asset_025_a_build_runs_from_its_packs() {
    let folder = Folder::new("runs");
    let root = folder.0.join("Game");
    make_project(&root, STONE);
    let out = folder.0.join("Build");
    build(&root, &out);
    // The build has no scene or asset file: only the packs and the project file.
    assert!(!out.join("Content").exists());

    let mut app = game_on(&out).into_app();
    app.update();

    let world = app.world_mut();
    assert!(!world.contains_resource::<InitialSceneError>());
    assert_eq!(names(world), ["Crate", "Floor"]);
    let spinners: Vec<Spinner> = world.query::<&Spinner>().iter(world).cloned().collect();
    assert_eq!(spinners, [Spinner { speed: 2.0 }]);
    let reader = world
        .get_resource::<AssetReader>()
        .expect("a reader")
        .clone();
    let read = reader
        .read(out.join(STONE))
        .expect("the picture is read from the pack");
    assert_eq!(read, STONE_BYTES);

    let project = Project::open(&out).expect("the build opens");
    let two = project
        .scene_file("Scenes/Two.vscene")
        .expect("a scene file");
    let mut scenes = world.get_resource_mut::<Scenes>().expect("scenes");
    let request = scenes.change_to(SceneSource::File(two));
    app.update();
    let world = app.world_mut();
    let scenes = world.get_resource::<Scenes>().expect("scenes");
    assert!(
        scenes.state(request).is_loaded(),
        "{:?}",
        scenes.state(request)
    );
    assert_eq!(names(world), ["Tree"]);
}

/// REQ-ASSET-025, criterion 4: the folder of a project without packs is read from its files.
#[test]
fn req_asset_025_a_project_without_packs_reads_its_files() {
    let folder = Folder::new("files");
    let root = folder.0.join("Game");
    make_project(&root, STONE);

    let mut app = game_on(&root).into_app();
    app.update();

    let world = app.world_mut();
    assert_eq!(names(world), ["Crate", "Floor"]);
    let scene = world.get_resource::<SceneDocument>().expect("a text scene");
    assert_eq!(scene.name, "Start");
}
