//! REQ-EDITOR-001: the editor's state and operations run with no window and no GPU device.
//!
//! Every test here creates an [`EditorSession`] and drives it directly. Nothing in this file
//! creates a window, an event loop or a wgpu device.

use std::path::Path;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::{EditorSession, NoticeLevel, PlayState, SaveOutcome};

/// A session whose preferences live in a temporary directory.
fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"))
}

fn entity_names(session: &EditorSession) -> Vec<String> {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .map(|entity| entity.name.clone())
        .collect()
}

fn id_of(session: &EditorSession, name: &str) -> uuid::Uuid {
    session
        .active_document()
        .expect("a scene is active")
        .entities
        .iter()
        .find(|entity| entity.name == name)
        .expect("entity exists")
        .id
}

#[test]
fn req_editor_001_create_select_delete_and_undo() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    assert!(!session.create_entity("Orphan"), "no scene is open yet");

    session.new_scene();
    assert!(session.create_entity("Cube"));
    assert!(session.create_entity("Sphere"));
    assert!(session.is_active_scene_dirty());

    session.set_selection(vec![id_of(&session, "Sphere")]);
    assert_eq!(session.delete_selected(), 1);
    assert_eq!(entity_names(&session), ["Cube"]);
    assert!(session.selection().is_empty());

    assert!(session.undo());
    assert_eq!(entity_names(&session), ["Cube", "Sphere"]);
    assert!(session.can_redo());
    assert!(session.redo());
    assert_eq!(entity_names(&session), ["Cube"]);
}

#[test]
fn req_editor_001_rename_can_be_undone() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let id = id_of(&session, "Cube");

    assert!(session.rename_entity(id, "Cube".to_string(), "Crate".to_string()));
    assert_eq!(entity_names(&session), ["Crate"]);
    assert!(!session.rename_entity(id, "Crate".to_string(), "Crate".to_string()));

    assert!(session.undo());
    assert_eq!(entity_names(&session), ["Cube"]);
}

#[test]
fn req_editor_001_copy_and_paste_select_the_copy() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert_eq!(session.paste(), 0, "the clipboard starts empty");

    session.create_entity("Cube");
    let original = id_of(&session, "Cube");
    session.set_selection(vec![original]);
    assert_eq!(session.copy_selected(), 1);
    assert_eq!(session.paste(), 1);

    assert_eq!(entity_names(&session), ["Cube", "Cube (Copy)"]);
    let copy = id_of(&session, "Cube (Copy)");
    assert_ne!(copy, original);
    assert_eq!(session.selection(), [copy]);
}

#[test]
fn req_editor_001_save_and_load_round_trip() {
    let dir = TempDir::new().expect("temp dir");
    let scene_path = dir.path().join("level.scene.json");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.create_entity("Sphere");

    let now = Instant::now();
    assert_eq!(session.save_active_scene(now), SaveOutcome::NeedsPath);
    assert_eq!(
        session.save_active_scene_as(&scene_path, now),
        SaveOutcome::Saved
    );
    assert!(!session.is_active_scene_dirty());
    assert!(
        session.preferences_path().exists(),
        "recent files are saved"
    );

    let mut reopened = self::session(&dir);
    assert_eq!(
        reopened.preferences.get_recent_files(),
        std::slice::from_ref(&scene_path)
    );
    assert!(reopened.open_scene(&scene_path));
    assert_eq!(entity_names(&reopened), ["Cube", "Sphere"]);
    assert!(!reopened.is_active_scene_dirty());
}

#[test]
fn req_editor_001_failures_are_reported_as_notices() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);

    assert_eq!(
        session.save_active_scene(Instant::now()),
        SaveOutcome::NoScene
    );
    assert!(!session.open_scene(Path::new("/nonexistent/missing.scene.json")));

    let notices = session.take_notices();
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].level, NoticeLevel::Warn);
    assert_eq!(notices[1].level, NoticeLevel::Error);
    assert!(notices[1].message.starts_with("Failed to open scene"));
    assert!(session.take_notices().is_empty(), "notices are taken once");
}

