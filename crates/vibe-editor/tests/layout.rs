//! Tests of the saved pane layout of the egui shell, through the preferences file on disk.
//!
//! REQ-EDITOR-037 (the layout is saved and restored) and REQ-EDITOR-038 (a saved layout that
//! cannot be used gives the default layout); the tabs of the panes (REQ-EDITOR-094).

use std::fs;
use std::path::Path;

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use serde_json::{json, Value};
use tempfile::TempDir;
use vibe_editor::preferences::EditorPreferences;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell};

/// What the Assets pane shows while no project is open, as in these tests.
const ASSETS_WITHOUT_PROJECT: &str = "No project is open";
/// What the Console shows after the scene of these tests is created.
const CONSOLE_LINE: &str = "Created new scene";
/// A window width other than the default, to see that the other preferences are kept.
const WINDOW_WIDTH: u32 = 1000;

/// A shell whose preferences are read from `path`, with an open scene, after one frame.
fn harness(path: &Path) -> Harness<'static, EditorShell> {
    let mut session = EditorSession::with_preferences_path(path.to_path_buf());
    session.new_scene();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

/// Stores the shell's layout in its preferences and returns it.
fn stored_layout(harness: &mut Harness<'static, EditorShell>) -> Value {
    harness.state_mut().store_layout();
    harness
        .state()
        .session
        .preferences
        .pane_layout
        .clone()
        .expect("the shell stores a layout")
}

/// The saved form of the default layout.
fn default_layout() -> Value {
    let dir = TempDir::new().expect("temp dir");
    stored_layout(&mut harness(&dir.path().join("preferences.json")))
}

/// A tab group of `panes`, `active` open, in the saved form.
fn tabs(active: usize, panes: &[&str]) -> Value {
    let children: Vec<Value> = panes
        .iter()
        .map(|pane| json!({ "kind": "pane", "pane": pane }))
        .collect();
    json!({ "kind": "tabs", "active": active, "children": children })
}

/// A layout unlike the default one: Inspector and Environment on the left, Hierarchy on the
/// right, and the Console open in the tab group under the Viewport.
fn moved_layout() -> Value {
    let mut layout = layout_before_the_environment();
    layout["root"]["children"][0] = tabs(0, &["Inspector", "Environment"]);
    layout
}

/// [`moved_layout`] as it was saved before the Environment pane: the Inspector alone.
fn layout_before_the_environment() -> Value {
    json!({
        "version": 1,
        "root": {
            "kind": "row",
            "shares": [1.0, 3.0, 1.0],
            "children": [
                tabs(0, &["Inspector"]),
                {
                    "kind": "column",
                    "shares": [2.0, 1.0],
                    "children": [tabs(0, &["Viewport"]), tabs(1, &["Assets", "Console"])]
                },
                tabs(0, &["Hierarchy"]),
            ]
        }
    })
}

/// Writes a preferences file with [`WINDOW_WIDTH`] and, unless `None`, `pane_layout`.
fn write_preferences(path: &Path, pane_layout: Option<Value>) {
    let mut preferences =
        serde_json::to_value(EditorPreferences::default()).expect("serialize preferences");
    let fields = preferences.as_object_mut().expect("an object");
    fields.insert("window_width".to_owned(), json!(WINDOW_WIDTH));
    match pane_layout {
        Some(layout) => fields.insert("pane_layout".to_owned(), layout),
        None => fields.remove("pane_layout"),
    };
    let text = serde_json::to_string_pretty(&preferences).expect("serialize preferences");
    fs::write(path, text).expect("write preferences");
}

/// Drags the divider on the left of the Viewport `dx` points to the right.
fn drag_divider(harness: &mut Harness<'static, EditorShell>, dx: f32) {
    let rect = harness.state().viewport.rect;
    let start = egui::pos2(rect.left() - 1.0, rect.center().y);
    let end = start + egui::vec2(dx, 0.0);
    harness.hover_at(start);
    harness.run();
    harness.drag_at(start);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(start + egui::vec2(dx * step as f32 / 4.0, 0.0));
        harness.run();
    }
    harness.drop_at(end);
    harness.run();
}

#[test]
fn req_editor_037_open_tab_and_divider_survive_a_restart() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");

    let mut first = harness(&path);
    first.get_by_label("Console").click();
    first.run();
    let left_before = first.state().viewport.rect.left();
    drag_divider(&mut first, 120.0);
    let left = first.state().viewport.rect.left();
    assert!(
        left > left_before + 60.0,
        "the divider moved: {left_before} -> {left}"
    );
    let saved = stored_layout(&mut first);
    assert_ne!(saved, default_layout());
    first
        .state()
        .session
        .save_preferences()
        .expect("save preferences");
    drop(first);

    let on_disk: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("parse");
    assert_eq!(on_disk["pane_layout"], saved);

    let mut second = harness(&path);
    second.get_by_label_contains(CONSOLE_LINE);
    assert!(second.query_by_label(ASSETS_WITHOUT_PROJECT).is_none());
    let restored_left = second.state().viewport.rect.left();
    assert!(
        (restored_left - left).abs() < 0.5,
        "{restored_left} != {left}"
    );
    assert_eq!(stored_layout(&mut second), saved);
}

