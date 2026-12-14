//! Tests of how the scene tabs look and of what their close button, the middle button and
//! their tooltips do (REQ-EDITOR-160 to REQ-EDITOR-162).

use std::path::Path;
use std::time::Instant;

use egui::PointerButton;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use image::RgbaImage;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, SaveOutcome};
use vibe_editor::shell::{install_theme, EditorShell};

use crate::support::*;

/// The long name of the third scene, which its tab cuts.
const LONG: &str = "Courtyard_Lighting_Night_Variant_02";

/// A session with a project and three of its scenes, saved in `Content/Scenes`: Courtyard,
/// which is active, Room, which has unsaved changes, and a scene with a long name.
fn three_scenes(dir: &TempDir) -> EditorSession {
    let mut session = session(dir);
    let root = project(dir, "Demo", "Demo");
    session.open_project(&root).expect("project opens");
    let scenes = root.join("Content").join("Scenes");
    std::fs::create_dir_all(&scenes).expect("scenes folder");
    for name in ["Courtyard", "Room", LONG] {
        session.new_scene();
        let file = scenes.join(format!("{name}.vscene"));
        let saved = session.save_active_scene_as(&file, Instant::now());
        assert_eq!(saved, SaveOutcome::Saved);
    }
    let room = session.scenes.get(1).expect("Room").tab_id();
    assert!(session.activate_scene(room));
    assert!(session.create_entity("Lamp"));
    let courtyard = session.scenes.get(0).expect("Courtyard").tab_id();
    assert!(session.activate_scene(courtyard));
    session
}

/// The rectangle of the node named `label`, in points.
fn rect_of(harness: &Shell, label: &str) -> egui::Rect {
    harness.get_by_label(label).rect()
}

// REQ-EDITOR-160: the scene tabs are tabs of the theme.

#[test]
fn req_editor_160_the_strip_shows_only_while_a_scene_is_open() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness_of(EditorShell::new(session(&dir)));
    let without = rect_of(&harness, "Hierarchy").top();

    harness.state_mut().session.new_scene();
    harness.run();
    let with = rect_of(&harness, "Hierarchy").top();
    assert!(
        (with - without - 30.0).abs() < 0.5,
        "the strip is 30 points high and only there with a scene: {without} then {with}"
    );

    click_menu(&mut harness, "File", "Close Scene");
    assert!((rect_of(&harness, "Hierarchy").top() - without).abs() < 0.5);
}

#[test]
fn req_editor_160_the_tabs_start_in_line_with_the_panes() {
    let dir = TempDir::new().expect("temp dir");
    let (harness, _) = shell_with_picker(three_scenes(&dir));
    let tab = rect_of(&harness, "Scene Courtyard");
    let pane = rect_of(&harness, "Hierarchy");
    assert!((tab.left() - pane.left()).abs() < 0.5, "{tab:?} {pane:?}");
    assert!(
        (tab.height() - 26.0).abs() < 0.5,
        "a tab of 26 in a strip of 30"
    );
}

/// The strip of the scene tabs and what is around it, cut out of the picture of the editor
/// drawn at 2 pixels per point.
fn strip(harness: &mut Harness<'static, EditorShell>) -> RgbaImage {
    harness.run();
    let image = harness.render().expect("picture");
    image::imageops::crop_imm(&image, 0, 2 * 40, 2 * 640, 2 * 100).to_image()
}

/// The strip in each of its states, one under the other: at rest; the pointer on the
/// unsaved Room; on the close button of the long name; pressing on that tab; the active
/// scene with unsaved changes; play mode.
fn states(harness: &mut Harness<'static, EditorShell>) -> Vec<RgbaImage> {
    let mut pictures = vec![strip(harness)];
    harness.get_by_label("Scene Room, unsaved changes").hover();
    pictures.push(strip(harness));
    harness.get_by_label(&format!("Close {LONG}")).hover();
    pictures.push(strip(harness));
    let centre = rect_of(harness, &format!("Scene {LONG}")).left_center() + egui::vec2(30.0, 0.0);
    harness.hover_at(centre);
    harness.event(egui::Event::PointerButton {
        pos: centre,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    pictures.push(strip(harness));
    harness.remove_cursor();
    harness.state_mut().session.create_entity("Gate");
    pictures.push(strip(harness));
    assert!(harness.state_mut().session.play());
    pictures.push(strip(harness));
    pictures
}

#[test]
fn req_editor_160_the_states_of_the_tabs_match_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(three_scenes(&dir)),
        );
    harness.remove_cursor();
    let pictures = states(&mut harness);
    let (width, height) = pictures[0].dimensions();
    let mut sheet = RgbaImage::new(width, height * pictures.len() as u32);
    for (row, picture) in pictures.iter().enumerate() {
        image::imageops::replace(&mut sheet, picture, 0, i64::from(height) * row as i64);
    }
    egui_kittest::image_snapshot(&sheet, "scene_tab_states");
}

