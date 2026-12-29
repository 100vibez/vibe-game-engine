//! A folder for the files of a test, which goes when the test ends.

use std::ops::Deref;
use std::path::{Path, PathBuf};

/// A folder of its own under the build folder of the tests, and not in the temporary folder
/// of the machine. It is removed when the value is dropped, also when the test fails; what a
/// test that was stopped leaves behind goes with `cargo clean`.
pub struct TestFolder(PathBuf);

impl TestFolder {
    /// An empty folder for `test`. The number of the process keeps two runs apart.
    pub fn new(test: &str) -> Self {
        let name = format!("vibe-input-{}-{test}", std::process::id());
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        Self(folder)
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
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