#[test]
fn req_editor_037_moved_panes_are_restored() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    write_preferences(&path, Some(moved_layout()));

    let mut harness = harness(&path);
    let x = |label: &str| harness.get_by_label(label).rect().left();
    assert!(x("Inspector") < x("Viewport"));
    assert!(x("Viewport") < x("Hierarchy"));
    let viewport = harness.get_by_label("Viewport").rect();
    assert!(viewport.top() < harness.get_by_label("Console").rect().top());
    harness.get_by_label_contains(CONSOLE_LINE);
    assert!(harness.query_by_label(ASSETS_WITHOUT_PROJECT).is_none());

    assert_eq!(stored_layout(&mut harness), moved_layout());
}

// REQ-EDITOR-270, criterion 1
#[test]
fn req_editor_270_a_layout_saved_before_the_environment_pane_gets_it_beside_the_inspector() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    write_preferences(&path, Some(layout_before_the_environment()));

    let mut harness = harness(&path);
    let x = |label: &str| harness.get_by_label(label).rect().left();
    assert!(
        x("Inspector") < x("Environment"),
        "a tab after the Inspector"
    );
    assert!(
        x("Environment") < x("Viewport"),
        "the rest stays where it was"
    );

    assert_eq!(stored_layout(&mut harness), moved_layout());
}

// REQ-EDITOR-270, criterion 1
#[test]
fn req_editor_270_a_saved_inspector_without_a_tab_group_gets_one_with_the_environment() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    let mut layout = layout_before_the_environment();
    layout["root"]["children"][0] = json!({ "kind": "pane", "pane": "Inspector" });
    write_preferences(&path, Some(layout));

    let mut harness = harness(&path);

    assert_eq!(stored_layout(&mut harness), moved_layout());
}

#[test]
fn req_editor_037_reset_layout_saves_the_default() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    write_preferences(&path, Some(moved_layout()));

    let mut harness = harness(&path);
    harness.get_by_label("Window").click();
    harness.run();
    harness.get_by_label("Reset Layout").click();
    harness.run();

    assert_eq!(stored_layout(&mut harness), default_layout());
}

#[test]
fn req_editor_037_a_preferences_file_of_the_old_interface_still_loads() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    let mut preferences = EditorPreferences::default();
    preferences.window_width = WINDOW_WIDTH;
    preferences.pane_layout = Some(moved_layout());
    let mut file = serde_json::to_value(&preferences).expect("preferences as JSON");
    // Fields that only the old interface wrote; they are no longer read.
    file["theme"] = json!("light");
    file["window_maximized"] = json!(true);
    file["layout_preset"] = json!("WideViewport");
    file["dock_layout"] = json!({ "root": { "Leaf": { "panels": ["hierarchy"] } } });
    std::fs::write(&path, file.to_string()).expect("write preferences");

    let loaded = EditorPreferences::load_from(&path);
    assert_eq!(loaded.window_width, WINDOW_WIDTH);
    assert_eq!(loaded.pane_layout, Some(moved_layout()));
}

/// Unusable variants of [`moved_layout`], each with what is wrong with it.
fn unusable_layouts() -> Vec<(&'static str, Value)> {
    let changed = |pointer: &str, value: Value| {
        let mut layout = moved_layout();
        *layout.pointer_mut(pointer).expect("pointer") = value;
        layout
    };
    let panes = "/root/children/1/children/1/children";
    vec![
        ("not a layout", json!(42)),
        ("no root", json!({ "version": 1 })),
        ("another version", changed("/version", json!(2))),
        (
            "unknown pane",
            changed("/root/children/0/children/0/pane", json!("Profiler")),
        ),
        (
            "missing pane",
            changed(panes, json!([{ "kind": "pane", "pane": "Assets" }])),
        ),
        (
            "pane twice",
            changed("/root/children/0/children/0/pane", json!("Hierarchy")),
        ),
        ("no open tab", changed("/root/children/0/active", json!(5))),
        (
            "empty group",
            changed("/root/children/0/children", json!([])),
        ),
        ("too few shares", changed("/root/shares", json!([1.0, 1.0]))),
        ("negative share", changed("/root/shares/0", json!(-1.0))),
        ("unknown kind", changed("/root/kind", json!("grid"))),
    ]
}

#[test]
fn req_editor_038_unusable_layout_gives_the_default() {
    let default = default_layout();
    for (what, layout) in unusable_layouts() {
        let dir = TempDir::new().expect("temp dir");
        let path = dir.path().join("preferences.json");
        write_preferences(&path, Some(layout));

        let mut harness = harness(&path);
        assert_eq!(
            harness.state().session.preferences.window_width,
            WINDOW_WIDTH,
            "{what}: the other preferences are kept"
        );
        harness.get_by_label(ASSETS_WITHOUT_PROJECT);
        assert_eq!(stored_layout(&mut harness), default, "{what}");
    }
}

