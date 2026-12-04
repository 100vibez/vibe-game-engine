//! Tests of the Assets pane with no window (REQ-EDITOR-016 to REQ-EDITOR-020).
//!
//! Each test creates a project in a temporary directory and opens it in the session. Tiles,
//! rows of the folder tree and buttons are found by their name, as a user reads them; where
//! names repeat, by their size or place.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell};

type Shell = Harness<'static, EditorShell>;

/// The size of the window: tall enough for two rows of tiles in the Assets pane.
const SIZE: egui::Vec2 = egui::vec2(1280.0, 1000.0);
/// How long a test waits for a thumbnail decoded in the background.
const THUMBNAIL_TIMEOUT: Duration = Duration::from_secs(20);

/// A project in `dir`; returns its content folder, which holds:
/// ```text
/// Content/Models/robot.glb
/// Content/Scenes/level.scene.json        (a scene with one entity, Cube)
/// Content/Textures/brick.png
/// Content/Textures/Walls/stone.png
/// Content/notes.txt
/// ```
fn project(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let content = root.join("Content");
    for folder in ["Models", "Scenes", "Textures/Walls"] {
        std::fs::create_dir_all(content.join(folder)).expect("folder");
    }
    std::fs::write(content.join("Models/robot.glb"), b"").expect("model");
    std::fs::write(content.join("notes.txt"), b"notes").expect("notes");
    write_image(&content.join("Textures/brick.png"), [180, 70, 40]);
    write_image(&content.join("Textures/Walls/stone.png"), [120, 120, 130]);
    write_scene(dir, &content.join("Scenes/level.scene.json"));
    content
}

/// An image of 32 by 32 pixels with a stripe, so that its thumbnail is recognisable.
fn write_image(path: &Path, colour: [u8; 3]) {
    let image = image::RgbaImage::from_fn(32, 32, |x, _| {
        let [r, g, b] = if x < 8 { [240; 3] } else { colour };
        image::Rgba([r, g, b, 255])
    });
    image.save(path).expect("image is written");
}

/// Saves a scene with one entity, from a session of its own.
fn write_scene(dir: &TempDir, path: &Path) {
    let preferences = dir.path().join("writer").join("preferences.json");
    let mut writer = EditorSession::with_preferences_path(preferences);
    writer.new_scene();
    writer.create_entity("Cube");
    writer.save_active_scene_as(path, Instant::now());
}

/// A session with the project of [`project`] open. Returns it with the content folder.
fn session(dir: &TempDir) -> (EditorSession, PathBuf) {
    let content = project(dir);
    let preferences = dir.path().join("config").join("preferences.json");
    let mut session = EditorSession::with_preferences_path(preferences);
    let root = content.parent().expect("project root").to_path_buf();
    session.open_project(&root).expect("project opens");
    (session, content)
}

fn harness_for(session: EditorSession, step_dt: f32) -> Shell {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(step_dt)
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

/// A shell with the project open. Returns it with the content folder.
fn shell(dir: &TempDir) -> (Shell, PathBuf) {
    let (session, content) = session(dir);
    (harness_for(session, 0.25), content)
}

/// The height of a tile, in points: it tells a tile from a tree row or button of that name.
const TILE_HEIGHT: f32 = 96.0;

fn is_tile(node: &Node<'_>) -> bool {
    (node.rect().height() - TILE_HEIGHT).abs() < 0.5
}

/// The tile of the grid called `name`.
fn tile<'a>(harness: &'a Shell, name: &'a str) -> Node<'a> {
    harness
        .query_all_by_label(name)
        .find(is_tile)
        .unwrap_or_else(|| panic!("a tile called {name}"))
}

/// The lowest node called `name` that is not a tile: the row of the tree, under the toolbar,
/// or the item of a menu opened under the toolbar.
fn tree_row<'a>(harness: &'a Shell, name: &'a str) -> Node<'a> {
    harness
        .query_all_by_label(name)
        .filter(|node| !is_tile(node))
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("a tree row called {name}"))
}

