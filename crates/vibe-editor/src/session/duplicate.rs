//! Makes a copy of an asset beside it, as a new asset (REQ-EDITOR-301).
//!
//! The copy gets a `.vmeta` with a new GUID and otherwise the text of the original's. A model
//! shares its buffers and pictures with its copy, whose links are true as they stand, since it
//! is in the same folder. No file that was there changes.
//!
//! The file is copied on a thread, as the task "Duplicate", into the staging folder of an
//! import. Only a whole copy comes into the content, after its `.vmeta`: a scan between the two
//! would otherwise give it another identity.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use vibe_assets::{vmeta_path_for, AssetType, VMeta};

use super::import::stage::{remove_staging, stage_file, StageResult};
use super::jobs::{io_reason, Job};
use super::move_asset::{check_source, taken, InContent, MoveDisk};
use super::saving::{replace, replace_text};
use super::toasts::{Toast, ToastLevel, ToastLink};
use super::{autosave_path, EditorSession, NoticeLevel, TaskId};
use crate::asset_names::with_texts;
use crate::scene::is_scene_file;

/// The name of the task.
const NAME: &str = "Duplicate";

/// The copies of a session.
#[derive(Default)]
pub(super) struct Duplicates {
    running: Vec<Duplicate>,
    /// The copies that are made, for the Assets pane.
    made: Vec<PathBuf>,
}

impl Duplicates {
    /// Leaves the copies that run, as when another project opens. Nothing of them stays.
    pub(super) fn leave(&mut self) {
        self.running.clear();
        self.made.clear();
    }
}

/// A copy that is being made.
struct Duplicate {
    job: Job<StageResult>,
    file: PathBuf,
    /// The text of the `.vmeta` of the copy.
    settings: String,
    staging: PathBuf,
}

impl Drop for Duplicate {
    fn drop(&mut self) {
        self.job.stop();
        remove_staging(&self.staging);
    }
}

impl EditorSession {
    /// Starts to copy `file`, an asset of the open project, beside it, and gives the id of the
    /// task. Once it is done, [`EditorSession::take_duplicated`] says where the copy is. When
    /// the copy cannot be made, a toast and the Console say why, and nothing is written.
    pub fn duplicate_asset(&mut self, file: &Path) -> Option<TaskId> {
        match self.start_duplicate(file) {
            Ok(task) => Some(task),
            Err(reason) => {
                self.tell_no_duplicate(file, &reason);
                None
            }
        }
    }

    /// The copies that were made since the last call, the oldest first.
    pub fn take_duplicated(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.imports.duplicates.made)
    }

    /// Whether a copy is being made.
    pub(super) fn duplicating(&self) -> bool {
        !self.imports.duplicates.running.is_empty()
    }

    fn start_duplicate(&mut self, file: &Path) -> Result<TaskId, String> {
        if self.opening.is_some() {
            return Err("Wait until the project is open".to_owned());
        }
        let project = self.project.as_ref().ok_or("No project is open")?;
        check_source(file)?;
        InContent::of(&project.paths, file)?;
        let settings = settings_of_copy(file)?;
        let staging = self.staging_folder(file);
        let work = {
            let (file, staging) = (file.to_owned(), staging.clone());
            move |reporter: &_| stage_file(&file, &staging, &mut { reporter })
        };
        let job = Job::start(&mut self.task_list, (NAME, "Copying the file"), true, work);
        let job = job.map_err(|error| io_reason(&error))?;
        let task = job.task;
        self.imports.duplicates.running.push(Duplicate {
            job,
            file: file.to_owned(),
            settings,
            staging,
        });
        self.tell_unsaved_scene(file);
        Ok(task)
    }

    /// Says that the changes of a scene that are not saved are not in its copy.
    fn tell_unsaved_scene(&mut self, file: &Path) {
        let is_it = |path: &Path| path == file;
        let is_unsaved =
            (self.scenes.iter()).any(|scene| scene.is_dirty() && scene.path().is_some_and(is_it));
        if is_unsaved {
            let shown = self.shown_path(file);
            let message = format!("{shown} is copied as it was last saved, without its changes");
            self.notify(NoticeLevel::Warn, message);
        }
    }

    /// Ends the copies that are whole. Called by [`EditorSession::update_background_work`].
    pub(super) fn update_duplicates(&mut self) {
        for mut run in std::mem::take(&mut self.imports.duplicates.running) {
            let is_cancelled = run.job.was_cancelled(&self.task_list);
            match run.job.poll(&mut self.task_list) {
                Some(result) if is_cancelled || result.cancelled => {
                    let shown = self.shown_path(&run.file);
                    let message = format!("Cancelled: {shown} was not duplicated");
                    self.notify(NoticeLevel::Info, message);
                }
                Some(result) => self.finish_duplicate(&run, &result),
                None => self.imports.duplicates.running.push(run),
            }
        }
    }

    fn finish_duplicate(&mut self, run: &Duplicate, result: &StageResult) {
        let placed = match (result.staged.first(), result.failures.first()) {
            (Some(staged), _) => self.place_duplicate(run, &staged.path),
            (None, Some(failure)) => Err(failure.reason.clone()),
            (None, None) => Err("The copy was not made".to_owned()),
        };
        match placed {
            Ok(copy) => {
                self.rescan_content();
                self.read_identities_now();
                self.picture.collider_previews.invalidate();
                let (from, to) = (self.shown_path(&run.file), self.shown_path(&copy));
                self.notify(NoticeLevel::Info, format!("Duplicated {from} as {to}"));
                self.note_copy(&copy);
                self.imports.duplicates.made.push(copy);
            }
            Err(reason) => self.tell_no_duplicate(&run.file, &reason),
        }
    }

    /// Brings the whole copy `staged` into the content, after its settings.
    fn place_duplicate(&self, run: &Duplicate, staged: &Path) -> Result<PathBuf, String> {
        let copy = free_name(&run.file)?;
        let settings = vmeta_path_for(&copy);
        let staged_settings = vmeta_path_for(staged);
        let disk = self.disks.moves.as_ref();
        replace_text(&staged_settings, run.settings.clone()).map_err(|error| io_reason(&error))?;
        put(disk, &staged_settings, &settings).map_err(|error| io_reason(&error))?;
        put(disk, staged, &copy).map_err(|error| {
            let reason = io_reason(&error);
            match fs::remove_file(&settings) {
                Ok(()) => reason,
                Err(_) => format!("{reason}. {} is left, delete it", settings.display()),
            }
        })?;
        Ok(copy)
    }

    fn tell_no_duplicate(&mut self, file: &Path, reason: &str) {
        let shown = self.shown_path(file);
        let message = format!("{shown} was not duplicated: {reason}");
        self.notify(NoticeLevel::Error, message.clone());
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let title = format!("{name} was not duplicated");
        let toast = Toast::new(ToastLevel::Error, title, reason);
        self.push_toast(toast.with_link(ToastLink::Console(Some(message))));
    }
}