#[test]
fn req_editor_038_preferences_without_a_layout_load() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    write_preferences(&path, None);
    assert!(!fs::read_to_string(&path)
        .expect("read")
        .contains("pane_layout"));

    let mut harness = harness(&path);
    let preferences = &harness.state().session.preferences;
    assert_eq!(preferences.window_width, WINDOW_WIDTH);
    assert_eq!(preferences.pane_layout, None);
    assert_eq!(stored_layout(&mut harness), default_layout());
}

#[test]
fn req_editor_038_damaged_preferences_file_gives_the_default() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    fs::write(&path, "{ \"window_width\": 1000, \"pane_layout\": ").expect("write");

    let mut harness = harness(&path);
    harness.get_by_label(ASSETS_WITHOUT_PROJECT);
    assert_eq!(stored_layout(&mut harness), default_layout());
}

// REQ-EDITOR-066: the Window menu offers arrangements of the panes.

fn choose_layout(harness: &mut Harness<'static, EditorShell>, preset: &str) {
    for label in ["Window", "Layout", preset] {
        harness.get_by_label(label).click();
        harness.run();
    }
}

/// The rectangle of the tab of a pane.
fn tab(harness: &Harness<'static, EditorShell>, pane: &str) -> egui::Rect {
    harness.get_by_label(pane).rect()
}

#[test]
fn req_editor_066_wide_viewport_puts_the_other_panes_under_the_viewport() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(&dir.path().join("preferences.json"));
    let top = |pane: &str| tab(&harness, pane).top();
    assert_eq!(top("Hierarchy"), top("Viewport"));

    choose_layout(&mut harness, "Wide Viewport");

    let viewport = tab(&harness, "Viewport");
    assert!(
        viewport.left() < 20.0,
        "the Viewport starts at the left edge"
    );
    for pane in ["Hierarchy", "Inspector", "Assets", "Console"] {
        assert!(
            tab(&harness, pane).top() > viewport.bottom() + 300.0,
            "{pane}"
        );
    }
    assert!(tab(&harness, "Hierarchy").left() < tab(&harness, "Assets").left());
    assert!(tab(&harness, "Console").left() < tab(&harness, "Inspector").left());
}

#[test]
fn req_editor_066_debug_gives_the_console_an_area_of_its_own() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(&dir.path().join("preferences.json"));
    assert!(
        harness.query_by_label_contains(CONSOLE_LINE).is_none(),
        "behind Assets"
    );

    choose_layout(&mut harness, "Debug");

    harness.get_by_label_contains(CONSOLE_LINE);
    let (viewport, console) = (tab(&harness, "Viewport"), tab(&harness, "Console"));
    assert_eq!(console.left(), viewport.left());
    let height = console.top() - viewport.top();
    assert!((height - 330.0).abs() < 30.0, "half of the area: {height}");
    let (hierarchy, assets) = (tab(&harness, "Hierarchy"), tab(&harness, "Assets"));
    assert_eq!(hierarchy.top(), assets.top(), "tabs of one group");
    assert!(assets.right() < viewport.left());
}

#[test]
fn req_editor_066_standard_is_the_default_layout_and_shows_hidden_panes() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(&dir.path().join("preferences.json"));
    choose_layout(&mut harness, "Debug");
    harness.get_by_label("Window").click();
    harness.run();
    harness.get_by_label("Show Inspector").click();
    harness.run();
    assert!(harness.query_by_label("Inspector").is_none());

    choose_layout(&mut harness, "Standard");

    assert!(harness.query_by_label("Inspector").is_some());
    assert_eq!(stored_layout(&mut harness), default_layout());
}

#[test]
fn req_editor_066_a_chosen_layout_is_restored_at_the_next_start() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("preferences.json");
    let mut first = harness(&path);
    choose_layout(&mut first, "Wide Viewport");
    let chosen = stored_layout(&mut first);
    assert_ne!(chosen, default_layout());
    first
        .state_mut()
        .session
        .save_preferences()
        .expect("preferences are saved");
    drop(first);

    let mut second = harness(&path);
    assert_eq!(stored_layout(&mut second), chosen);
    assert!(tab(&second, "Hierarchy").top() > tab(&second, "Viewport").bottom());
}

#[test]
fn req_editor_094_each_tab_is_named_by_its_pane_and_shows_which_is_active() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(&dir.path().join("preferences.json"));
    let toggled = |harness: &Harness<'static, EditorShell>, name: &str| {
        harness.get_by_label(name).accesskit_node().toggled()
            == Some(egui::accesskit::Toggled::True)
    };
    for name in ["Hierarchy", "Viewport", "Inspector", "Assets"] {
        assert!(
            toggled(&harness, name),
            "{name} is the active tab of its group"
        );
    }
    assert!(!toggled(&harness, "Console"));
    harness.get_by_label("Console").click();
    harness.run();
    assert!(toggled(&harness, "Console"));
    assert!(!toggled(&harness, "Assets"));
}