/// The highest of the nodes called `name`: the button of the toolbar.
fn toolbar_button<'a>(harness: &'a Shell, name: &'a str) -> Node<'a> {
    harness
        .query_all_by_label(name)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("a toolbar button called {name}"))
}

fn has_tile(harness: &Shell, name: &str) -> bool {
    harness.query_all_by_label(name).any(|node| is_tile(&node))
}

/// How many nodes say `text`.
fn count(harness: &Shell, text: &str) -> usize {
    harness.query_all_by_label(text).count()
}

fn is_shown_selected(node: &Node<'_>) -> bool {
    node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// Two clicks within the double-click time, with a harness whose step is short. It first
/// lets 0.75 s pass, so that egui does not count the clicks with earlier ones as a triple click.
fn double_click(harness: &mut Shell, name: &str) {
    harness.run_steps(15);
    tile(harness, name).click();
    harness.step();
    tile(harness, name).click();
    harness.run();
}

/// Presses and releases `button` at `pos`.
fn click_at(harness: &mut Shell, pos: egui::Pos2, button: egui::PointerButton) {
    harness.hover_at(pos);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
}

/// A point in the empty space under the first row of tiles.
fn empty_space(harness: &Shell) -> egui::Pos2 {
    let rect = tile(harness, "Models").rect();
    egui::pos2(rect.left() + 10.0, rect.bottom() + 40.0)
}

/// Runs frames until the thumbnail of `name` is shown, or fails after a while.
fn wait_for_thumbnail(harness: &mut Shell, name: &str) {
    let label = format!("Thumbnail of {name}");
    let start = Instant::now();
    while harness.query_by_label(&label).is_none() {
        assert!(start.elapsed() < THUMBNAIL_TIMEOUT, "no thumbnail");
        std::thread::sleep(Duration::from_millis(20));
        harness.run();
    }
}

fn scene_names(harness: &Shell) -> Vec<String> {
    let session = &harness.state().session;
    let document = session.active_document().expect("a scene is open");
    document.entities.iter().map(|e| e.name.clone()).collect()
}

// --- REQ-EDITOR-016: the folders and files of the content folder ----------------------------

#[test]
fn req_editor_016_without_a_project_the_pane_says_so() {
    let dir = TempDir::new().expect("temp dir");
    let session = EditorSession::with_preferences_path(dir.path().join("preferences.json"));
    let harness = harness_for(session, 0.25);

    harness.get_by_label("No project is open");
}

#[test]
fn req_editor_016_the_grid_shows_the_content_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (harness, _) = shell(&dir);

    // The root of the tree and the line above the grid.
    assert_eq!(count(&harness, "Content"), 2);
    for name in ["Models", "Scenes", "Textures", "notes.txt"] {
        tile(&harness, name);
    }
    // Files inside folders are not in the grid of the content folder.
    assert!(!has_tile(&harness, "robot.glb"));
    // The asset registry writes a `.vmeta` file next to each asset; it is not listed.
    assert!(harness.query_by_label_contains(".vmeta").is_none());
}

#[test]
fn req_editor_016_the_tree_chooses_the_folder_of_the_grid() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    assert!(harness.query_by_label("Walls").is_none());

    tree_row(&harness, "Textures").click();
    harness.run();
    harness.get_by_label("Content / Textures");
    tile(&harness, "brick.png");
    tile(&harness, "Walls");
    assert!(!has_tile(&harness, "Models"), "only the tree lists Models");

    harness.get_by_label("Expand Textures").click();
    harness.run();
    assert_eq!(count(&harness, "Walls"), 2, "tree and grid");
    harness.get_by_label("Collapse Textures").click();
    harness.run();
    assert_eq!(count(&harness, "Walls"), 1, "grid only");
}

#[test]
fn req_editor_016_a_double_click_on_a_folder_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session(&dir);
    let mut harness = harness_for(session, 0.05);

    double_click(&mut harness, "Textures");
    double_click(&mut harness, "Walls");

    harness.get_by_label("Content / Textures / Walls");
    tile(&harness, "stone.png");
    // The tree is expanded down to the folder shown.
    assert!(is_shown_selected(&tree_row(&harness, "Walls")));
}

