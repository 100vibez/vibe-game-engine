//! Tests of the autosaved copies of scenes: when they are removed, how they are recovered
//! (REQ-EDITOR-051), and how autosave is turned on (REQ-EDITOR-052). When a copy is written
//! is REQ-EDITOR-046, tested in `play_mode.rs`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;
use vibe_editor::session::{autosave_path, EditorSession, SaveOutcome};
use vibe_editor::shell::EditorShell;

use crate::support::*;

/// A minute: the autosave interval of these tests.
const INTERVAL: Duration = Duration::from_secs(60);

fn entity_names(session: &EditorSession) -> Vec<String> {
    let document = session.active_document().expect("a scene is active");
    let entities = document.entities.iter();
    entities.map(|entity| entity.name.clone()).collect()
}

/// A session with autosave on and the scene `level.vscene`, saved with the entity Cube.
fn session_with_saved_scene(dir: &TempDir) -> (EditorSession, PathBuf) {
    let mut session = session(dir);
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 60;
    session.new_scene();
    session.create_entity("Cube");
    let file = dir.path().join("level.vscene");
    session.save_active_scene_as(&file, Instant::now());
    (session, file)
}

/// A time later than every time that an earlier call gave. A save never moves the interval
/// back, so the chosen times of the checks must not go back either.
fn later() -> Instant {
    static CALLS: AtomicU32 = AtomicU32::new(1);
    Instant::now() + INTERVAL * 4 * CALLS.fetch_add(1, Ordering::Relaxed)
}

/// Adds the entity `name` and lets a whole interval pass, so that a copy is written.
fn change_and_autosave(session: &mut EditorSession, name: &str) {
    session.create_entity(name);
    let start = later();
    // The first check, or a round when the last one is an interval back.
    session.autosave_if_due(start);
    session.wait_for_autosave();
    assert!(session.autosave_if_due(start + INTERVAL + INTERVAL));
    session.wait_for_autosave();
}

/// What a run of the editor that did not end in order leaves: the scene file with Cube, and
/// a copy with Cube and Cone.
fn scene_with_a_left_over_copy(dir: &TempDir) -> PathBuf {
    let (mut session, file) = session_with_saved_scene(dir);
    change_and_autosave(&mut session, "Cone");
    assert!(autosave_path(&file).is_file());
    file
}

fn reopened(dir: &TempDir, file: &Path) -> EditorSession {
    let mut session = EditorSession::with_preferences_path(dir.path().join("second.json"));
    assert!(session.open_scene(file));
    session
}

#[test]
fn req_editor_051_the_copy_is_next_to_the_scene_and_hidden() {
    let copy = autosave_path(Path::new("/project/Content/Scenes/level.vscene"));
    assert_eq!(
        copy,
        Path::new("/project/Content/Scenes/.level.vscene.autosave")
    );
}

#[test]
fn req_editor_051_every_changed_scene_with_a_file_gets_a_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, first) = session_with_saved_scene(&dir);
    session.new_scene();
    session.create_entity("Sphere");
    let second = dir.path().join("other.vscene");
    session.save_active_scene_as(&second, Instant::now());
    session.new_scene();
    session.create_entity("Untitled entity");
    let unchanged = dir.path().join("unchanged.vscene");
    session.new_scene();
    session.save_active_scene_as(&unchanged, Instant::now());

    let tabs: Vec<u64> = session.scenes.iter().map(|scene| scene.tab_id()).collect();
    session.activate_scene(tabs[0]);
    session.create_entity("Cone");
    session.activate_scene(tabs[1]);
    change_and_autosave(&mut session, "Torus");

    assert!(autosave_path(&first).is_file(), "changed, not active");
    assert!(autosave_path(&second).is_file(), "changed and active");
    assert!(!autosave_path(&unchanged).exists(), "nothing to keep");
    let files = std::fs::read_dir(dir.path()).expect("folder").count();
    assert_eq!(
        files, 6,
        "three scenes, two copies, the configuration folder"
    );
}

