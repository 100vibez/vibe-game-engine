//! Build makes a folder with the program, the packs and the project file, and Run starts
//! the game of the build from its packs (REQ-EDITOR-082, REQ-EDITOR-083, ADR-0034).
//!
//! The program of the game is this test program, as for the tests of Play: started again
//! with one of the tests `program_*` below, it acts only when the editor started it. With
//! `VIBE_BUILD_PACKS` it writes the packs through `Game::run`; started on a build, it puts
//! the game together without a window, runs one frame and says what it shows.

use std::path::PathBuf;

use egui_kittest::kittest::Queryable;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use uuid::Uuid;
use vibe_assets::project::{GameConfig, Project, ProjectPacks};
use vibe_assets::{AssetReader, AssetRoot};
use vibe_editor::project::ProjectState;
use vibe_editor::project_build::BUILD_FOLDER;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState};
use vibe_editor::shell::EditorShell;
use vibe_engine::core::Name;
use vibe_engine::renderer::Material;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};
use vibe_engine::{component_registry, Game, InitialSceneError, ScenePack, BUILD_PACKS};

use crate::play_game::{has, step_until, wait_until, Notices};
use crate::support::{click_menu_once, harness_of, is_disabled};

/// A component type of the game, which the editor does not know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Spinner {
    speed: f32,
}
vibe_engine::component!(Spinner);

const STONE: &str = "Content/Textures/stone.png";
const STONE_BYTES: &[u8] = b"a picture";

// The programs of the game. Run as tests of their own, they do nothing.

/// Writes the packs when asked to; started on a build, runs its first frame and says which
/// entities the start scene has.
#[test]
fn program_that_builds() {
    let Some(project) = std::env::current_dir()
        .ok()
        .and_then(|f| Project::open(&f).ok())
    else {
        return;
    };
    if std::env::var_os(BUILD_PACKS).is_some() {
        game_on(project).run();
        return;
    }
    if project.packs().is_none() {
        return;
    }
    let mut app = game_on(project).into_app();
    app.update();
    let world = app.world_mut();
    let mut names: Vec<String> = world
        .query::<&Name>()
        .iter(world)
        .map(|n| n.as_str().to_owned())
        .collect();
    names.sort();
    let failed = world.contains_resource::<InitialSceneError>();
    // On a line of its own: the test harness has written the name of the test.
    println!("\nstarted with {} (failed: {failed})", names.join(", "));
}

/// Fails when it is asked for the packs, as a game whose scenes cannot be built.
#[test]
fn program_that_fails_to_build() {
    if std::env::var_os(BUILD_PACKS).is_some() {
        eprintln!("error: the scene 'Content/Scenes/Start.vscene' cannot be built");
        std::process::exit(1);
    }
}

/// Waits while it is asked for the packs, as a long build does.
#[test]
fn program_that_hangs_writing_packs() {
    if std::env::var_os(BUILD_PACKS).is_some() {
        std::thread::sleep(crate::play_game::PATIENCE);
    }
}

/// Ends well when it is asked for the packs, without writing them.
#[test]
fn program_that_writes_no_packs() {
    if std::env::var_os(BUILD_PACKS).is_some() {
        println!("\nwrote nothing");
    }
}

fn game_on(project: Project) -> Game {
    Game::new()
        .register_component::<Spinner>("Spinner")
        .project(project)
}

// The tests.

fn with<T: Serialize>(entity: EntityData, name: &str, component: &T) -> EntityData {
    let data = ComponentData::from_value(component).expect("the component is written");
    entity.with_component(name, data)
}