#[test]
fn req_editor_016_refresh_reads_the_folder_again() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    std::fs::write(content.join("added.txt"), b"").expect("file");
    harness.run();
    assert!(!has_tile(&harness, "added.txt"));

    toolbar_button(&harness, "Refresh").click();
    harness.run();

    tile(&harness, "added.txt");
}

// --- REQ-EDITOR-017: search and type filters --------------------------------------------------

#[test]
fn req_editor_017_search_lists_matching_files_of_every_folder() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);

    let search = egui::accesskit::Role::TextInput;
    harness.get_by_role(search).focus();
    harness.run();
    harness.get_by_role(search).type_text("STONE");
    harness.run();

    harness.get_by_label("1 found in Content");
    tile(&harness, "stone.png");
    assert!(!has_tile(&harness, "brick.png"));
    assert!(!has_tile(&harness, "notes.txt"));

    harness.get_by_label("Clear").click();
    harness.run();
    tile(&harness, "notes.txt");
    assert!(!has_tile(&harness, "stone.png"));
}

#[test]
fn req_editor_017_a_type_filter_keeps_one_kind_of_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    assert!(is_shown_selected(&harness.get_by_label("All")));

    for (filter, expected) in [
        ("Meshes", vec!["robot.glb"]),
        ("Textures", vec!["brick.png", "stone.png"]),
        ("Scenes", vec!["level.scene.json"]),
        ("Other", vec!["notes.txt"]),
    ] {
        toolbar_button(&harness, filter).click();
        harness.run();
        assert!(is_shown_selected(&toolbar_button(&harness, filter)));
        assert!(!is_shown_selected(&harness.get_by_label("All")));
        let found = format!("{} found in Content", expected.len());
        harness.get_by_label(&found);
        for name in expected {
            tile(&harness, name);
        }
    }
    assert!(!has_tile(&harness, "robot.glb"));
    assert!(!has_tile(&harness, "brick.png"));
}

// --- REQ-EDITOR-018: selecting and opening ----------------------------------------------------

#[test]
fn req_editor_018_a_click_selects_the_asset_and_clears_the_entity_selection() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, content) = session(&dir);
    session.new_scene();
    session.create_entity("Light");
    let light = session.active_document().expect("scene").entities[0].id;
    session.set_selection(vec![light]);
    let mut harness = harness_for(session, 0.25);

    tile(&harness, "notes.txt").click();
    harness.run();

    let session = &harness.state().session;
    assert_eq!(session.selected_asset_path, Some(content.join("notes.txt")));
    assert!(session.selection().is_empty());
    assert!(is_shown_selected(&tile(&harness, "notes.txt")));
}

#[test]
fn req_editor_018_a_click_on_a_folder_or_on_empty_space_selects_no_asset() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);
    tile(&harness, "Models").click();
    harness.run();
    assert_eq!(harness.state().session.selected_asset_path, None);
    assert_eq!(count(&harness, "Content"), 2, "the grid shows Content");

    tile(&harness, "notes.txt").click();
    harness.run();
    assert!(harness.state().session.selected_asset_path.is_some());
    let pos = empty_space(&harness);
    click_at(&mut harness, pos, egui::PointerButton::Primary);

    assert_eq!(harness.state().session.selected_asset_path, None);
    assert!(!is_shown_selected(&tile(&harness, "notes.txt")));
}

#[test]
fn req_editor_018_a_double_click_on_a_scene_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session(&dir);
    let mut harness = harness_for(session, 0.05);
    assert_eq!(harness.state().session.scenes.len(), 0);

    double_click(&mut harness, "Scenes");
    double_click(&mut harness, "level.scene.json");

    assert_eq!(harness.state().session.scenes.len(), 1);
    assert_eq!(scene_names(&harness), ["Cube"]);
}

