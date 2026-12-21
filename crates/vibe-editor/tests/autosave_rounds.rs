//! REQ-EDITOR-285: autosave writes its copies on a thread, beside their place and then
//! renamed, and no copy outlives a save or the closing of its scene. A disk of the test
//! holds a write back, or makes the write or the rename fail.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tempfile::TempDir;
use vibe_editor::session::{
    autosave_path, autosave_writing_path, AutosaveDisk, EditorSession, NoticeLevel,
};

use crate::support::session;

mod closing;

/// The interval of the tests.
pub(crate) const INTERVAL: Duration = Duration::from_secs(60);

/// What the disk of the tests does.
#[derive(Default)]
struct DiskState {
    held: bool,
    writing: usize,
    fail_write: bool,
    fail_rename: bool,
}

/// A disk that holds each write while it is held, and fails the write or the rename when
/// told to. A write that fails leaves half of its file, as a full disk would.
#[derive(Default)]
pub(crate) struct TestDisk {
    state: Mutex<DiskState>,
    changed: Condvar,
}

impl TestDisk {
    fn state(&self) -> MutexGuard<'_, DiskState> {
        self.state.lock().expect("disk")
    }

    pub(crate) fn held() -> Arc<Self> {
        let disk = Arc::new(Self::default());
        disk.state().held = true;
        disk
    }

    pub(crate) fn failing(write: bool, rename: bool) -> Arc<Self> {
        let disk = Arc::new(Self::default());
        let mut state = disk.state();
        state.fail_write = write;
        state.fail_rename = rename;
        drop(state);
        disk
    }

    /// Lets the held writes go on.
    pub(crate) fn release(&self) {
        self.state().held = false;
        self.changed.notify_all();
    }

    /// Waits until a write reached the disk and is held there.
    pub(crate) fn wait_for_a_write(&self) {
        let state = self.state();
        let _held = self
            .changed
            .wait_while(state, |state| state.writing == 0)
            .expect("disk");
    }
}

impl AutosaveDisk for TestDisk {
    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        let mut state = self.state();
        state.writing += 1;
        self.changed.notify_all();
        let mut state = self
            .changed
            .wait_while(state, |state| state.held)
            .expect("disk");
        state.writing -= 1;
        let fail = state.fail_write;
        drop(state);
        if fail {
            std::fs::write(path, &text[..text.len() / 2])?;
            return Err(io::Error::from(io::ErrorKind::StorageFull));
        }
        std::fs::write(path, text)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.state().fail_rename {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        std::fs::rename(from, to)
    }
}

/// Turns autosave on with the interval of the tests.
pub(crate) fn autosave_on(session: &mut EditorSession) {
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 60;
}

/// A session with autosave on, without a project, and a scene with a cube saved in
/// `dir/name.vscene`, which has a change ("Cone") since. Gives the session and the file.
pub(crate) fn changed_scene(dir: &TempDir, name: &str) -> (EditorSession, PathBuf) {
    let mut session = session(dir);
    autosave_on(&mut session);
    let file = add_scene(&mut session, dir.path(), name);
    session.take_notices();
    (session, file)
}

/// Adds a scene with a cube, saved in `folder/name.vscene`, and a change ("Cone").
pub(crate) fn add_scene(session: &mut EditorSession, folder: &Path, name: &str) -> PathBuf {
    session.new_scene();
    session.create_entity("Cube");
    let file = folder.join(format!("{name}.vscene"));
    session.save_active_scene_as(&file, Instant::now());
    session.create_entity("Cone");
    file
}

/// Starts a round with `disk`, an interval after `start`. Gives when it started.
pub(crate) fn start_round(
    session: &mut EditorSession,
    disk: &Arc<TestDisk>,
    start: Instant,
) -> Instant {
    session.set_autosave_disk(Arc::clone(disk) as Arc<dyn AutosaveDisk>);
    let due = start + INTERVAL;
    assert!(session.autosave_if_due(due), "a round starts");
    due
}

/// The messages of the Console since the last call, of `level`.
pub(crate) fn messages(session: &mut EditorSession, level: NoticeLevel) -> Vec<String> {
    let notices = session.take_notices().into_iter();
    let of_level = notices.filter(|notice| notice.level == level);
    of_level.map(|notice| notice.message).collect()
}