#[test]
fn req_editor_051_saving_or_closing_the_scene_removes_its_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&dir);
    change_and_autosave(&mut session, "Cone");
    assert!(autosave_path(&file).is_file());
    session.save_active_scene(Instant::now());
    assert!(!autosave_path(&file).exists(), "saved");

    change_and_autosave(&mut session, "Torus");
    assert!(autosave_path(&file).is_file());
    let tab_id = session.scenes.active_scene().expect("scene").tab_id();
    assert!(session.close_scene(tab_id));
    assert!(!autosave_path(&file).exists(), "closed without saving");
}

#[test]
fn req_editor_051_save_as_removes_the_copy_of_the_old_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&dir);
    change_and_autosave(&mut session, "Cone");
    assert!(autosave_path(&file).is_file());
    let other = dir.path().join("other.vscene");
    assert_eq!(
        session.save_active_scene_as(&other, Instant::now()),
        SaveOutcome::Saved
    );
    assert!(!autosave_path(&file).exists(), "the copy of the old file");
    assert!(!autosave_path(&other).exists(), "the new file has none");

    let session = reopened(&dir, &file);
    assert_eq!(session.recoverable_scene(), None, "nothing to recover");
}

#[test]
fn req_editor_051_exit_and_another_project_remove_the_copies() {
    let dir = TempDir::new().expect("temp dir");
    let (session, file) = session_with_saved_scene(&dir);
    let (mut harness, _) = shell_with_picker(session);
    change_and_autosave(&mut harness.state_mut().session, "Cone");
    harness.state_mut().request_exit();
    harness.run();
    assert!(autosave_path(&file).is_file(), "the question is still open");
    click(&mut harness, "Don't Save");
    assert!(harness.state().exit_requested());
    assert!(!autosave_path(&file).exists());

    let other = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&other);
    change_and_autosave(&mut session, "Cone");
    let root = project(&other, "demo", "Demo");
    session.switch_project(&root).expect("project opens");
    assert!(!autosave_path(&file).exists());
}

#[test]
fn req_editor_051_creating_a_project_removes_the_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&dir);
    change_and_autosave(&mut session, "Cone");
    assert!(autosave_path(&file).is_file());
    session
        .create_project(dir.path(), "Created")
        .expect("project is created");
    assert!(!autosave_path(&file).exists(), "closed for the new project");
}

#[test]
fn req_editor_051_a_left_over_copy_is_offered_and_recovered() {
    let dir = TempDir::new().expect("temp dir");
    let file = scene_with_a_left_over_copy(&dir);
    let mut session = reopened(&dir, &file);
    assert_eq!(entity_names(&session), ["Cube"], "the file as it was saved");
    assert!(!session.is_active_scene_dirty());
    let offer = session.recoverable_scene().expect("the copy is offered");
    assert_eq!(offer.name, "level");

    assert!(session.recover_autosave(offer.tab_id));
    assert_eq!(entity_names(&session), ["Cube", "Cone"]);
    assert!(
        session.is_active_scene_dirty(),
        "recovered changes are unsaved"
    );
    assert!(!session.can_undo());
    assert!(session.recoverable_scene().is_none());
    assert!(
        autosave_path(&file).is_file(),
        "kept until the scene is saved"
    );
    assert!(
        !session.recover_autosave(offer.tab_id),
        "one answer per offer"
    );

    session.save_active_scene(Instant::now());
    assert!(!autosave_path(&file).exists());
    assert!(reopened(&dir, &file).recoverable_scene().is_none());
}

#[test]
fn req_editor_051_a_discarded_copy_is_removed() {
    let dir = TempDir::new().expect("temp dir");
    let file = scene_with_a_left_over_copy(&dir);
    let mut session = reopened(&dir, &file);
    let offer = session.recoverable_scene().expect("the copy is offered");

    assert!(session.discard_autosave(offer.tab_id));
    assert_eq!(entity_names(&session), ["Cube"]);
    assert!(!session.is_active_scene_dirty());
    assert!(!autosave_path(&file).exists());
    assert!(session.recoverable_scene().is_none());
}

