//! Where the stand-in for a game keeps the file of its frames: under the build folder, and
//! not in the temporary folder of the machine. It goes with the folder of the test.

use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use vibe_editor::session::EditorSession;

use super::playing;
use crate::play_game::{
    editing, in_build_folder, project_folder, root_of, session_playing_with, wait_until,
};

/// The files of frames in `folder`.
fn frames_in(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).expect("the folder of the project is read");
    let paths = entries.map(|entry| entry.expect("an entry of the folder").path());
    paths
        .filter(|path| path.extension().is_some_and(|kind| kind == "rgba"))
        .collect()
}

/// The files of frames of the game of `session`, once it wrote the first, while it plays.
fn live_frames(session: &mut EditorSession) -> Vec<PathBuf> {
    let root = root_of(session);
    wait_until(session, |_, _| !frames_in(&root).is_empty());
    let frames = frames_in(&root);
    for file in &frames {
        assert!(in_build_folder(file), "{} is elsewhere", file.display());
    }
    frames
}

#[test]
fn the_frames_of_a_game_are_under_the_build_folder_and_go_after_a_stop() {
    let dir = project_folder();
    let mut session = playing(&dir, "viewport::program_for_the_viewport");
    let frames = live_frames(&mut session);
    assert!(session.stop());
    wait_until(&mut session, editing);
    drop(session);
    let folder = dir.path().to_path_buf();
    dir.close().expect("the folder of the test is removed");
    assert!(!folder.exists() && frames.iter().all(|file| !file.exists()));
}

#[test]
fn the_folder_of_a_game_that_broke_goes_with_all_that_is_in_it() {
    let dir = project_folder();
    let program = "viewport::program_that_crashes_in_the_viewport";
    let mut session = session_playing_with(&dir, Some(program));
    assert!(session.play());
    wait_until(&mut session, |s, _| s.game_in_viewport());
    session.set_game_view([64, 32], 2.0);
    wait_until(&mut session, editing);
    // The game wrote into the folder in which it ran, and that is the folder of the project.
    let root = root_of(&session);
    assert!(in_build_folder(&root), "{} is elsewhere", root.display());
    drop(session);
    let folder = dir.path().to_path_buf();
    dir.close().expect("the folder of the test is removed");
    assert!(!folder.exists());
}

#[test]
fn the_frames_of_a_game_go_when_its_test_breaks_off() {
    let seen = RefCell::new(Vec::new());
    let broke = catch_unwind(AssertUnwindSafe(|| {
        let dir = project_folder();
        let mut session = playing(&dir, "viewport::program_for_the_viewport");
        *seen.borrow_mut() = live_frames(&mut session);
        // Unwinds as a failed assertion does, without the report of one.
        resume_unwind(Box::new("the test breaks off"));
    }));
    assert!(broke.is_err());
    let frames = seen.into_inner();
    assert!(!frames.is_empty());
    for file in frames {
        let folder = file.ancestors().nth(2).expect("the folder of the test");
        assert!(!file.exists() && !folder.exists(), "{}", file.display());
    }
}