/// A session with the project `Game` in `dir`, whose start scene `Start` has a floor that
/// shows a picture and a crate with the game's `Spinner`, and whose program is `game`.
pub(crate) fn session_building(dir: &TempDir, game: GameConfig) -> EditorSession {
    let root = dir.path().join("Game");
    let mut project = ProjectState::create(&root, "Game").expect("a project");
    project.descriptor.game = Some(game);
    project.descriptor.startup.default_scene = Some("Scenes/Start.vscene".to_owned());
    project
        .descriptor
        .save(&project.file)
        .expect("the project file is written");
    let material = Material {
        base_color_texture: Some(STONE.to_owned()),
        ..Material::default()
    };
    let mut scene = SceneDocument::new("Start");
    scene.entities = vec![
        with(
            EntityData::with_id(Uuid::new_v4(), "Floor"),
            "Material",
            &material,
        ),
        with(
            EntityData::with_id(Uuid::new_v4(), "Crate"),
            "Spinner",
            &Spinner { speed: 2.0 },
        ),
    ];
    scene
        .save(&root.join("Content/Scenes/Start.vscene"))
        .expect("the scene is written");
    let stone = root.join(STONE);
    std::fs::create_dir_all(stone.parent().expect("a folder")).expect("the folder is made");
    std::fs::write(&stone, STONE_BYTES).expect("the picture is written");
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    session.open_project(&root).expect("the project opens");
    session.take_notices();
    session
}

/// The section `[game]` that runs this test program as the test `program`.
pub(crate) fn game_of(program: &str) -> GameConfig {
    let test = std::env::current_exe().expect("the test program");
    let full_name = format!("build_game::{program}");
    let arguments = ["--exact", &full_name, "--nocapture", "--test-threads=1"];
    GameConfig {
        arguments: arguments.map(str::to_owned).to_vec(),
        ..GameConfig::built(test.to_string_lossy())
    }
}

/// Builds the project of the session and waits for the end of the build.
pub(crate) fn build(session: &mut EditorSession) -> Notices {
    assert!(session.build_project());
    // The editor goes on while the program runs.
    assert!(session.game_running());
    wait_until(session, |s, _| !s.game_running())
}

pub(crate) fn build_folder(session: &EditorSession) -> PathBuf {
    session.build_folder().expect("a build folder")
}

/// Checks that the packs of the build hold the start scene and the picture of the floor.
fn check_packs(build: &Project) {
    let folder = build.root();
    let packs = build.packs().expect("the build has its packs");
    assert_eq!(packs, ProjectPacks::in_folder(folder));
    let mut registry = component_registry();
    registry.register::<Spinner>("Spinner");
    let scenes = ScenePack::open_files(&packs.scenes, &packs.scene_index, &registry)
        .expect("the pack of scenes opens");
    let start = scenes
        .scene("Content/Scenes/Start.vscene")
        .expect("the start scene");
    assert_eq!(start.name, "Start");
    let at = AssetRoot::new(folder);
    let assets = AssetReader::of_pack_files(&packs.assets, &packs.asset_index, &at)
        .expect("the pack of assets opens");
    assert_eq!(
        assets.read(at.file_of(STONE)).expect("in the pack"),
        STONE_BYTES
    );
}

#[test]
fn req_editor_082_a_build_has_the_program_the_packs_and_the_project_file() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, game_of("program_that_builds"));
    let folder = build_folder(&session);
    let root = folder.parent().expect("the project").to_path_buf();
    assert_eq!(
        folder,
        std::path::absolute(dir.path().join("Game").join(BUILD_FOLDER)).expect("absolute")
    );

    let notices = build(&mut session);

    assert!(
        has(&notices, NoticeLevel::Info, "Built the project into"),
        "{notices:#?}"
    );
    assert!(
        has(&notices, NoticeLevel::Info, "game: Built the packs"),
        "{notices:#?}"
    );
    let program = std::env::current_exe().expect("the test program");
    let name = program.file_name().expect("a name");
    assert!(folder.join(name).is_file(), "the program is copied");
    let build = Project::open(&folder).expect("the build is a project");
    let game = build
        .descriptor()
        .game
        .clone()
        .expect("the build names its program");
    assert_eq!(game.program.as_deref(), Some(&*name.to_string_lossy()));
    assert_eq!(game.arguments, game_of("program_that_builds").arguments);
    assert_eq!(
        build.start_scene(),
        Some(folder.join("Content/Scenes/Start.vscene"))
    );

    check_packs(&build);
    // Nothing of the content folder is copied: the build reads only its packs.
    assert!(!folder.join("Content").exists());
    assert!(root.join("Content").is_dir());
}

