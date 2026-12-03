//! Tests of the status bar and of the window title, with no window (REQ-EDITOR-047 and
//! REQ-EDITOR-048).

use std::time::Instant;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_fonts, EditorShell};

fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"))
}

fn harness(session: EditorSession) -> Harness<'static, EditorShell> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, shell: &mut EditorShell| shell.ui(ui),
            EditorShell::new(session),
        );
    harness.run();
    harness
}

#[test]
fn req_editor_047_the_status_bar_names_the_selection_and_counts_the_entities() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir));
    assert!(harness.query_by_label("Selection: none").is_some());
    assert!(harness.query_by_label("Entities: 0").is_some());

    let session = &mut harness.state_mut().session;
    session.new_scene();
    session.create_entity("Cube");
    session.create_entity("Sphere");
    let ids: Vec<_> = {
        let document = session.active_document().expect("scene");
        document.entities.iter().map(|entity| entity.id).collect()
    };
    session.set_selection(vec![ids[0]]);
    harness.run();
    assert!(harness.query_by_label("Selection: Cube").is_some());
    assert!(harness.query_by_label("Entities: 2").is_some());

    harness.state_mut().session.set_selection(ids);
    harness.run();
    assert!(harness.query_by_label("Selection: 2 entities").is_some());
}

#[test]
fn req_editor_047_the_status_bar_follows_the_camera() {
    let dir = TempDir::new().expect("temp dir");
    let mut harness = harness(session(&dir));
    let text = |harness: &Harness<'static, EditorShell>| {
        let camera = harness.state().session.camera.position();
        format!(
            "Camera: ({:.1}, {:.1}, {:.1})",
            camera.x, camera.y, camera.z
        )
    };
    let before = text(&harness);
    assert!(harness.query_by_label(&before).is_some());

    harness.state_mut().session.camera.zoom(5.0, 0.1);
    harness.run();
    let after = text(&harness);
    assert_ne!(before, after);
    assert!(harness.query_by_label(&after).is_some());
}

#[test]
fn req_editor_048_the_title_names_the_project_and_the_active_scene() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    let title = |session: EditorSession| -> (String, EditorSession) {
        let shell = EditorShell::new(session);
        (shell.window_title(), shell.session)
    };
    let (text, mut session_back) = title(std::mem::replace(&mut session, self::session(&dir)));
    assert_eq!(text, "Vibe Editor");

    session_back.new_scene();
    let (text, mut session_back) = title(session_back);
    assert_eq!(text, "Vibe Editor - Untitled Scene", "nothing to lose yet");

    session_back.create_entity("Cube");
    let (text, mut session_back) = title(session_back);
    assert_eq!(text, "Vibe Editor - Untitled Scene*");

    let file = dir.path().join("level.scene.json");
    session_back.save_active_scene_as(&file, Instant::now());
    let (text, mut session_back) = title(session_back);
    assert_eq!(text, "Vibe Editor - level");

    let root = dir.path().join("demo");
    ProjectState::create(&root, "Demo").expect("project is created");
    session_back.switch_project(&root).expect("project opens");
    let (text, mut session_back) = title(session_back);
    assert_eq!(text, "Vibe Editor - Demo - Untitled Scene 2");

    let tab_id = session_back.scenes.active_scene().expect("scene").tab_id();
    assert!(session_back.close_scene(tab_id));
    let (text, _) = title(session_back);
    assert_eq!(text, "Vibe Editor - Demo");
}