#[test]
fn req_editor_001_autosave_waits_for_the_interval() {
    let dir = TempDir::new().expect("temp dir");
    let scene_path = dir.path().join("level.scene.json");
    let mut session = session(&dir);
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 60;
    session.new_scene();
    session.create_entity("Cube");

    let start = Instant::now();
    assert!(!session.autosave_if_due(start), "a scene without a file");
    session.save_active_scene_as(&scene_path, start);
    assert!(!session.autosave_if_due(start), "nothing changed");

    session.create_entity("Sphere");
    assert!(!session.autosave_if_due(start + Duration::from_secs(59)));
    assert!(session.is_active_scene_dirty());
    assert!(session.autosave_if_due(start + Duration::from_secs(60)));
    assert!(
        session.is_active_scene_dirty(),
        "a copy is written, the scene is not saved"
    );

    session.preferences.auto_save = false;
    session.create_entity("Light");
    assert!(!session.autosave_if_due(start + Duration::from_secs(600)));
}

#[test]
fn req_editor_001_stop_restores_scene_selection_and_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    assert!(!session.play(), "no scene is open");

    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    session.set_selection(vec![cube]);
    let camera_before = session.camera.position();

    assert!(session.play());
    assert_eq!(session.play_state(), PlayState::Playing);
    assert!(!session.play(), "already playing");
    assert!(session.pause());
    assert_eq!(session.play_state(), PlayState::Paused);
    assert!(session.resume());

    session.create_entity("Spawned While Playing");
    session.clear_selection();
    session.camera.orbit(40.0, 10.0, 0.01);
    assert_ne!(session.camera.position(), camera_before);

    assert!(session.stop());
    assert_eq!(session.play_state(), PlayState::Editing);
    assert_eq!(entity_names(&session), ["Cube"]);
    assert_eq!(session.selection(), [cube]);
    assert_eq!(session.camera.position(), camera_before);
    assert!(!session.stop(), "not in play mode");
}

#[test]
fn req_editor_001_selecting_entities_clears_the_asset_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.selected_asset_path = Some(dir.path().join("texture.png"));

    session.set_selection(vec![id_of(&session, "Cube")]);

    assert_eq!(session.selected_asset_path, None);
}

#[test]
fn req_editor_018_selecting_an_asset_clears_the_entity_selection() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.set_selection(vec![id_of(&session, "Cube")]);

    let texture = dir.path().join("texture.png");
    session.select_asset(texture.clone());

    assert_eq!(session.selected_asset_path, Some(texture));
    assert!(session.selection().is_empty());
}

#[test]
fn req_editor_001_open_and_save_a_project() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session = session(&dir);

    assert!(session.open_project(&dir.path().join("missing")).is_err());
    assert!(session.project.is_none());
    assert!(!session.save_project(), "no project is loaded");

    session.open_project(&root).expect("project opens");
    assert_eq!(
        session.project.as_ref().map(ProjectState::name),
        Some("Demo")
    );
    assert!(session.asset_registry.is_some());
    assert_eq!(session.recent_projects.len(), 1);
    assert_eq!(
        session.preferences.project.last_project_path,
        Some(root.clone())
    );

    let scene_path = root.join("level.scene.json");
    session.new_scene();
    session.create_entity("Cube");
    session.save_active_scene_as(&scene_path, Instant::now());
    session.create_entity("Sphere");
    session.new_scene();
    session.create_entity("Never Saved");
    session.take_notices();

    assert!(session.save_project());
    let notices = session.take_notices();
    assert_eq!(
        notices.last().map(|notice| notice.message.as_str()),
        Some("Project 'Demo' saved, 1 scenes saved, 1 scenes need Save As")
    );

    let reopened = self::session(&dir);
    assert_eq!(
        reopened.recent_projects.len(),
        1,
        "recent projects are saved"
    );
}

