//! Import: copies files and folders from anywhere into a folder of the project's content
//! (ADR-0050). The originals stay where they are.
//!
//! A name that is taken gets a number ("crate 2.png"). A `.gltf` file that names files beside
//! it (its buffers and images) is copied with them into a folder of its own, named after the
//! model, so that the names it uses stay valid and meet no other file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{EditorSession, NoticeLevel};

/// The most numbered names tried for one file before the import of it fails.
const MAX_NUMBERED_NAMES: u32 = 1000;

impl EditorSession {
    /// Copies `sources` into `folder`, a folder of the open project's content, and adds the
    /// new files to the asset registry. Returns what was made in `folder`, in the order of
    /// `sources`; a source that could not be copied is left out and said in a notice.
    pub fn import_assets(&mut self, sources: &[PathBuf], folder: &Path) -> Vec<PathBuf> {
        let mut made = Vec::new();
        for source in sources {
            match import_one(source, folder) {
                Ok(path) => made.push(path),
                Err(e) => self.notify(
                    NoticeLevel::Error,
                    format!("Failed to import {}: {e}", source.display()),
                ),
            }
        }
        if !made.is_empty() {
            self.rescan_content();
            let what = if made.len() == 1 { "item" } else { "items" };
            let message = format!("Imported {} {what} into {}", made.len(), folder.display());
            self.notify(NoticeLevel::Info, message);
        }
        made
    }

    /// Adds the files of the content folders that the asset registry lacks.
    fn rescan_content(&mut self) {
        let (Some(project), Some(registry)) = (&self.project, &mut self.asset_registry) else {
            return;
        };
        for content_dir in &project.paths.content_dirs {
            if let Err(e) = registry.scan_directory(content_dir, true) {
                log::warn!("Failed to scan {}: {e}", content_dir.display());
            }
        }
    }
}

/// Copies `source` into `folder`. Returns the file or folder made.
fn import_one(source: &Path, folder: &Path) -> io::Result<PathBuf> {
    let name = source
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "it has no name"))?;
    if folder.starts_with(source) {
        let reason = "a folder cannot be copied into itself";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, reason));
    }
    if source.is_dir() {
        let target = free_path(&folder.join(name))?;
        copy_folder(source, &target)?;
        return Ok(target);
    }
    let companions = if is_gltf(source) {
        crate::gltf_uris::companions(source)
    } else {
        Vec::new()
    };
    let companions: Vec<PathBuf> = companions.into_iter().filter(|c| c.is_file()).collect();
    if companions.is_empty() {
        let target = free_path(&folder.join(name))?;
        fs::copy(source, &target)?;
        return Ok(target);
    }
    import_model(source, &companions, folder)
}

/// Copies a glTF file and the files it names into a new folder named after it.
fn import_model(source: &Path, companions: &[PathBuf], folder: &Path) -> io::Result<PathBuf> {
    let stem = source.file_stem().unwrap_or(source.as_os_str());
    let target = free_path(&folder.join(stem))?;
    let from = source.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(&target)?;
    for file in std::iter::once(source).chain(companions.iter().map(PathBuf::as_path)) {
        let relative = file.strip_prefix(from).unwrap_or(file);
        let destination = target.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(file, destination)?;
    }
    Ok(target)
}

/// Copies the folder `source` and everything in it to `target`, which does not exist yet.
fn copy_folder(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for child in fs::read_dir(source)? {
        let child = child?.path();
        let Some(name) = child.file_name() else {
            continue;
        };
        if child.is_dir() {
            copy_folder(&child, &target.join(name))?;
        } else {
            fs::copy(&child, target.join(name))?;
        }
    }
    Ok(())
}

/// `path` when nothing is there, or else the first of "name 2.ext", "name 3.ext"… that is
/// free.
fn free_path(path: &Path) -> io::Result<PathBuf> {
    if !path.exists() {
        return Ok(path.to_path_buf());
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let parent = path.parent().unwrap_or(Path::new(""));
    (2..MAX_NUMBERED_NAMES)
        .map(|n| parent.join(format!("{stem} {n}{extension}")))
        .find(|candidate| !candidate.exists())
        .ok_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "no free name"))
}

fn is_gltf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("gltf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_133_a_taken_name_gets_a_number() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let file = dir.path().join("crate.png");
        assert_eq!(free_path(&file).expect("free"), file);
        fs::write(&file, b"").expect("file");
        fs::write(dir.path().join("crate 2.png"), b"").expect("file");
        assert_eq!(
            free_path(&file).expect("free"),
            dir.path().join("crate 3.png")
        );
        let folder = dir.path().join("Models");
        fs::create_dir(&folder).expect("folder");
        assert_eq!(
            free_path(&folder).expect("free"),
            dir.path().join("Models 2")
        );
    }

    #[test]
    fn req_editor_133_a_folder_is_not_copied_into_itself() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let inner = dir.path().join("a/b");
        fs::create_dir_all(&inner).expect("folder");
        assert!(import_one(&dir.path().join("a"), &inner).is_err());
    }
}
