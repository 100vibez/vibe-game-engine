//! The Project Settings window, with no window of the system (REQ-EDITOR-096).

use egui_kittest::kittest::Queryable;
use tempfile::TempDir;
use vibe_editor::session::{EditorSession, SceneSetting};
use vibe_engine::read_render_choices;
use vibe_engine::renderer::{Dithering, Quality, RenderChoices, SmoothingChoice};

use crate::support::*;

/// A session with an open project, made by the editor.
fn session_with_project(dir: &TempDir) -> EditorSession {
    let root = project(dir, "game", "Game");
    let mut session = session(dir);
    session.open_project(&root).expect("the project opens");
    session.new_scene();
    session
}

/// Clicks the control of a row, which has the name of the row.
/// The page of the window scrolls: the control is scrolled to first.
fn click_control(harness: &mut Shell, name: &str) {
    let control = harness.get_all_by_label(name).last().expect("a control");
    control.scroll_to_me();
    harness.run();
    let control = harness.get_all_by_label(name).last().expect("a control");
    control.click();
    harness.run();
}

/// Criterion 1: the item needs a project.
#[test]
fn req_editor_096_project_settings_need_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let mut blank = session(&dir);
    blank.new_scene();
    let (mut harness, _) = shell_with_picker(blank);
    harness.get_by_label("Edit").click();
    harness.run();
    assert!(is_disabled(&harness, "Project Settings..."));

    let (mut harness, _) = shell_with_picker(session_with_project(&dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    assert!(harness.query_by_label("Project Settings").is_some());
    assert!(harness
        .query_by_label_contains("Config/Rendering.json")
        .is_some());
}

/// Criteria 2 and 3: a control for each choice, and a change is written at once.
#[test]
fn req_editor_096_a_change_in_the_window_is_written_to_the_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_project(&dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    for name in [
        "Surface",
        "Sun shadows",
        "Lamp shadows",
        "Indirect light",
        "Ambient occlusion",
        "Contact shadows",
        "Reflections",
        "Transparent objects",
        "Smoothing",
        "Keep thin things",
        "Exposure",
        "Bloom",
        "Tone mapping",
        "Sharpness",
        "Dithering",
    ] {
        // The name of the row, and the control with the same name.
        let named = harness.query_all_by_label(name).count();
        assert_eq!(named, 2, "{name}");
    }

    click_control(&mut harness, "Ambient occlusion");
    click(&mut harness, "Ultra");
    click_control(&mut harness, "Bloom");

    let file = harness.state().session.rendering_file().expect("a file");
    let written = read_render_choices(&file).expect("readable");
    let expected = RenderChoices {
        ambient_occlusion: Quality::Ultra,
        bloom: false,
        ..RenderChoices::for_new_project()
    };
    assert_eq!(written, Some(expected.clone()));
    assert_eq!(harness.state().session.render_choices(), &expected);
}

/// REQ-RND-108, criterion 10: the noise before the rounding of a project is chosen here.
#[test]
fn req_rnd_108_the_noise_before_the_rounding_of_a_project_is_chosen_in_its_settings() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_project(&dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    let chosen = |harness: &Shell| harness.state().session.render_choices().dithering;
    assert_eq!(chosen(&harness), Dithering::Still);
    assert!(harness.query_by_label("Reset Dithering").is_none());
    for (item, noise) in [
        ("New each frame", Dithering::NewEachFrame),
        ("Off", Dithering::Off),
    ] {
        click_control(&mut harness, "Dithering");
        click(&mut harness, item);
        assert_eq!(chosen(&harness), noise, "{item}");
        let file = harness.state().session.rendering_file().expect("a file");
        let written = read_render_choices(&file).expect("readable");
        assert_eq!(written.map(|choices| choices.dithering), Some(noise));
    }
    click_control(&mut harness, "Reset Dithering");
    assert_eq!(chosen(&harness), Dithering::Still);
}

/// REQ-RND-135, criterion 7: the sharpness of a project is set here.
#[test]
fn req_rnd_135_the_sharpness_of_a_project_is_set_in_its_settings() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session_with_project(&dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    let chosen = |harness: &Shell| harness.state().session.render_choices().sharpness;
    assert_eq!(chosen(&harness), 0.0);
    let slider = harness.get_by_role_and_label(egui::accesskit::Role::Slider, "Sharpness");
    slider.scroll_to_me();
    slider.set_value_accesskit(0.5);
    harness.run();
    let half = chosen(&harness);
    assert_eq!(half, 0.5);

    let file = harness.state().session.rendering_file().expect("a file");
    let written = read_render_choices(&file).expect("readable");
    assert_eq!(written.map(|choices| choices.sharpness), Some(half));
    click_control(&mut harness, "Reset Sharpness");
    assert_eq!(chosen(&harness), 0.0);
}

/// Opens Project Settings on a project made by the editor.
fn settings_shell(dir: &TempDir) -> Shell {
    let (mut harness, _) = shell_with_picker(session_with_project(dir));
    click_menu(&mut harness, "Edit", "Project Settings...");
    harness
}

/// REQ-EDITOR-217, criteria 1 to 3: the header, the categories and their sections.
#[test]
fn req_editor_217_the_window_has_categories_and_sections() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = settings_shell(&dir);
    harness.get_by_label("Close Project Settings");
    harness.get_by_label("Search settings");
    let categories = ["Pipeline", "Shadows", "Lighting", "Post-processing"];
    let mut last = f32::MIN;
    for category in categories {
        // The item of the list, and the title of the section.
        let found: Vec<_> = harness.query_all_by_label(category).collect();
        assert_eq!(found.len(), 2, "{category}");
        let top = found[1].rect().top().max(found[0].rect().top());
        assert!(top > last, "{category} is under the one before");
        last = top;
    }
    // Every drop-down is as wide as the others.
    let widths: Vec<f32> = ["Surface", "Sun shadows", "Smoothing", "Tone mapping"]
        .iter()
        .map(|name| {
            harness
                .query_all_by_label(name)
                .last()
                .expect("a control")
                .rect()
                .width()
        })
        .collect();
    assert!(
        widths
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 0.5),
        "{widths:?}"
    );

    harness.get_by_label("Close Project Settings").click();
    harness.run();
    assert!(harness.query_by_label("Search settings").is_none());
}

