//! The folder of the project of a test whose game draws.

use std::path::Path;

use tempfile::TempDir;

/// A folder for the project of a test, which goes when the value is dropped.
///
/// It is under the build folder and not in the temporary folder of the machine, which can be
/// kept in memory: the stand-in for a game in the Viewport writes the file of its frames into
/// the folder of its project, megabytes at each size of the Viewport.
pub(crate) fn project_folder() -> TempDir {
    tempfile::Builder::new()
        .prefix("play-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("a folder for the project under the build folder")
}

/// Whether `path`, which is there, is under the build folder of the tests.
pub(crate) fn in_build_folder(path: &Path) -> bool {
    let build = Path::new(env!("CARGO_TARGET_TMPDIR")).canonicalize();
    matches!((path.canonicalize(), build), (Ok(path), Ok(build)) if path.starts_with(&build))
}