/// Renames `from`, a file of the staging folder, to `to`, where nothing is. When the content is
/// on another disk than the project, the file is copied there, whole or not at all.
fn put(disk: &dyn MoveDisk, from: &Path, to: &Path) -> io::Result<()> {
    match disk.rename(from, to) {
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            let from = from.to_owned();
            let copy = move |to: &Path| fs::copy(from, to).map(|_| ());
            replace(to, Box::new(copy))
        }
        done => done,
    }
}

/// The text of the `.vmeta` for a copy of `file`: that of the file's with a new GUID, or a new
/// one with the defaults when the file has none.
fn settings_of_copy(file: &Path) -> Result<String, String> {
    let beside = vmeta_path_for(file);
    let ending = file.extension().and_then(|ending| ending.to_str());
    let kind = ending.map_or(AssetType::Unknown, AssetType::from_extension);
    let new = VMeta::generate_from_asset_type(kind);
    if beside.symlink_metadata().is_err() {
        return new.to_json().map_err(|error| error.to_string());
    }
    let text = fs::read_to_string(&beside).map_err(|error| io_reason(&error))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("Its settings: {error}"))?;
    let old = json.get("guid").and_then(serde_json::Value::as_str);
    let change = old.map(|old| (old.to_owned(), new.guid.to_string()));
    let changes: BTreeMap<_, _> = change
        .into_iter()
        .map(|change| (vec!["guid".to_owned()], change))
        .collect();
    let changed = with_texts(&text, &changes).filter(|_| !changes.is_empty());
    changed.ok_or_else(|| "The identity in its .vmeta cannot be changed".to_owned())
}

/// The first free name after that of `file`: "rock 2.png" after "rock.png", and "rock 3.png"
/// after "rock 2.png".
fn free_name(file: &Path) -> Result<PathBuf, String> {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let ending = file.extension().unwrap_or_default().to_string_lossy();
    let (base, number) = numbered(&stem);
    for number in number.saturating_add(1)..u32::MAX {
        let copy = file.with_file_name(format!("{base} {number}.{ending}"));
        if is_free(&copy)? {
            return Ok(copy);
        }
    }
    Err("No name is free".to_owned())
}

/// The name before the number at the end of `stem`, and the number: 1 when there is none.
fn numbered(stem: &str) -> (&str, u32) {
    let split = stem.rsplit_once(' ').and_then(|(base, number)| {
        let value: u32 = number.parse().ok()?;
        // "007" and "+7" are no numbers that the editor gives.
        (!base.is_empty() && value.to_string() == number).then_some((base, value))
    });
    split.unwrap_or((stem, 1))
}

/// Whether nothing has the name of `copy`, or that of a file which would belong to it: its
/// settings, or the recovery copy of a scene.
fn is_free(copy: &Path) -> Result<bool, String> {
    let recovery = is_scene_file(copy).then(|| autosave_path(copy));
    let mut names = [copy.to_owned(), vmeta_path_for(copy)]
        .into_iter()
        .chain(recovery);
    let used = names.find_map(|name| taken(&name).transpose());
    Ok(used.transpose()?.is_none())
}

#[cfg(test)]
mod tests;