// REQ-EDITOR-161: the close button, the dot of unsaved changes and the middle button.

#[test]
fn req_editor_161_the_middle_button_closes_a_tab() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(three_scenes(&dir));
    let names = |harness: &Shell| -> Vec<String> {
        let scenes = harness.state().session.scenes.iter();
        scenes
            .map(|scene| scene.display_name().to_string())
            .collect()
    };

    let label = format!("Scene {LONG}");
    harness
        .get_by_label(&label)
        .click_button(PointerButton::Middle);
    harness.run();
    assert_eq!(names(&harness), ["Courtyard", "Room"], "closed at once");
    assert_eq!(
        harness
            .state()
            .session
            .scenes
            .active_scene()
            .map(|s| s.display_name().to_string()),
        Some("Courtyard".to_owned()),
        "a middle click does not activate the scene"
    );

    let room = harness.get_by_label("Scene Room, unsaved changes");
    room.click_button(PointerButton::Middle);
    harness.run();
    harness.get_by_label("Do you want to save the changes to 'Room'?");
    click(&mut harness, "Cancel");
    assert_eq!(names(&harness), ["Courtyard", "Room"]);
}

#[test]
fn req_editor_161_every_tab_has_its_close_button() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(three_scenes(&dir));
    let tabs = [
        ("Courtyard", "Scene Courtyard".to_owned()),
        ("Room", "Scene Room, unsaved changes".to_owned()),
        (LONG, format!("Scene {LONG}")),
    ];
    for (name, tab) in tabs {
        let close = rect_of(&harness, &format!("Close {name}"));
        let tab = rect_of(&harness, &tab);
        assert!(
            tab.contains_rect(close),
            "{name}: at the right end of its tab"
        );
        assert!((tab.right() - close.right() - 6.0).abs() < 0.5);
    }
    click(&mut harness, &format!("Close {LONG}"));
    assert_eq!(harness.state().session.scenes.len(), 2);
}

// REQ-EDITOR-162: long names are cut, and the tooltip names the scene and its file.

#[test]
fn req_editor_162_a_long_name_is_cut_and_many_tabs_share_the_strip() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(three_scenes(&dir));
    let courtyard = rect_of(&harness, "Scene Courtyard").width();
    let long = rect_of(&harness, &format!("Scene {LONG}")).width();
    assert!(
        long <= 64.0 + 200.0 + 0.5,
        "the name is cut at 200 points: {long}"
    );
    assert!(
        courtyard < 64.0 + 80.0,
        "a short name is not padded: {courtyard}"
    );

    for _ in 0..12 {
        harness.state_mut().session.new_scene();
    }
    harness.run();
    let last = rect_of(&harness, "Scene Untitled Scene 12");
    assert!(
        last.right() <= 1280.0,
        "fifteen tabs fit in 1280 points: {last:?}"
    );
}

#[test]
fn req_editor_162_the_tooltip_names_the_scene_and_its_file() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = three_scenes(&dir);
    session.new_scene();
    let (mut harness, _) = shell_with_picker(session);

    harness.get_by_label(&format!("Scene {LONG}")).hover();
    harness.run();
    std::thread::sleep(std::time::Duration::from_millis(600));
    harness.run();
    let file = Path::new("Content")
        .join("Scenes")
        .join(format!("{LONG}.vscene"));
    assert!(harness.query_by_label(LONG).is_some(), "the whole name");
    assert!(
        harness
            .query_by_label(&file.display().to_string())
            .is_some(),
        "the file, relative to the project"
    );

    let untitled = harness
        .state()
        .session
        .scenes
        .get(3)
        .expect("untitled scene");
    let label = format!("Scene {}", untitled.display_name());
    harness.get_by_label(&label).hover();
    harness.run();
    std::thread::sleep(std::time::Duration::from_millis(600));
    harness.run();
    assert!(harness.query_by_label("Not saved to a file yet").is_some());
}

#[test]
fn req_editor_162_in_play_mode_the_tooltip_says_why_the_tabs_are_disabled() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = three_scenes(&dir);
    assert!(session.play());
    let (mut harness, _) = shell_with_picker(session);
    assert!(is_disabled(&harness, "Scene Room, unsaved changes"));
    harness.get_by_label("Scene Room, unsaved changes").hover();
    harness.run();
    std::thread::sleep(std::time::Duration::from_millis(600));
    harness.run();
    assert!(harness
        .query_by_label("Stop the game to switch or close scenes")
        .is_some());
}
