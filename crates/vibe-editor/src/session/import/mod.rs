//! Import: copies files and folders from anywhere into a folder of the project's content
//! (ADR-0050). The originals stay where they are.
//!
//! A name that is taken gets a number ("crate 2.png"). A `.gltf` file that names files beside
//! it (its buffers and images) is copied with them into a folder of its own, named after the
//! model, so that the names it uses stay valid and meet no other file.
//!
//! The copy runs on a thread of its own as the task "Import" (REQ-EDITOR-190, ADR-0073): it
//! copies into a staging folder in the project's `.vibe` folder, and only a source copied
//! whole is moved into the folder of the import. A cancelled import, or one that the editor
//! leaves when it closes, leaves nothing in the content. A toast says how it ended.

pub(super) mod stage;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::duplicate::Duplicates;
use super::jobs::{io_reason, Job};
use super::toasts::{Toast, ToastLevel, ToastLink};
use super::{EditorSession, NoticeLevel, TaskId};

use stage::{Failure, StageResult};

/// The most numbered names tried for one file before the import of it fails.
const MAX_NUMBERED_NAMES: u32 = 1000;

/// The name of the task of an import.
const NAME: &str = "Import";

/// The folder of the project's `.vibe` folder that holds the copies of imports that run.
const STAGING_FOLDER: &str = "Importing";

/// The staging folders made by this editor so far, for a name that no other has.
static STAGINGS: AtomicU64 = AtomicU64::new(0);

/// What an import made, once it is done: for the Assets pane to read the folder again and
/// select the first file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The folder imported into.
    pub folder: PathBuf,
    /// What was made in it, in the order of the sources.
    pub made: Vec<PathBuf>,
}

/// The imports of a session.
#[derive(Default)]
pub(super) struct Imports {
    running: Vec<ImportRun>,
    /// What the imports that ended made, for the Assets pane.
    made: Vec<Imported>,
    /// The copies of assets, which use the staging folder too.
    pub(super) duplicates: Duplicates,
}

/// An import that runs.
struct ImportRun {
    job: Job<StageResult>,
    folder: PathBuf,
    staging: PathBuf,
    sources: usize,
}

impl Drop for ImportRun {
    /// An import that the editor leaves, as when it closes, stops, and its copies go.
    fn drop(&mut self) {
        self.job.stop();
        stage::remove_staging(&self.staging);
    }
}

impl EditorSession {
    /// Starts copying `sources` into `folder`, a folder of the open project's content, as
    /// the task "Import", and gives its id. Once it is done, the new files are in the asset
    /// registry, [`EditorSession::take_imported`] says what was made, and a toast says how
    /// it went; a source that could not be copied is said in the Console. Gives `None` and
    /// copies nothing when `sources` is empty or the work cannot start.
    pub fn import_assets(&mut self, sources: &[PathBuf], folder: &Path) -> Option<TaskId> {
        if sources.is_empty() {
            return None;
        }
        let staging = self.staging_folder(folder);
        let work = {
            let sources = sources.to_vec();
            let (folder, staging) = (folder.to_path_buf(), staging.clone());
            move |reporter: &_| stage::stage_all(&sources, &folder, &staging, &mut { reporter })
        };
        let started = Job::start(&mut self.task_list, (NAME, stage::COUNTING), true, work);
        match started {
            Ok(job) => {
                let task = job.task;
                self.imports.running.push(ImportRun {
                    job,
                    folder: folder.to_path_buf(),
                    staging,
                    sources: sources.len(),
                });
                Some(task)
            }
            Err(error) => {
                let message = format!("Cannot start the import: {error}");
                self.notify(NoticeLevel::Error, message);
                None
            }
        }
    }

    /// What the imports that ended since the last call made, the oldest first.
    pub fn take_imported(&mut self) -> Vec<Imported> {
        std::mem::take(&mut self.imports.made)
    }

    /// Ends the imports whose copy is done. Called by
    /// [`EditorSession::update_background_work`].
    pub(super) fn update_imports(&mut self) {
        for mut run in std::mem::take(&mut self.imports.running) {
            let cancelled = run.job.was_cancelled(&self.task_list);
            match run.job.poll(&mut self.task_list) {
                Some(result) if cancelled || result.cancelled => self.import_cancelled(&run),
                Some(result) => self.finish_import(&run, result),
                None => self.imports.running.push(run),
            }
        }
    }

    /// Whether an import runs.
    pub(super) fn importing(&self) -> bool {
        !self.imports.running.is_empty()
    }

