//! The changes of files that a move makes, one after the other, and the way back.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use vibe_assets::vmeta_path_for;

use super::follow::is_same_file;
use crate::session::jobs::io_reason;
use crate::session::saving::replace;

/// What a move does to the files: the disk, or a stand-in of a test.
pub trait MoveDisk: Send + Sync {
    /// Renames the file `from` to `to`, where no file is.
    ///
    /// # Errors
    ///
    /// When it cannot be renamed, or a file is at `to`.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Writes `bytes` as the file `path`, whole or not at all.
    ///
    /// # Errors
    ///
    /// When it cannot be written.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
}

/// The disk.
pub(in crate::session) struct Disk;

impl MoveDisk for Disk {
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if is_one_file(from, to) {
            return fs::rename(from, to);
        }
        let exists = || {
            let reason = "A file with the new name exists";
            Err(io::Error::new(io::ErrorKind::AlreadyExists, reason))
        };
        // A rename would replace a file that is there, also one that another program made a
        // moment ago. A second link to the file cannot.
        if !from.is_symlink() {
            match fs::hard_link(from, to) {
                Ok(()) => return take_first_link(from, to),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return exists(),
                // Not every disk has them, and a system can refuse one to a file of another user.
                Err(_) => {}
            }
        }
        if to.symlink_metadata().is_ok() {
            return exists();
        }
        fs::rename(from, to)
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let bytes = bytes.to_vec();
        replace(path, Box::new(move |to: &Path| fs::write(to, bytes)))
    }
}

/// Whether the two names, which differ in capital and small letters only, are one file on a disk
/// that takes them for the same.
fn is_one_file(from: &Path, to: &Path) -> bool {
    let small = |path: &Path| path.to_string_lossy().to_lowercase();
    small(from) == small(to) && is_same_file(from, to)
}

/// Removes the link `from` of a file that has the link `to` now. When that fails the file is as
/// it was.
fn take_first_link(from: &Path, to: &Path) -> io::Result<()> {
    fs::remove_file(from).inspect_err(|_| {
        if let Err(error) = fs::remove_file(to) {
            log::warn!("{} is there twice: {error}", to.display());
        }
    })
}

/// One change of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// A folder is made, for a file that comes next.
    MakeFolder(PathBuf),
    /// The file gets another path.
    Rename { from: PathBuf, to: PathBuf },
    /// The file gets another content.
    Write {
        path: PathBuf,
        before: Vec<u8>,
        after: Vec<u8>,
    },
}

impl Step {
    fn take(&self, disk: &dyn MoveDisk) -> io::Result<()> {
        match self {
            Self::MakeFolder(folder) => fs::create_dir(folder),
            Self::Rename { from, to } => disk.rename(from, to),
            Self::Write { path, after, .. } => disk.write(path, after),
        }
    }

    fn take_back(&self, disk: &dyn MoveDisk) -> io::Result<()> {
        match self {
            Self::MakeFolder(folder) => fs::remove_dir(folder),
            Self::Rename { from, to } => disk.rename(to, from),
            Self::Write { path, before, .. } => disk.write(path, before),
        }
    }

    /// The file that the step is about, as it was named before.
    fn file(&self) -> &Path {
        match self {
            Self::Rename { from, .. } => from,
            Self::MakeFolder(path) | Self::Write { path, .. } => path,
        }
    }
}

/// A move that failed after its checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveFailure {
    /// The file that could not be changed.
    pub file: PathBuf,
    /// Why.
    pub reason: String,
    /// The files that could not go back, which is empty when all are as they were.
    pub left: Vec<LeftFile>,
}

/// A file that a failed move could not put back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftFile {
    /// Where it was before the move.
    pub was: PathBuf,
    /// Where it is now: the same path when its content is what changed.
    pub is: PathBuf,
    /// Why it did not go back.
    pub reason: String,
}

impl MoveFailure {
    /// The asset of `left` and its `.vmeta`, where each is now, when the failure has parted them:
    /// one of them went back or never moved, and the other did not go back.
    pub(super) fn parted(&self, left: &LeftFile) -> Option<(PathBuf, PathBuf)> {
        if left.was == left.is {
            return None;
        }
        let now = |was: &Path| {
            let other = self.left.iter().find(|other| other.was == was);
            other.map_or_else(|| was.to_owned(), |other| other.is.clone())
        };
        let is_settings = left.was.extension().is_some_and(|ending| ending == "vmeta");
        let asset = if is_settings {
            left.was.with_extension("")
        } else {
            left.was.clone()
        };
        let settings = now(&vmeta_path_for(&asset));
        let asset = now(&asset);
        let is_parted = settings.is_file() && settings != vmeta_path_for(&asset);
        is_parted.then_some((asset, settings))
    }
}

/// Takes the steps in their order. When one fails, those before it are taken back, the last
/// one first; one that cannot go back does not stop the others.
pub(super) fn take_all(steps: &[Step], disk: &dyn MoveDisk) -> Result<(), MoveFailure> {
    for (done, step) in steps.iter().enumerate() {
        let Err(error) = step.take(disk) else {
            continue;
        };
        let back = steps[..done].iter().rev();
        let left = back.filter_map(|step| {
            let error = step.take_back(disk).err()?;
            let is = match step {
                Step::Rename { to, .. } => to,
                Step::MakeFolder(path) | Step::Write { path, .. } => path,
            };
            Some(LeftFile {
                was: step.file().to_owned(),
                is: is.clone(),
                reason: io_reason(&error),
            })
        });
        return Err(MoveFailure {
            file: step.file().to_owned(),
            reason: io_reason(&error),
            left: left.collect(),
        });
    }
    Ok(())
}
