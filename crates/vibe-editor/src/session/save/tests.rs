//! REQ-EDITOR-285, criteria 1 and 6: a save that goes on in the background while a round of
//! autosave writes. The test holds the file of the save and the copy of the round, and
//! chooses the order in which they end.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::{FileWrite, SaveKind, SceneSave};
use crate::session::SaveOutcome;
use crate::session::{autosave_path, autosave_writing_path, AutosaveDisk, EditorSession};

/// Holds whoever waits at it until it is opened.
#[derive(Default)]
struct Gate {
    open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    fn wait(&self) {
        let open = self.open.lock().expect("gate");
        let _open = self.changed.wait_while(open, |open| !*open).expect("gate");
    }

    fn open(&self) {
        *self.open.lock().expect("gate") = true;
        self.changed.notify_all();
    }
}

impl AutosaveDisk for Gate {
    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        self.wait();
        std::fs::write(path, text)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
}

/// Starts a Save of the active scene to `file` at `now`, whose file is written only when
/// `gate` opens.
fn held_save(session: &mut EditorSession, file: &Path, gate: &Arc<Gate>, now: Instant) {
    let tab = session.active_tab_id().expect("an active scene");
    let scene = session.open_scene_by_tab(tab).expect("the scene");
    let save = SceneSave::of(scene);
    let text = scene.save_text().expect("the text of the scene");
    let gate = Arc::clone(gate);
    let write = move |to: &Path| {
        gate.wait();
        std::fs::write(to, text)
    };
    let writes = vec![FileWrite::with(file.to_path_buf(), Box::new(write))];
    let outcome = session.run_save(SaveKind::Scene(save), writes, now);
    assert_eq!(
        outcome,
        SaveOutcome::Saving,
        "the save goes on in the background"
    );
}

/// A session with autosave on, an interval of 60 seconds, and a scene saved at `start` in
/// `folder/level.vscene` with a change since. Gives the session and the file.
fn changed_scene(folder: &Path, start: Instant) -> (EditorSession, PathBuf) {
    let mut session = EditorSession::with_preferences_path(folder.join("preferences.json"));
    session.preferences.auto_save = true;
    session.preferences.auto_save_interval_secs = 60;
    session.new_scene();
    session.create_entity("Cube");
    let file = folder.join("level.vscene");
    let saved = session.save_active_scene_as(&file, start);
    assert_eq!(saved, SaveOutcome::Saved);
    session.create_entity("Cone");
    (session, file)
}

#[test]
fn req_editor_285_a_save_that_ends_during_a_round_restarts_the_interval_at_its_end() {
    let dir = tempfile::tempdir().expect("a folder");
    let start = Instant::now();
    let at = |secs| start + Duration::from_secs(secs);
    let (mut session, file) = changed_scene(dir.path(), at(0));

    // A Save asked for at 59 is held; the round of 60 starts and is held too.
    let save_disk = Arc::new(Gate::default());
    held_save(&mut session, &file, &save_disk, at(59));
    let round_disk = Arc::new(Gate::default());
    session.set_autosave_disk(Arc::clone(&round_disk) as Arc<dyn AutosaveDisk>);
    assert!(session.autosave_if_due(at(60)), "the round of 60 starts");
    session.create_entity("Sphere");

    // The Save ends, at 68, and then the round.
    save_disk.open();
    session.wait_for_saves();
    let saved = std::fs::read_to_string(&file).expect("the scene file");
    assert!(
        saved.contains("Cone") && !saved.contains("Sphere"),
        "the scene as it was asked"
    );
    let unsaved = session.unsaved_scenes();
    assert_eq!(
        unsaved.len(),
        1,
        "the change made during the save stays marked"
    );
    round_disk.open();
    session.wait_for_autosave();
    let copy = autosave_path(&file);
    assert!(
        !copy.exists(),
        "the round leaves no copy of a scene saved since it started"
    );
    assert!(!autosave_writing_path(&copy).exists(), "and no hidden file");

    // The first check after the end of the save restarts the interval, never earlier.
    assert!(!session.autosave_if_due(at(68)), "the save just ended");
    assert!(
        !session.autosave_if_due(at(119)),
        "not an interval after the save was asked"
    );
    assert!(
        !session.autosave_if_due(at(127)),
        "not an interval after the round"
    );
    assert!(
        session.autosave_if_due(at(128)),
        "an interval after the end of the save"
    );
    session.wait_for_autosave();
    let text = std::fs::read_to_string(&copy).expect("the copy");
    assert!(
        text.contains("Sphere"),
        "the next round has the change made during the save"
    );
}