#[test]
fn req_editor_009_reparent_skips_what_cannot_or_need_not_move() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    for name in ["Car", "Wheel", "Bolt", "Garage"] {
        session.create_entity(name);
    }
    let [car, wheel, bolt, garage] = ["Car", "Wheel", "Bolt", "Garage"].map(|n| id_of(&session, n));
    let parent_of = |session: &EditorSession, id| {
        let document = session.active_document().expect("a scene is active");
        document.get_entity(id).expect("entity exists").parent
    };
    assert_eq!(session.reparent(&[wheel], Some(car)), 1);
    assert_eq!(session.reparent(&[bolt], Some(wheel)), 1);

    assert_eq!(session.reparent(&[wheel], Some(car)), 0, "already there");
    assert_eq!(session.reparent(&[car], Some(car)), 0, "under itself");
    assert_eq!(
        session.reparent(&[car], Some(bolt)),
        0,
        "under a descendant"
    );
    assert_eq!(parent_of(&session, car), None);

    // Car and its descendant Bolt are moved together: only Car changes parent.
    assert_eq!(session.reparent(&[car, bolt], Some(garage)), 1);
    assert_eq!(parent_of(&session, car), Some(garage));
    assert_eq!(parent_of(&session, bolt), Some(wheel));

    assert_eq!(session.reparent(&[wheel], None), 1);
    assert_eq!(parent_of(&session, wheel), None);
    assert!(session.undo());
    assert_eq!(parent_of(&session, wheel), Some(car));
}

#[test]
fn req_editor_010_duplicate_selects_the_copies() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert_eq!(session.duplicate_selected(), 0, "nothing is selected");

    session.create_entity("Cube");
    session.set_selection(vec![id_of(&session, "Cube")]);
    assert_eq!(session.duplicate_selected(), 1);

    assert_eq!(entity_names(&session), ["Cube", "Cube (Copy)"]);
    assert_eq!(session.selection(), [id_of(&session, "Cube (Copy)")]);
    assert!(session.undo());
    assert_eq!(entity_names(&session), ["Cube"]);
}

#[test]
fn req_editor_001_session_code_names_no_window_or_gpu_api() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/session");
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("session directory") {
        let path = entry.expect("directory entry").path();
        let source = std::fs::read_to_string(&path).expect("source file");
        for forbidden in ["wgpu", "winit", "vibe_ui"] {
            assert!(
                !source.contains(forbidden),
                "{} mentions `{forbidden}`",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 5, "expected the session's source files");
}

/// A session with one scene and one entity, "Cube", that has a component "Light".
fn session_with_cube(dir: &TempDir) -> (EditorSession, uuid::Uuid) {
    let mut session = session(dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let light = vibe_scene::ComponentData(serde_json::json!({ "intensity": 1.0, "kind": "point" }));
    session
        .active_document_mut()
        .and_then(|document| document.get_entity_mut(cube))
        .expect("Cube exists")
        .components
        .insert("Light".to_string(), light);
    (session, cube)
}

fn cube(session: &EditorSession) -> &vibe_scene::EntityData {
    let document = session.active_document().expect("a scene is active");
    document
        .get_entity(id_of(session, "Cube"))
        .expect("Cube exists")
}

#[test]
fn req_editor_012_the_enabled_flag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_cube(&dir);
    assert!(!session.set_entity_enabled(id, true), "already enabled");

    assert!(session.set_entity_enabled(id, false));
    assert!(!cube(&session).enabled);
    assert!(session.undo());
    assert!(cube(&session).enabled);
    assert!(!session.set_entity_enabled(uuid::Uuid::new_v4(), false));
}

#[test]
fn req_editor_013_changes_of_one_drag_are_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_cube(&dir);
    let at = |x: f32| {
        let mut transform = vibe_core::Transform::default();
        transform.position.x = x;
        transform
    };
    let (first_drag, second_drag) = (Some(uuid::Uuid::new_v4()), Some(uuid::Uuid::new_v4()));

    assert!(session.set_entity_transform(id, at(1.0), first_drag));
    assert!(session.set_entity_transform(id, at(2.0), first_drag));
    assert!(session.set_entity_transform(id, at(3.0), second_drag));
    assert!(session.set_entity_transform(id, at(4.0), None));
    assert!(session.set_entity_transform(id, at(5.0), None));
    assert!(
        !session.set_entity_transform(id, at(5.0), None),
        "no change"
    );

    for expected in [4.0, 3.0, 2.0, 0.0] {
        assert!(session.undo());
        assert_eq!(cube(&session).transform.position.x, expected);
    }
    assert!(session.redo());
    assert_eq!(cube(&session).transform.position.x, 2.0);
}