#[test]
fn req_editor_051_a_copy_that_equals_the_file_or_cannot_be_read_is_not_offered() {
    let dir = TempDir::new().expect("temp dir");
    let (_, file) = session_with_saved_scene(&dir);
    std::fs::copy(&file, autosave_path(&file)).expect("copy");
    assert!(reopened(&dir, &file).recoverable_scene().is_none());
    assert!(!autosave_path(&file).exists(), "an equal copy is removed");

    std::fs::write(autosave_path(&file), "{ not a scene").expect("write");
    assert!(reopened(&dir, &file).recoverable_scene().is_none());
    assert!(autosave_path(&file).is_file(), "an unreadable copy is left");
}

#[test]
fn req_editor_051_the_shell_asks_and_recovers() {
    let dir = TempDir::new().expect("temp dir");
    let file = scene_with_a_left_over_copy(&dir);
    let (mut harness, _) = shell_with_picker(session(&dir));
    harness.state_mut().session.open_scene(&file);
    harness.run();
    harness.get_by_label("Recover Changes");
    harness.get_by_label_contains("'level' has autosaved changes");

    // No shortcut works while the question is open.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();
    assert_eq!(harness.state().session.scenes.len(), 1);

    click(&mut harness, "Recover");
    harness.run();
    assert!(harness.query_by_label("Recover Changes").is_none());
    assert_eq!(entity_names(&harness.state().session), ["Cube", "Cone"]);
}

#[test]
fn req_editor_051_the_shell_discards() {
    let dir = TempDir::new().expect("temp dir");
    let file = scene_with_a_left_over_copy(&dir);
    let (mut harness, _) = shell_with_picker(session(&dir));
    harness.state_mut().session.open_scene(&file);
    harness.run();
    click(&mut harness, "Discard");
    harness.run();
    assert!(harness.query_by_label("Recover Changes").is_none());
    assert_eq!(entity_names(&harness.state().session), ["Cube"]);
    assert!(!autosave_path(&file).exists());
}

fn autosave_item_is_selected(harness: &mut Shell) -> bool {
    click(harness, "Edit");
    let item = harness.get_by_label("Autosave");
    let selected = item.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    harness.key_press(egui::Key::Escape);
    harness.run();
    selected
}

#[test]
fn req_editor_052_the_edit_menu_turns_autosave_on_and_off() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    assert!(!harness.state().session.is_autosave_on(), "off by default");
    assert!(!autosave_item_is_selected(&mut harness));

    click_menu(&mut harness, "Edit", "Autosave");
    harness.run();
    assert!(harness.state().session.is_autosave_on());
    assert!(autosave_item_is_selected(&mut harness));
    let saved =
        EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"));
    assert!(saved.is_autosave_on(), "the choice is saved at once");

    click_menu(&mut harness, "Edit", "Autosave");
    harness.run();
    assert!(!harness.state().session.is_autosave_on());
}

#[test]
fn req_editor_052_the_running_editor_autosaves() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&dir);
    session.preferences.auto_save_interval_secs = 0;
    let mut harness = harness_of(EditorShell::new(session));
    harness.state_mut().session.create_entity("Cone");
    // The first frame starts the interval, a later one finds it over.
    harness.run();
    harness.run();
    // The copy is written on a thread (REQ-EDITOR-285).
    harness.state_mut().session.wait_for_autosave();
    assert!(autosave_path(&file).is_file());
    assert!(harness.state().session.is_active_scene_dirty());
}

/// Opens Edit > Autosave Every and gives the choices that are shown selected.
fn selected_intervals(harness: &mut Shell) -> Vec<&'static str> {
    click(harness, "Edit");
    click(harness, "Autosave Every");
    let selected = ["1 minute", "5 minutes", "10 minutes", "30 minutes"]
        .into_iter()
        .filter(|label| {
            let item = harness.get_by_label(label);
            item.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
        })
        .collect();
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    selected
}

fn choose_interval(harness: &mut Shell, label: &str) {
    click(harness, "Edit");
    click(harness, "Autosave Every");
    click(harness, label);
}