/// Checks that no task and no toast came of autosave, and that no hidden file is left
/// beside the copy of `file`.
pub(crate) fn assert_quiet_and_clean(session: &EditorSession, file: &Path) {
    assert!(session.tasks().is_empty(), "no task");
    assert!(session.toasts().is_empty(), "no toast");
    let hidden = autosave_writing_path(&autosave_path(file));
    assert!(!hidden.exists(), "no hidden file");
}

/// The text of the file `path`.
pub(crate) fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("file")
}

#[test]
fn req_editor_285_a_held_write_holds_no_frame() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    let due = start_round(&mut session, &disk, Instant::now());
    disk.wait_for_a_write();

    // The frame call returned; another due time during the hold starts no round.
    assert!(session.autosave_writing());
    assert!(!session.autosave_if_due(due + INTERVAL * 2));
    session.update_background_work();
    assert!(session.autosave_writing());
    assert!(!autosave_path(&file).exists());

    disk.release();
    session.wait_for_autosave();
    assert!(!session.autosave_writing());
    assert!(read(&autosave_path(&file)).contains("Cone"));
    let copy = autosave_path(&file);
    let expected = format!("Autosaved a copy of Room: {}", copy.display());
    assert_eq!(messages(&mut session, NoticeLevel::Info), [expected]);
    assert_quiet_and_clean(&session, &file);
    assert!(session.is_active_scene_dirty(), "the scene keeps its mark");
}

#[test]
fn req_editor_285_an_overdue_round_starts_after_the_release_with_the_new_edit() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    let due = start_round(&mut session, &disk, Instant::now());
    disk.wait_for_a_write();
    session.create_entity("Torus");
    assert!(
        !session.autosave_if_due(due + INTERVAL),
        "one round at a time"
    );

    disk.release();
    session.wait_for_autosave();
    assert!(
        !read(&autosave_path(&file)).contains("Torus"),
        "as it was at the start"
    );
    assert!(session.autosave_if_due(due + INTERVAL), "the next round");
    session.wait_for_autosave();
    assert!(read(&autosave_path(&file)).contains("Torus"));
}

#[test]
fn req_editor_285_a_save_during_a_held_round_leaves_no_copy() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    start_round(&mut session, &disk, Instant::now());
    disk.wait_for_a_write();
    session.save_active_scene(Instant::now());
    assert!(!session.is_active_scene_dirty());

    disk.release();
    session.wait_for_autosave();
    assert!(!autosave_path(&file).exists(), "the round leaves no copy");
    assert!(messages(&mut session, NoticeLevel::Info)
        .iter()
        .all(|message| !message.starts_with("Autosaved")));
    assert_quiet_and_clean(&session, &file);

    session.create_entity("Torus");
    let later = Instant::now() + INTERVAL * 2;
    session.set_autosave_disk(TestDisk::failing(false, false));
    assert!(
        session.autosave_if_due(later),
        "a later change gets a copy again"
    );
    session.wait_for_autosave();
    assert!(read(&autosave_path(&file)).contains("Torus"));
}

/// A copy with "Cone" written by a round, then a change ("Torus") for the next one.
fn earlier_copy(session: &mut EditorSession, file: &Path, start: Instant) -> (String, Instant) {
    let due = start_round(session, &TestDisk::failing(false, false), start);
    session.wait_for_autosave();
    session.take_notices();
    session.create_entity("Torus");
    (read(&autosave_path(file)), due)
}

#[test]
fn req_editor_285_a_failed_write_or_rename_leaves_the_earlier_copy() {
    for (write, rename) in [(true, false), (false, true)] {
        let dir = TempDir::new().expect("temp dir");
        let (mut session, file) = changed_scene(&dir, "Room");
        let (before, due) = earlier_copy(&mut session, &file, Instant::now());

        start_round(&mut session, &TestDisk::failing(write, rename), due);
        session.wait_for_autosave();
        assert_eq!(read(&autosave_path(&file)), before, "byte for byte");
        let errors = messages(&mut session, NoticeLevel::Error);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("Autosave of Room failed"),
            "{errors:?}"
        );
        assert_quiet_and_clean(&session, &file);
    }
}