#[test]
fn req_editor_014_set_component_changes_that_component_only() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, id) = session_with_cube(&dir);
    let new_light =
        vibe_scene::ComponentData(serde_json::json!({ "intensity": 2.0, "kind": "point" }));
    assert!(!session.set_component(id, "Camera", new_light.clone(), None));

    assert!(session.set_component(id, "Light", new_light, None));
    assert_eq!(cube(&session).components["Light"].0["intensity"], 2.0);
    assert_eq!(cube(&session).components.len(), 1);
    assert!(session.undo());
    assert_eq!(cube(&session).components["Light"].0["intensity"], 1.0);
}

/// The transform of the entity called `name` in the active scene.
fn transform_of(session: &EditorSession, name: &str) -> vibe_core::Transform {
    let document = session.active_document().expect("a scene is active");
    document
        .get_entity(id_of(session, name))
        .expect("entity exists")
        .transform
}

/// `transform` moved by `offset`.
fn moved(transform: vibe_core::Transform, offset: glam::Vec3) -> vibe_core::Transform {
    vibe_core::Transform {
        position: transform.position + offset,
        ..transform
    }
}

#[test]
fn req_editor_027_a_transform_drag_is_one_undo_step() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let start = transform_of(&session, "Cube");
    session
        .scenes
        .active_scene_mut()
        .expect("scene")
        .mark_clean();

    assert!(session.begin_transform_drag(cube));
    for step in 1..=5 {
        assert!(session.drag_transform(moved(start, glam::Vec3::X * step as f32)));
    }
    assert!(
        !session.is_active_scene_dirty(),
        "nothing is recorded during the drag"
    );
    assert!(session.end_transform_drag());
    assert!(session.is_active_scene_dirty());
    let after_first = transform_of(&session, "Cube");
    assert_eq!(after_first.position, glam::Vec3::X * 5.0);

    assert!(session.begin_transform_drag(cube));
    assert!(session.drag_transform(moved(after_first, glam::Vec3::Y)));
    assert!(session.end_transform_drag());

    assert!(session.undo());
    assert_eq!(
        transform_of(&session, "Cube").position,
        after_first.position
    );
    assert!(session.undo());
    assert_eq!(transform_of(&session, "Cube").position, start.position);
    assert!(session.redo());
    assert_eq!(
        transform_of(&session, "Cube").position,
        after_first.position
    );
}

#[test]
fn req_editor_027_a_drag_with_no_change_or_no_drag_records_nothing() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let start = transform_of(&session, "Cube");

    assert!(
        !session.drag_transform(moved(start, glam::Vec3::X)),
        "no drag is open"
    );
    assert!(!session.end_transform_drag());
    assert!(
        !session.begin_transform_drag(uuid::Uuid::new_v4()),
        "no such entity"
    );

    assert!(session.begin_transform_drag(cube));
    assert!(session.is_dragging_transform());
    assert!(session.drag_transform(moved(start, glam::Vec3::X)));
    assert!(session.drag_transform(start));
    assert!(
        !session.end_transform_drag(),
        "the transform is back where it was"
    );
    assert!(!session.is_dragging_transform());
    assert!(session.undo(), "the creation is the last step");
    assert!(entity_names(&session).is_empty());
}