#[test]
fn req_editor_018_a_double_click_on_another_file_opens_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    let mut harness = harness_for(session, 0.05);

    double_click(&mut harness, "notes.txt");

    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 0);
    assert_eq!(session.selected_asset_path, Some(content.join("notes.txt")));
}

#[test]
fn req_editor_060_a_json_file_that_is_no_scene_is_not_listed_or_opened_as_one() {
    let dir = TempDir::new().expect("temp dir");
    let (session, content) = session(&dir);
    std::fs::copy(
        content.join("Scenes/level.scene.json"),
        content.join("data.json"),
    )
    .expect("a copy with a name that is not a scene's");
    let mut harness = harness_for(session, 0.05);

    double_click(&mut harness, "data.json");
    assert_eq!(harness.state().session.scenes.len(), 0);

    toolbar_button(&harness, "Scenes").click();
    harness.run();
    assert!(has_tile(&harness, "level.scene.json"));
    assert!(!has_tile(&harness, "data.json"));
}

// --- REQ-EDITOR-019: thumbnails ---------------------------------------------------------------

#[test]
fn req_editor_019_images_get_a_thumbnail_and_models_do_not() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);

    tree_row(&harness, "Textures").click();
    harness.run();
    wait_for_thumbnail(&mut harness, "brick.png");

    tree_row(&harness, "Models").click();
    harness.run();
    tile(&harness, "robot.glb");
    assert!(harness.query_by_label_contains("Thumbnail of").is_none());
}

#[test]
fn req_editor_019_the_pane_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let (session, _) = session(&dir);
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_context_setup(install_fonts)
        .wgpu()
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    tree_row(&harness, "Textures").click();
    harness.run();
    tile(&harness, "brick.png").click();
    harness.run();
    wait_for_thumbnail(&mut harness, "brick.png");
    harness.remove_cursor();
    harness.run();
    harness.snapshot("assets_pane");
}

// --- REQ-EDITOR-020: the context menu ---------------------------------------------------------

#[test]
fn req_editor_020_the_menu_of_a_scene_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    tree_row(&harness, "Scenes").click();
    harness.run();

    tile(&harness, "level.scene.json").click_secondary();
    harness.run();
    harness.get_by_label("Copy Path");
    harness.get_by_label("Show in File Manager");
    harness.get_by_label("Open").click();
    harness.run();

    let session = &harness.state().session;
    assert_eq!(session.scenes.len(), 1);
    assert_eq!(
        session.selected_asset_path,
        Some(content.join("Scenes/level.scene.json")),
        "a right click selects the file"
    );
}

#[test]
fn req_editor_020_copy_path_puts_the_full_path_on_the_clipboard() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);

    tile(&harness, "notes.txt").click_secondary();
    harness.run();
    assert!(harness.query_by_label("Open").is_none(), "not a scene");
    harness.get_by_label("Copy Path").click();
    harness.step();

    let expected = content.join("notes.txt").display().to_string();
    let copied = harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|command| *command == egui::OutputCommand::CopyText(expected.clone()));
    assert!(copied, "the path is copied");
}

#[test]
fn req_editor_020_the_menu_of_a_folder_opens_it() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell(&dir);

    tile(&harness, "Models").click_secondary();
    harness.run();
    harness.get_by_label("Open").click();
    harness.run();

    harness.get_by_label("Content / Models");
    tile(&harness, "robot.glb");
}

#[test]
fn req_editor_020_the_menu_of_empty_space_refreshes() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, content) = shell(&dir);
    std::fs::write(content.join("added.txt"), b"").expect("file");

    let pos = empty_space(&harness);
    click_at(&mut harness, pos, egui::PointerButton::Secondary);
    harness.get_by_label("Show in File Manager");
    assert!(harness.query_by_label("Copy Path").is_none());
    // The toolbar button and, lower, the menu item.
    assert_eq!(count(&harness, "Refresh"), 2);
    tree_row(&harness, "Refresh").click();
    harness.run();

    tile(&harness, "added.txt");
}