    /// A new folder for the copies of an import into `folder`, or of a duplicate: in the project's `.vibe`
    /// folder, or without a project in a hidden folder of `folder`.
    pub(super) fn staging_folder(&self, folder: &Path) -> PathBuf {
        let number = STAGINGS.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}-{number}", std::process::id());
        match &self.project {
            Some(project) => project.paths.vibe_dir.join(STAGING_FOLDER).join(name),
            None => folder.join(format!(".{STAGING_FOLDER}")).join(name),
        }
    }

    fn import_cancelled(&mut self, run: &ImportRun) {
        let folder = self.shown_path(&run.folder);
        let message = format!("Import cancelled: nothing was copied into {folder}");
        self.notify(NoticeLevel::Info, message);
    }

    /// Moves what was copied whole into the folder of the import, and says how it went.
    fn finish_import(&mut self, run: &ImportRun, result: StageResult) {
        let mut failures = result.failures;
        let mut made = Vec::new();
        for staged in result.staged {
            match place(&staged.path, &run.folder.join(&staged.name)) {
                Ok(path) => made.push(path),
                Err(error) => failures.push(Failure {
                    source: staged.source,
                    reason: io_reason(&error),
                }),
            }
        }
        for failure in &failures {
            let source = failure.source.display();
            let message = format!("Failed to import {source}: {}", failure.reason);
            self.notify(NoticeLevel::Error, message);
        }
        let shown = self.shown_path(&run.folder);
        if !made.is_empty() {
            self.rescan_content();
            let what = if made.len() == 1 { "item" } else { "items" };
            let message = format!("Imported {} {what} into {shown}", made.len());
            self.notify(NoticeLevel::Info, message);
        }
        let ended = Ended {
            made: made.len(),
            sources: run.sources,
            failures: &failures,
            folder: &run.folder,
            shown: &shown,
        };
        // The Console has a line for each failure already.
        self.push_toast(import_toast(&ended));
        let folder = run.folder.clone();
        self.picture.collider_previews.invalidate();
        self.imports.made.push(Imported { folder, made });
    }

    /// `path` from the folder of the open project, or whole outside it.
    pub(crate) fn shown_path(&self, path: &Path) -> String {
        let root = self.project.as_ref().map(|project| project.root.as_path());
        let inside = root.and_then(|root| path.strip_prefix(root).ok());
        inside.unwrap_or(path).display().to_string()
    }

    /// Makes the asset registry hold the files that are in the content folders now.
    pub(super) fn rescan_content(&mut self) {
        let (Some(project), Some(registry)) = (&self.project, &mut self.asset_registry) else {
            return;
        };
        let paths = &project.paths;
        let problems = registry.scan_folders(&paths.project_root, &paths.content_dirs);
        self.tell_asset_problems(&problems);
        self.read_identities_again();
    }

    /// Removes the copies of imports that an editor left when it stopped without ending
    /// them, from the `.vibe` folder of the open project.
    pub(super) fn remove_left_imports(&self) {
        if let Some(project) = &self.project {
            stage::remove_staging(&project.paths.vibe_dir.join(STAGING_FOLDER));
        }
    }
}

/// How an import ended, for its toast.
struct Ended<'a> {
    made: usize,
    sources: usize,
    failures: &'a [Failure],
    folder: &'a Path,
    shown: &'a str,
}

/// The toast of an import: success with a link to the folder, a warning when some sources
/// failed, an error when all did.
fn import_toast(ended: &Ended<'_>) -> Toast {
    let first = ended.failures.first();
    let reveal = first.map(|f| format!("Failed to import {}", f.source.display()));
    let reason = first.map(|failure| {
        let name = failure.source.file_name().unwrap_or_default();
        format!("{}: {}", name.to_string_lossy(), failure.reason)
    });
    match (ended.made, reason) {
        (_, None) => {
            let what = if ended.made == 1 { "item" } else { "items" };
            let line = format!("{} {what} copied into {}", ended.made, ended.shown);
            let link = ToastLink::Folder(ended.folder.to_path_buf());
            Toast::new(ToastLevel::Success, "Import complete", line).with_link(link)
        }
        (0, Some(reason)) => Toast::new(ToastLevel::Error, "Import failed", reason)
            .with_link(ToastLink::Console(reveal)),
        (made, Some(reason)) => {
            let title = format!("Imported {made} of {} items", ended.sources);
            Toast::new(ToastLevel::Warning, title, reason).with_link(ToastLink::Console(reveal))
        }
    }
}

/// Moves `copy` to `wanted`, or to the first free name after it. Gives where it is now.
fn place(copy: &Path, wanted: &Path) -> io::Result<PathBuf> {
    let target = free_path(wanted)?;
    if fs::rename(copy, &target).is_err() {
        // The content folder is on another disk than the project: copy, then remove.
        copy_tree(copy, &target)?;
        stage::remove_staging(copy);
    }
    Ok(target)
}

/// Copies the file or folder `source` and everything in it to `target`, which does not
/// exist yet.
fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    if !source.is_dir() {
        return fs::copy(source, target).map(|_| ());
    }
    fs::create_dir_all(target)?;
    for child in fs::read_dir(source)? {
        let child = child?.path();
        if let Some(name) = child.file_name() {
            copy_tree(&child, &target.join(name))?;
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
mod tests;