#[test]
fn req_editor_025_no_transform_drag_in_play_mode() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");

    assert!(session.play());
    assert!(!session.begin_transform_drag(cube));
    assert!(session.pause());
    assert!(!session.begin_transform_drag(cube));
    assert!(session.stop());
    assert!(session.begin_transform_drag(cube));
}

#[test]
fn req_editor_028_focus_needs_a_selection_and_keeps_the_view_direction() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    let cube = id_of(&session, "Cube");
    let document = session.active_document_mut().expect("scene");
    document
        .get_entity_mut(cube)
        .expect("entity")
        .transform
        .position = glam::Vec3::new(7.0, 1.0, -3.0);
    let before = session.camera.clone();

    assert!(!session.focus_on_selection(), "nothing is selected");
    assert_eq!(session.camera.position(), before.position());

    session.set_selection(vec![cube]);
    assert!(session.focus_on_selection());
    assert_eq!(session.camera.target, glam::Vec3::new(7.0, 1.0, -3.0));
    assert_eq!(
        (session.camera.yaw, session.camera.pitch),
        (before.yaw, before.pitch)
    );
    assert!(session.camera.distance >= 0.5 && session.camera.distance < before.distance);
}

#[test]
fn req_editor_030_a_model_is_added_as_one_step_but_not_during_play() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let root = dir.path().join("demo");
    std::fs::create_dir_all(&root).expect("project directory");
    ProjectState::create(&root, "Demo").expect("project is created");
    session.open_project(&root).expect("project opens");
    let model = root.join("Content").join("robot.glb");
    let model = model.as_path();
    assert!(
        !session.add_model(model, glam::Vec3::ZERO),
        "no scene is open"
    );

    session.new_scene();
    assert!(session.play());
    session.take_notices();
    assert!(!session.add_model(model, glam::Vec3::ZERO));
    let notices = session.take_notices();
    assert!(notices
        .iter()
        .any(|notice| notice.level == NoticeLevel::Warn && notice.message.contains("Play")));
    assert!(session.stop());

    assert!(session.add_model(model, glam::Vec3::new(1.0, 0.0, 2.0)));
    assert_eq!(entity_names(&session), ["robot"]);
    assert_eq!(
        transform_of(&session, "robot").position,
        glam::Vec3::new(1.0, 0.0, 2.0)
    );
    assert!(session.undo());
    assert!(entity_names(&session).is_empty());
}

#[test]
fn req_editor_034_unsaved_scenes_leave_out_blank_untitled_scenes() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.new_scene();
    assert!(
        session.is_active_scene_dirty(),
        "a new scene counts as changed"
    );
    assert!(
        session.unsaved_scenes().is_empty(),
        "but closing it loses nothing"
    );

    session.create_entity("Cube");
    let file = dir.path().join("first.scene.json");
    session.save_active_scene_as(&file, Instant::now());
    assert!(session.unsaved_scenes().is_empty(), "saved");

    session.create_entity("Sphere");
    session.new_scene();
    session.create_entity("Cone");
    let unsaved = session.unsaved_scenes();
    let names: Vec<_> = unsaved.iter().map(|scene| scene.name.as_str()).collect();
    assert_eq!(names, ["first", "Untitled Scene 2"]);
    assert!(unsaved[0].has_file);
    assert!(!unsaved[1].has_file);
}

