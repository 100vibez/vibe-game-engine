//! The record of the program that wrote the component types, with which Play skips the run
//! that writes them when neither the program nor the file changed since (REQ-EDITOR-230,
//! ADR-0033).
//!
//! The record is a small JSON file in the project's `.vibe/` folder: the path, the size and
//! the time of the last change of the program, and the time of the last change of
//! `Components.vtypes` after the program wrote it. A new build of the program, a file of
//! types that was changed, removed or checked out, and a record that is missing or cannot be
//! read all mean that the types are written again.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The file in the project's `.vibe/` folder that names the program that last wrote the
/// component types.
pub const TYPES_RECORD_FILE: &str = "ComponentTypesProgram.json";

/// The size of a file and the time of its last change, in nanoseconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct FileStamp {
    size: u64,
    modified: u64,
}

impl FileStamp {
    /// The stamp of `file` as it is now; `None` when it does not exist or its time cannot be
    /// read.
    fn of(file: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(file).ok()?;
        let since = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(Self {
            size: metadata.len(),
            modified: u64::try_from(since.as_nanos()).ok()?,
        })
    }
}

/// The program that wrote the component types, and the file of the types as it left it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TypesRecord {
    program: PathBuf,
    program_stamp: FileStamp,
    types_stamp: FileStamp,
}

impl TypesRecord {
    /// The record of `program` and of the file of the types `types` as they are now; `None`
    /// when either cannot be read.
    pub(super) fn now(program: &Path, types: &Path) -> Option<Self> {
        Some(Self {
            program: program.to_path_buf(),
            program_stamp: FileStamp::of(program)?,
            types_stamp: FileStamp::of(types)?,
        })
    }

    /// Reads the record in `file`; `None` when there is none or it cannot be read.
    pub(super) fn read(file: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(file).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes the record into `file`, with the folders that it needs.
    pub(super) fn write(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(file, text)
    }
}

/// Whether the types in `types` are those that `program` writes: the record in `record`
/// names `program`, and neither the program nor the file of the types changed since.
pub(super) fn types_up_to_date(record: &Path, program: &Path, types: &Path) -> bool {
    let kept = TypesRecord::read(record);
    kept.is_some_and(|kept| Some(kept) == TypesRecord::now(program, types))
}

/// When `file` was last changed, if it exists.
pub(super) fn modified(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// A folder with a program, a file of types and the place of a record.
    struct Files {
        _dir: tempfile::TempDir,
        program: PathBuf,
        types: PathBuf,
        record: PathBuf,
    }

    fn files() -> Files {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let program = dir.path().join("game");
        let types = dir.path().join("Components.vtypes");
        std::fs::write(&program, b"a program").expect("program");
        std::fs::write(&types, b"{}").expect("types");
        let record = dir.path().join(".vibe").join(TYPES_RECORD_FILE);
        Files {
            _dir: dir,
            program,
            types,
            record,
        }
    }

    fn written(files: &Files) {
        let record = TypesRecord::now(&files.program, &files.types).expect("a record");
        record.write(&files.record).expect("the record is written");
    }

    /// Moves the time of the last change of `file` by a second.
    fn touch(file: &Path) {
        let at = modified(file).expect("a time") + Duration::from_secs(1);
        let handle = std::fs::File::options().write(true).open(file);
        handle
            .and_then(|h| h.set_modified(at))
            .expect("the time is set");
    }

    #[test]
    fn req_editor_230_the_types_are_up_to_date_until_something_changes() {
        let files = files();
        let up_to_date = || types_up_to_date(&files.record, &files.program, &files.types);
        assert!(!up_to_date(), "no record");
        written(&files);
        assert!(up_to_date());
        let read = TypesRecord::read(&files.record);
        assert_eq!(read, TypesRecord::now(&files.program, &files.types));
    }

    #[test]
    fn req_editor_230_a_new_program_writes_the_types_again() {
        let files = files();
        written(&files);
        touch(&files.program);
        assert!(!types_up_to_date(
            &files.record,
            &files.program,
            &files.types
        ));

        written(&files);
        std::fs::write(&files.program, b"a longer program").expect("program");
        assert!(!types_up_to_date(
            &files.record,
            &files.program,
            &files.types
        ));

        written(&files);
        let other = files.program.with_file_name("other");
        std::fs::copy(&files.program, &other).expect("a copy");
        assert!(!types_up_to_date(&files.record, &other, &files.types));
    }

    #[test]
    fn req_editor_230_a_changed_or_missing_file_of_types_is_written_again() {
        let files = files();
        written(&files);
        touch(&files.types);
        assert!(!types_up_to_date(
            &files.record,
            &files.program,
            &files.types
        ));

        written(&files);
        std::fs::remove_file(&files.types).expect("removed");
        assert!(!types_up_to_date(
            &files.record,
            &files.program,
            &files.types
        ));
    }

    #[test]
    fn req_editor_230_a_record_that_cannot_be_read_is_none() {
        let files = files();
        written(&files);
        std::fs::write(&files.record, "not json").expect("written");
        assert!(!types_up_to_date(
            &files.record,
            &files.program,
            &files.types
        ));
        assert_eq!(TypesRecord::read(&files.record), None);
    }
}
