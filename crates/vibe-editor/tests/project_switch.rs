//! REQ-EDITOR-192: while another project opens in the background in place of the open
//! scenes, the scenes are read-only, so that no change is made that the opening would throw
//! away; a cancel leaves them as they were, and editable.
//!
//! A project opens in the background when it takes longer than half a second to read. The
//! tests make it so with a named pipe in place of the `.vmeta` file of an asset: the scan of
//! the content waits on it until the test writes to it.

#![cfg(unix)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::kittest::{NodeT, Queryable};
use tempfile::TempDir;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::EditorShell;

use crate::support::{harness_of, project, session};

/// A named pipe that the scan of a project waits on, released when it is dropped.
struct Stall(PathBuf);

impl Stall {
    /// Makes the content of the project in `root` wait to be scanned.
    fn project(root: &Path) -> Self {
        let content = root.join("Content");
        std::fs::write(content.join("stuck.png"), b"png").expect("asset");
        let pipe = content.join("stuck.png.vmeta");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "the pipe is made");
        Self(pipe)
    }
}

impl Drop for Stall {
    /// Lets the scan go on: it reads a line that is no `.vmeta` and moves past the asset.
    fn drop(&mut self) {
        let pipe = std::fs::OpenOptions::new().write(true).open(&self.0);
        if let Ok(mut pipe) = pipe {
            let _ = pipe.write_all(b"not a vmeta");
        }
    }
}

/// A session with the project Alpha open and a scene with a cube that has not been saved,
/// and the folder of the project Beta, whose scan waits on a pipe.
fn alpha_with_changes(dir: &TempDir) -> (EditorSession, PathBuf, Stall) {
    let alpha = project(dir, "alpha", "Alpha");
    let beta = project(dir, "beta", "Beta");
    let stall = Stall::project(&beta);
    let mut session = session(dir);
    session.switch_project(&alpha).expect("Alpha opens");
    assert!(session.create_entity("Cube"));
    session.take_notices();
    (session, beta, stall)
}

fn entity_names(session: &EditorSession) -> Vec<String> {
    let document = session.active_document().expect("a scene");
    document.entities.iter().map(|e| e.name.clone()).collect()
}

fn project_name(session: &EditorSession) -> Option<String> {
    session.project.as_ref().map(|p| p.name().to_owned())
}

/// Runs the work in the background until the opening has ended.
fn finish_opening(session: &mut EditorSession) {
    let start = Instant::now();
    while session.opening_project() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the opening ends"
        );
        std::thread::sleep(Duration::from_millis(5));
        session.update_background_work();
    }
}

#[test]
fn req_editor_192_scenes_are_read_only_while_another_project_opens_and_after_a_cancel_not() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, beta, stall) = alpha_with_changes(&dir);
    let before = entity_names(&session);

    session
        .switch_project(&beta)
        .expect("Beta opens in the background");
    assert!(session.switching_project());
    assert!(!session.scenes_editable());
    assert!(!session.create_entity("Lamp"), "the edit is refused");
    assert!(!session.undo(), "undo is refused too");
    assert_eq!(entity_names(&session), before, "nothing is lost");
    let notices = session.take_notices();
    let said = notices
        .iter()
        .any(|n| n.message.contains("while another project opens"));
    assert!(said, "the Console says why");
    let tasks = session.tasks();
    let task = tasks
        .iter()
        .find(|t| t.name == "Open Project")
        .expect("task");
    assert!(
        task.stage.contains("the scenes are read-only"),
        "{}",
        task.stage
    );

    assert!(session.cancel(task.id));
    drop(stall);
    finish_opening(&mut session);

    assert_eq!(project_name(&session).as_deref(), Some("Alpha"));
    assert!(
        session.is_active_scene_dirty(),
        "the changes are still there"
    );
    assert!(session.scenes_editable());
    assert!(session.create_entity("Lamp"), "the scene is editable again");
    assert_eq!(
        entity_names(&session).last().map(String::as_str),
        Some("Lamp")
    );
}

#[test]
fn req_editor_192_a_switch_that_ends_replaces_the_scenes_it_kept_unchanged() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, beta, stall) = alpha_with_changes(&dir);
    session
        .switch_project(&beta)
        .expect("Beta opens in the background");
    assert!(!session.create_entity("Lamp"));
    drop(stall);
    finish_opening(&mut session);

    assert_eq!(project_name(&session).as_deref(), Some("Beta"));
    assert!(session.scenes_editable());
}

#[test]
fn req_editor_192_the_shell_disables_the_scenes_while_another_project_opens() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, beta, stall) = alpha_with_changes(&dir);
    session
        .switch_project(&beta)
        .expect("Beta opens in the background");
    let mut harness = harness_of(EditorShell::new(session));
    // Bound after the harness, so that a failing assertion releases the scan before the
    // session, which waits for it, is dropped.
    let stall = stall;

    let row = harness.get_by_label("Cube");
    assert!(
        row.accesskit_node().is_disabled(),
        "the Hierarchy is disabled"
    );
    let faded = harness
        .query_all_by_label_contains("Untitled Scene")
        .any(|tab| tab.accesskit_node().is_disabled());
    assert!(faded, "the scene tab is faded");
    let move_tool = harness.query_all_by_label_contains("Move").next();
    let move_tool = move_tool.expect("the Move tool");
    assert!(
        move_tool.accesskit_node().is_disabled(),
        "the tools are disabled"
    );
    let said = harness
        .query_all_by_label_contains("the scenes are read-only")
        .count();
    assert!(said > 0, "the status bar says why");

    let id = harness.state().session.tasks()[0].id;
    harness.state_mut().session.cancel(id);
    drop(stall);
    finish_opening(&mut harness.state_mut().session);
    harness.run_steps(4);
    harness.run();
    assert!(!harness.get_by_label("Cube").accesskit_node().is_disabled());
}