/// REQ-EDITOR-217, criterion 4: the search shows the settings that match.
#[test]
fn req_editor_217_the_search_shows_the_settings_that_match() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = settings_shell(&dir);
    harness.get_by_label("Search settings").click();
    harness.run();
    harness.get_by_label("Search settings").type_text("shadow");
    harness.run();
    for shown in ["Sun shadows", "Lamp shadows", "Contact shadows"] {
        assert_eq!(harness.query_all_by_label(shown).count(), 2, "{shown}");
    }
    for hidden in ["Bloom", "Smoothing", "Surface"] {
        assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
    }
    // What a setting does is searched too.
    harness.get_by_label("Search settings").type_text(" glow");
    harness.run();
    assert!(harness.query_by_label("Sun shadows").is_none());

    let search = harness.get_by_label("Search settings");
    search.type_text("xyz");
    harness.run();
    assert!(harness
        .query_by_label_contains("No setting matches")
        .is_some());
}

/// REQ-EDITOR-218: a changed value is marked, and put back alone or with its section.
#[test]
fn req_editor_218_a_changed_value_is_marked_and_put_back() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = settings_shell(&dir);
    let new_project = RenderChoices::for_new_project();
    assert!(harness.query_by_label("Reset Bloom").is_none());
    assert!(harness.query_by_label("Reset Post-processing").is_none());

    click_control(&mut harness, "Bloom");
    click_control(&mut harness, "Tone mapping");
    click(&mut harness, "AgX");
    assert!(!harness.state().session.render_choices().bloom);
    harness.get_by_label("Reset Bloom");
    harness.get_by_label("Reset Tone mapping");

    click_control(&mut harness, "Reset Bloom");
    assert_eq!(
        harness.state().session.render_choices().bloom,
        new_project.bloom
    );
    assert!(harness.query_by_label("Reset Bloom").is_none());

    click_control(&mut harness, "Reset Post-processing");
    assert_eq!(harness.state().session.render_choices(), &new_project);
    let file = harness.state().session.rendering_file().expect("a file");
    let written = read_render_choices(&file).expect("readable");
    assert_eq!(written, Some(new_project));
    assert!(harness.query_by_label("Reset Post-processing").is_none());
}

#[test]
fn req_editor_217_the_window_matches_the_snapshot() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session_with_project(&dir);
    let mut choices = session.render_choices().clone();
    choices.bloom = false;
    choices.sun_shadows = Quality::Ultra;
    session.set_render_choices(choices);
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(vibe_editor::shell::install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui_state(
            |ui, shell: &mut vibe_editor::shell::EditorShell| shell.ui(ui),
            vibe_editor::shell::EditorShell::new(session),
        );
    harness.state_mut().show_project_settings();
    harness.run();
    harness.snapshot("project_settings");
}

/// REQ-RND-021, criterion 12: "Keep thin things" does something only with temporal smoothing. The
/// window hides it without, and the Environment pane says it at the setting of the scene.
#[test]
fn req_rnd_021_keeping_thin_things_needs_temporal_smoothing() {
    const NOTE: &str = "No effect: the smoothing of this project is not temporal.";
    let dir = TempDir::new().expect("temp dir");
    let root = project(&dir, "game", "Game");
    for (smoothing, works) in [
        (SmoothingChoice::Temporal, true),
        (SmoothingChoice::Fast, false),
        (SmoothingChoice::Off, false),
    ] {
        let mut session = session(&dir);
        session.open_project(&root).expect("the project opens");
        session.new_scene();
        let choices = RenderChoices {
            smoothing,
            ..RenderChoices::for_new_project()
        };
        assert!(session.set_render_choices(choices));
        let (mut harness, _) = shell_with_picker(session);
        click(&mut harness, "Environment");
        let session = &mut harness.state_mut().session;
        session.add_scene_setting(SceneSetting::Smoothing);
        harness.run();
        assert!(harness.query_all_by_label("Keep Thin Things").count() > 0);
        let is_noted = harness.query_by_label(NOTE).is_some();
        assert_eq!(is_noted, !works, "{smoothing:?}: the note");

        click_menu(&mut harness, "Edit", "Project Settings...");
        let is_shown = harness.query_all_by_label("Keep thin things").count() > 0;
        assert_eq!(is_shown, works, "{smoothing:?}: the choice of the project");
    }
}
