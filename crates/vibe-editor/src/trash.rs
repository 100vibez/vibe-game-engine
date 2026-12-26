//! The trash of the system, from which the person can bring a file back (ADR-0209).
//!
//! macOS has a call for it. On Linux the editor follows the trash specification of
//! freedesktop.org. On Windows the editor has no way to it yet.

#[cfg(any(test, all(unix, not(target_os = "macos"))))]
mod freedesktop;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Whether the editor can use the trash of this system.
pub const IS_SUPPORTED: bool = cfg!(unix);

/// A file that went to the trash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trashed {
    /// Where it was.
    pub was: PathBuf,
    /// Where it is now.
    pub is: PathBuf,
    /// The file in which the trash keeps where it was, if that is a file.
    pub record: Option<PathBuf>,
}

/// Where deleted files go: the trash of the system, or a stand-in of a test.
pub trait Trash: Send + Sync {
    /// Moves the file `file` to the trash.
    ///
    /// # Errors
    ///
    /// When it cannot go there. It is where it was then.
    fn put(&self, file: &Path) -> io::Result<Trashed>;

    /// Moves a file back to where it was.
    ///
    /// # Errors
    ///
    /// When something is there now, or the file cannot be moved. It stays in the trash then.
    fn take_back(&self, trashed: &Trashed) -> io::Result<()> {
        if trashed.was.symlink_metadata().is_ok() {
            let reason = "Another file is in its place";
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, reason));
        }
        fs::rename(&trashed.is, &trashed.was)?;
        if let Some(record) = &trashed.record {
            // The trash ignores a record without a file.
            let _ = fs::remove_file(record);
        }
        Ok(())
    }
}

/// The trash of the system.
pub struct SystemTrash;

impl Trash for SystemTrash {
    fn put(&self, file: &Path) -> io::Result<Trashed> {
        put(file)
    }
}

#[cfg(target_os = "macos")]
fn put(file: &Path) -> io::Result<Trashed> {
    use objc2_foundation::{NSFileManager, NSURL};
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Its path cannot be used");
    let url = NSURL::from_file_path(file).ok_or_else(invalid)?;
    let mut now = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut now))
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))?;
    let is = now.and_then(|now| now.to_file_path());
    Ok(Trashed {
        was: file.to_owned(),
        is: is.ok_or_else(|| io::Error::other("The system does not say where the file is"))?,
        record: None,
    })
}

#[cfg(all(unix, not(target_os = "macos")))]
fn put(file: &Path) -> io::Result<Trashed> {
    freedesktop::put(file, freedesktop::home_trash().as_deref(), &local_time())
}

/// The local time as the record of a deleted file has it.
#[cfg(all(unix, not(target_os = "macos")))]
fn local_time() -> String {
    let now = jiff::ZonedDateTime::now();
    now.strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

#[cfg(not(unix))]
fn put(_: &Path) -> io::Result<Trashed> {
    let reason = "The editor cannot use the Recycle Bin yet";
    Err(io::Error::new(io::ErrorKind::Unsupported, reason))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// The real trash. The test takes its file back, so that nothing stays there.
    #[test]
    fn req_editor_302_the_trash_of_macos_takes_a_file_and_gives_it_back() {
        let dir = tempfile::TempDir::new().expect("a folder");
        let file = dir.path().join("vibe editor test ä.txt");
        fs::write(&file, "a test").expect("a file");
        let trashed = SystemTrash.put(&file).expect("in the trash");
        let is_gone = !file.exists();
        let content = fs::read(&trashed.is);
        SystemTrash.take_back(&trashed).expect("back");
        assert!(is_gone);
        assert_eq!(content.expect("the file"), b"a test");
        assert!(file.is_file() && !trashed.is.exists());
        let gone = dir.path().join("gone.txt");
        assert!(SystemTrash.put(&gone).is_err());
    }
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    /// Such as `2026-12-26T21:38:48`, as the specification has it.
    #[test]
    fn req_editor_302_the_record_has_the_time_in_the_form_of_the_specification() {
        let time = super::local_time();
        let form = time.replace(|c: char| c.is_ascii_digit(), "0");
        assert_eq!(form, "0000-00-00T00:00:00", "{time}");
    }
}