#[test]
fn req_editor_034_a_scene_is_saved_by_its_tab_whether_active_or_not() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let file = dir.path().join("first.scene.json");
    session.new_scene();
    session.save_active_scene_as(&file, Instant::now());
    session.create_entity("Cube");
    session.new_scene();
    session.create_entity("Cone");
    let [first, second] =
        [0, 1].map(|index| session.scenes.get(index).expect("scene is open").tab_id());

    assert_eq!(
        session.save_scene(first, Instant::now()),
        SaveOutcome::Saved
    );
    let unsaved = session.unsaved_scenes();
    assert_eq!(unsaved.len(), 1, "the first scene is saved, not the active");
    assert_eq!(unsaved[0].name, "Untitled Scene 2");
    assert_eq!(
        session.save_scene(second, Instant::now()),
        SaveOutcome::NeedsPath
    );

    let missing = dir.path().join("missing").join("second.scene.json");
    assert_eq!(
        session.save_scene_as(second, &missing, Instant::now()),
        SaveOutcome::Failed
    );
    let notice = session.latest_notice().expect("the failure is reported");
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.message.starts_with("Failed to save scene"));

    let second_file = dir.path().join("second.scene.json");
    assert_eq!(
        session.save_scene_as(second, &second_file, Instant::now()),
        SaveOutcome::Saved
    );
    assert!(session.unsaved_scenes().is_empty());
    assert_eq!(
        session.save_scene(9_999_999, Instant::now()),
        SaveOutcome::NoScene
    );
}

#[test]
fn req_editor_031_switching_project_replaces_the_scenes_unless_it_fails() {
    let dir = TempDir::new().expect("temp dir");
    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    let mut session = session(&dir);
    session.new_scene();
    session.create_entity("Cube");
    session.new_scene();
    session.take_notices();

    assert!(session.switch_project(&dir.path().join("missing")).is_err());
    assert_eq!(session.scenes.len(), 2, "nothing is closed");
    let notice = session.latest_notice().expect("the failure is reported");
    assert!(notice.message.starts_with("Failed to open project"));

    session.switch_project(&root).expect("project opens");
    assert_eq!(session.scenes.len(), 1, "replaced by a new scene");
    assert_eq!(session.active_document().map(|d| d.entities.len()), Some(0));
    assert_eq!(
        session.preferences.project.last_project_path,
        Some(root.clone())
    );
    assert_eq!(session.recent_projects.projects()[0].path, root);

    let mut project = ProjectState::load(&root).expect("project loads");
    project.descriptor.startup.default_scene = Some("Scenes/main.scene.json".to_string());
    project.save().expect("project is saved");
    let main = root.join("Content").join("Scenes").join("main.scene.json");
    session.save_active_scene_as(&main, Instant::now());
    session.new_scene();
    session.switch_project(&root).expect("project opens again");
    let active = session.scenes.active_scene().expect("a scene is active");
    assert_eq!(active.path(), Some(main.as_path()), "the default scene");
    assert_eq!(session.scenes.len(), 1);
    assert_eq!(
        session.scene_folder(),
        Some(root.join("Content").join("Scenes")),
        "file dialogs for scenes start in the project's Scenes folder"
    );
}

#[test]
fn req_editor_032_create_project_checks_the_name_and_the_location() {
    let dir = TempDir::new().expect("temp dir");
    let location = dir.path();
    std::fs::write(location.join("file"), b"").expect("file");
    ProjectState::create(&location.join("Taken"), "Taken").expect("project is created");
    let check = |name: &str, location: &Path| EditorSession::new_project_folder(location, name);

    for name in [" ", "a/b", "a\\b", ".", ".."] {
        assert!(check(name, location).is_err(), "{name}");
    }
    assert!(check("Game", &location.join("missing")).is_err());
    assert!(check("Game", Path::new("")).is_err());
    assert!(check("file", location).is_err(), "a file is in the way");
    assert!(check("Taken", location).is_err(), "a project is there");
    assert_eq!(check(" Game ", location), Ok(location.join("Game")));

    let mut session = session(&dir);
    assert!(session.create_project(location, "Taken").is_err());
    assert!(session.project.is_none());
    let root = session.create_project(location, "Game").expect("created");
    assert_eq!(root, location.join("Game"));
    assert!(root.join("vibe.project.toml").is_file());
    assert_eq!(
        session.project.as_ref().map(ProjectState::name),
        Some("Game")
    );
    assert_eq!(session.scenes.len(), 1);
}