#[test]
fn req_editor_065_the_edit_menu_sets_the_autosave_interval() {
    let dir = TempDir::new().expect("temp dir");
    let (mut harness, _) = shell_with_picker(session(&dir));
    assert_eq!(selected_intervals(&mut harness), ["5 minutes"], "default");

    choose_interval(&mut harness, "10 minutes");
    let ten_minutes = Duration::from_secs(600);
    assert_eq!(harness.state().session.autosave_interval(), ten_minutes);
    assert_eq!(selected_intervals(&mut harness), ["10 minutes"]);
    assert!(!harness.state().session.is_autosave_on(), "not turned on");
    let saved =
        EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"));
    assert_eq!(saved.autosave_interval(), ten_minutes, "saved at once");

    choose_interval(&mut harness, "1 minute");
    assert_eq!(selected_intervals(&mut harness), ["1 minute"]);
}

#[test]
fn req_editor_065_an_interval_that_is_no_choice_selects_nothing_and_stays() {
    let dir = TempDir::new().expect("temp dir");
    let mut session = session(&dir);
    session.preferences.auto_save_interval_secs = 90;
    let (mut harness, _) = shell_with_picker(session);

    assert!(selected_intervals(&mut harness).is_empty());
    let interval = harness.state().session.autosave_interval();
    assert_eq!(interval, Duration::from_secs(90));
}

#[test]
fn req_editor_065_a_new_interval_counts_from_the_start_of_the_running_one() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&dir);
    session.set_autosave_interval(Duration::from_secs(300));
    session.set_autosave(true);
    let start = Instant::now();
    assert!(!session.autosave_if_due(start), "the interval starts");
    session.create_entity("Cone");
    let after_two_minutes = start + Duration::from_secs(120);
    assert!(!session.autosave_if_due(after_two_minutes), "five minutes");

    session.set_autosave_interval(Duration::from_secs(60));

    assert!(session.autosave_if_due(after_two_minutes));
    session.wait_for_autosave();
    assert!(autosave_path(&file).is_file());
}

#[test]
fn req_editor_052_turning_autosave_on_starts_a_new_interval() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = session_with_saved_scene(&dir);
    let start = Instant::now();
    assert!(!session.autosave_if_due(start), "the interval starts");
    session.set_autosave(false);
    session.create_entity("Cone");

    let later = start + INTERVAL * 2;
    session.set_autosave(true);
    assert!(
        !session.autosave_if_due(later),
        "the interval of before is over, but a new one starts"
    );
    assert!(!autosave_path(&file).exists());
    assert!(session.autosave_if_due(later + INTERVAL));
    session.wait_for_autosave();
}

/// How long after the last frame the shell asked for the next one.
fn repaint_delay(harness: &Shell) -> Duration {
    let viewports = &harness.output().viewport_output;
    viewports
        .get(&egui::ViewportId::ROOT)
        .expect("the root viewport")
        .repaint_delay
}

#[test]
fn req_editor_052_the_editor_asks_for_a_frame_at_the_end_of_the_interval() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, _) = session_with_saved_scene(&dir);
    session.preferences.auto_save = false;
    let mut harness = harness_of(EditorShell::new(session));
    assert!(repaint_delay(&harness) > INTERVAL, "autosave is off");

    harness.state_mut().session.preferences.auto_save = true;
    harness.run();
    let delay = repaint_delay(&harness);
    assert!(delay <= INTERVAL, "{delay:?}");
    assert!(delay + Duration::from_secs(1) > INTERVAL, "{delay:?}");
}

#[test]
fn req_editor_052_autosave_runs_when_the_window_cannot_draw() {
    let dir = TempDir::new().expect("temp dir");
    let (session, file) = session_with_saved_scene(&dir);
    let mut shell = EditorShell::new(session);
    shell.session.create_entity("Sphere");

    // A hidden or covered window draws no frame, so it calls this instead of the frame.
    let start = Instant::now();
    shell.run_without_frame(start);
    assert!(!autosave_path(&file).exists(), "the interval starts");
    shell.run_without_frame(start + INTERVAL);
    shell.session.wait_for_autosave();
    assert!(autosave_path(&file).is_file(), "a copy after one interval");
    assert!(
        shell.session.is_active_scene_dirty(),
        "the file is not saved"
    );
}
