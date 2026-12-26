//! Makes a new folder in the content of the project (REQ-EDITOR-300).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::jobs::io_reason;
use super::move_asset::names::check_name;
use super::move_asset::{taken, FileStep, InContent};
use super::{EditorSession, NoticeLevel};

/// The name that is proposed, with a number after it when it is taken.
const PROPOSED: &str = "New Folder";

impl EditorSession {
    /// A name for a new folder that nothing in `parent` has: "New Folder", "New Folder 2".
    #[must_use]
    pub fn free_folder_name(&self, parent: &Path) -> String {
        let names = (2_u32..).map(|number| format!("{PROPOSED} {number}"));
        let mut names = std::iter::once(PROPOSED.to_owned()).chain(names);
        // A folder that cannot be read is told when the new one is made.
        let is_free = |name: &String| !matches!(taken(&parent.join(name)), Ok(Some(_)));
        names.find(is_free).unwrap_or_else(|| PROPOSED.to_owned())
    }

    /// Checks whether a folder with the name `name` can be made in `parent`. Only reads.
    ///
    /// # Errors
    ///
    /// The reason why not, for the person.
    pub fn check_new_folder(&self, parent: &Path, name: &str) -> Result<(), String> {
        // First, since a name with a `/` would be a path.
        check_name(name).map_err(|error| error.to_string())?;
        let project = self.project.as_ref().ok_or("No project is open")?;
        let folder = parent.join(name);
        InContent::of(&project.paths, &folder)?;
        match taken(&folder)? {
            Some(same) => Err(exists(&same)),
            None => Ok(()),
        }
    }

    /// Makes one empty folder with the name `name` in `parent`, and gives its path. A game that
    /// plays, a save or a build is no reason to refuse: no file that they read changes.
    ///
    /// # Errors
    ///
    /// The reason why it cannot be made, for the person; nothing is written then.
    pub fn make_folder(&mut self, parent: &Path, name: &str) -> Result<PathBuf, String> {
        let folder = self.create_folder(parent, name)?;
        let made = format!("Made the folder {}", self.shown_path(&folder));
        self.notify(NoticeLevel::Info, made);
        self.note_file_step(FileStep::Folder(folder.clone()));
        Ok(folder)
    }

    /// Makes the folder and nothing else.
    pub(super) fn create_folder(&self, parent: &Path, name: &str) -> Result<PathBuf, String> {
        self.check_new_folder(parent, name)?;
        let folder = parent.join(name);
        // Fails when something has the name by now, and makes no parent.
        fs::create_dir(&folder).map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => exists(&folder),
            _ => io_reason(&error),
        })?;
        Ok(folder)
    }
}

fn exists(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    format!("{} exists already", name.to_string_lossy())
}

#[cfg(test)]
mod tests;