// REQ-ASSET-024, criterion 8
#[test]
fn req_asset_024_the_console_shows_the_absolute_names_of_a_build_as_warnings() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, game_of("program_that_builds"));
    let root = dir.path().join("Game");
    let stone = root.join(STONE).to_string_lossy().replace('\\', "/");
    let start = root.join("Content/Scenes/Start.vscene");
    let scene = std::fs::read_to_string(&start).expect("the scene is there");
    std::fs::write(&start, scene.replace(STONE, &stone)).expect("the scene is written");

    let notices = build(&mut session);

    let line = "game: warning: scene 'Content/Scenes/Start.vscene': the entity 'Floor'";
    assert!(has(&notices, NoticeLevel::Warn, line), "{notices:#?}");
    assert!(has(&notices, NoticeLevel::Warn, &stone), "{notices:#?}");
    assert!(has(&notices, NoticeLevel::Info, "Built the project into"));
}

#[test]
fn req_editor_083_run_starts_the_build_on_its_start_scene_from_the_packs() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, game_of("program_that_builds"));
    assert!(!session.run_build(), "no build yet");
    assert!(has_notice(
        &mut session,
        NoticeLevel::Warn,
        "build the project first"
    ));
    build(&mut session);
    // The scenes and assets of the project are gone: the build runs from its packs.
    let root = build_folder(&session)
        .parent()
        .expect("the project")
        .to_path_buf();
    std::fs::remove_dir_all(root.join("Content")).expect("the content is removed");

    assert!(session.run_build());
    assert!(session.game_running());
    assert_eq!(session.play_state(), PlayState::Editing);
    let notices = wait_until(&mut session, |s, _| !s.game_running());

    let line = "game: started with Crate, Floor (failed: false)";
    assert!(has(&notices, NoticeLevel::Info, line), "{notices:#?}");
    assert!(has(&notices, NoticeLevel::Info, "The build ended"));
}

#[test]
fn req_editor_082_a_failed_build_is_reported_and_the_editor_goes_on() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, game_of("program_that_fails_to_build"));

    let notices = build(&mut session);

    assert!(
        has(&notices, NoticeLevel::Error, "game: error: the scene"),
        "{notices:#?}"
    );
    assert!(
        has(&notices, NoticeLevel::Error, "The build failed"),
        "{notices:#?}"
    );
    assert!(!has(&notices, NoticeLevel::Info, "Built the project"));
    assert!(!session.has_build());
    // The editor goes on.
    session.new_scene();
    assert!(session.active_document().is_some());
}

#[test]
fn req_editor_082_a_package_that_cargo_cannot_build_is_reported() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_building(&dir, GameConfig::cargo("no-such-game"));

    let notices = build(&mut session);

    assert!(
        has(&notices, NoticeLevel::Info, "Building the program"),
        "{notices:#?}"
    );
    assert!(
        has(
            &notices,
            NoticeLevel::Error,
            "The build failed: Cargo ended with"
        ),
        "{notices:#?}"
    );
    assert!(!session.has_build());
}

#[test]
fn req_editor_082_the_file_menu_builds_and_runs() {
    let dir = TempDir::new().expect("temp dir");
    let mut without = session_building(&dir, game_of("program_that_builds"));
    without.project.as_mut().expect("a project").descriptor.game = None;
    let mut harness = harness_of(EditorShell::new(without));
    harness.get_by_label("File").click();
    harness.run();
    assert!(is_disabled(&harness, "Build"), "no program");
    assert!(is_disabled(&harness, "Run Build"), "no build");

    let other = TempDir::new().expect("temp dir");
    let session = session_building(&other, game_of("program_that_builds"));
    let mut harness = harness_of(EditorShell::new(session));
    click_menu_once(&mut harness, "File", "Build");
    assert!(harness.state().session.game_running());
    step_until(&mut harness, |shell| !shell.session.game_running());
    assert!(harness.state().session.has_build());
    click_menu_once(&mut harness, "File", "Run Build");
    assert!(harness.state().session.game_running());
    step_until(&mut harness, |shell| !shell.session.game_running());
}

/// Whether the session gave a notice with the level that contains the text.
pub(crate) fn has_notice(session: &mut EditorSession, level: NoticeLevel, text: &str) -> bool {
    let notices = session.take_notices();
    notices
        .iter()
        .any(|n| n.level == level && n.message.contains(text))
}
