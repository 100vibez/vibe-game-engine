//! A folder for the files of a test, which goes when the test ends.

use std::io::ErrorKind;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Counts the folders of this process, so that no two are one.
static FOLDERS: AtomicU32 = AtomicU32::new(0);

/// A folder of its own under the build folder of the tests, and not in the temporary folder
/// of the machine. It is removed when the value is dropped, also when the test fails; what a
/// test that was stopped leaves behind goes with `cargo clean`.
///
/// A folder that cannot be removed fails its test.
pub struct TestFolder(PathBuf);

impl TestFolder {
    /// A new, empty folder for `test`. A folder that is there already is never taken: the
    /// number of the process and a count name it, and the next count is tried.
    pub fn new(test: &str) -> Self {
        let build = Path::new(env!("CARGO_TARGET_TMPDIR"));
        loop {
            let count = FOLDERS.fetch_add(1, Ordering::Relaxed);
            let name = format!("vibe-input-{}-{count}-{test}", std::process::id());
            let folder = build.join(name);
            match std::fs::create_dir(&folder) {
                Ok(()) => return Self(folder),
                // What a run that was stopped left, under a number that the system gave again.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => panic!("no folder {}: {error}", folder.display()),
            }
        }
    }
}

impl Deref for TestFolder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let Err(error) = std::fs::remove_dir_all(&self.0) else {
            return;
        };
        let folder = self.0.display();
        // A second panic while a test fails would end the whole run: only say it then.
        if std::thread::panicking() {
            eprintln!("the folder {folder} of a test was not removed: {error}");
        } else {
            panic!("the folder {folder} of a test was not removed: {error}");
        }
    }
}

#[test]
fn two_folders_of_one_name_are_apart() {
    let first = TestFolder::new("one-name");
    let second = TestFolder::new("one-name");
    assert_ne!(&*first, &*second);
    std::fs::write(first.join("kept"), "kept").expect("a file");
    drop(second);
    assert!(first.join("kept").is_file());
}

#[test]
#[should_panic(expected = "was not removed")]
fn a_folder_that_cannot_be_removed_fails_its_test() {
    let folder = TestFolder::new("removed-early");
    std::fs::remove_dir(&*folder).expect("removed by hand");
}