/// Makes the folder `folder` read-only, or writable again. Gives whether it refuses a new
/// file: tests that run with rights that no folder refuses have nothing to check.
pub(crate) fn lock_folder(folder: &Path, locked: bool) -> bool {
    let mut permissions = std::fs::metadata(folder).expect("folder").permissions();
    permissions.set_readonly(locked);
    std::fs::set_permissions(folder, permissions).expect("permissions");
    let probe = folder.join(".probe");
    let refused = std::fs::write(&probe, "").is_err();
    let _ = std::fs::remove_file(probe);
    refused
}

#[test]
fn req_editor_285_a_read_only_folder_keeps_the_copy_and_retries_after_an_interval() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let (before, due) = earlier_copy(&mut session, &file, Instant::now());
    let folder = file.parent().expect("folder").to_path_buf();
    if !lock_folder(&folder, true) {
        lock_folder(&folder, false);
        return;
    }
    session.set_autosave_disk(TestDisk::failing(false, false));
    assert!(session.autosave_if_due(due + INTERVAL));
    session.wait_for_autosave();
    let errors = messages(&mut session, NoticeLevel::Error);
    assert_eq!(errors.len(), 1, "{errors:?}");

    // Every write failed: the next round waits a whole interval.
    assert!(!session.autosave_if_due(due + INTERVAL + INTERVAL / 2));
    assert!(messages(&mut session, NoticeLevel::Error).is_empty());
    assert!(session.autosave_if_due(due + INTERVAL * 2));
    session.wait_for_autosave();
    assert_eq!(messages(&mut session, NoticeLevel::Error).len(), 1);
    lock_folder(&folder, false);
    assert_eq!(read(&autosave_path(&file)), before);
    assert_quiet_and_clean(&session, &file);
}

#[test]
fn req_editor_285_settings_changed_during_a_round_do_not_stop_it() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    let due = start_round(&mut session, &disk, Instant::now());
    disk.wait_for_a_write();
    session.set_autosave(false);
    session.set_autosave_interval(INTERVAL * 2);
    disk.release();
    session.wait_for_autosave();
    assert!(
        autosave_path(&file).is_file(),
        "the round ended as it would have"
    );

    session.create_entity("Torus");
    assert!(
        !session.autosave_if_due(due + INTERVAL * 5),
        "autosave is off"
    );
    session.set_autosave(true);
    let on = due + INTERVAL * 5;
    assert!(
        !session.autosave_if_due(on),
        "turning it on starts an interval"
    );
    assert!(
        !session.autosave_if_due(on + INTERVAL),
        "the new interval is longer"
    );
    assert!(session.autosave_if_due(on + INTERVAL * 2));
    session.wait_for_autosave();
}

#[test]
fn req_editor_285_play_started_during_a_round_lets_it_end() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    let due = start_round(&mut session, &disk, Instant::now());
    disk.wait_for_a_write();
    assert!(session.play());
    disk.release();
    session.wait_for_autosave();
    let copy = read(&autosave_path(&file));
    assert!(copy.contains("Cone"), "the scene as it was before Play");
    assert!(
        !session.autosave_if_due(due + INTERVAL * 3),
        "none in play mode"
    );
    assert!(session.stop());
}

#[test]
fn req_editor_285_an_exit_stops_the_round_and_leaves_no_hidden_file() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    start_round(&mut session, &disk, Instant::now());
    disk.wait_for_a_write();
    let releaser = Arc::clone(&disk);
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        releaser.release();
    });
    session.stop_autosave();
    release.join().expect("release");
    assert!(!session.autosave_writing());
    assert!(!autosave_path(&file).exists(), "stopped before the rename");
    assert_quiet_and_clean(&session, &file);
}

#[test]
fn req_editor_285_a_round_starts_and_ends_while_the_window_cannot_draw() {
    let dir = TempDir::new().expect("temp dir");
    let (mut session, file) = changed_scene(&dir, "Room");
    let disk = TestDisk::held();
    session.set_autosave_disk(Arc::clone(&disk) as Arc<dyn AutosaveDisk>);
    let mut shell = vibe_editor::shell::EditorShell::new(session);
    let start = Instant::now();
    shell.run_without_frame(start + INTERVAL);
    assert!(shell.session.autosave_writing(), "started without a frame");
    disk.release();
    let deadline = Instant::now() + Duration::from_secs(10);
    while shell.session.autosave_writing() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        shell.run_without_frame(start + INTERVAL);
    }
    assert!(!shell.session.autosave_writing(), "its end is noticed");
    assert!(autosave_path(&file).is_file());
}
