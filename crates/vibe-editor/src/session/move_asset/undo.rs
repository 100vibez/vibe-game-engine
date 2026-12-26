//! Takes back what the person did to the files of the project in the Assets pane, and does it
//! again (REQ-EDITOR-304, ADR-0210).
//!
//! The steps are beside the histories of the scenes, for as long as the project is open. A step
//! is refused when it would write over a file, or when the files are not those that it left.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_assets::{vmeta_path_for, AssetGuid, VMeta};

use super::files::Step;
use super::plan::taken;
use super::{DeletePlan, MoveError, MovePlan, PathUser, UserPlace};
use crate::session::jobs::io_reason;
use crate::session::toasts::{Toast, ToastLevel, ToastLink};
use crate::session::{EditorSession, NoticeLevel};
use crate::trash::Trashed;

/// How many steps are kept.
const LIMIT: usize = 50;

/// The steps of the open project, the last one at the end.
#[derive(Default)]
pub(in crate::session) struct FileHistory {
    undo: Vec<FileStep>,
    redo: Vec<FileStep>,
}

/// Something that was done to files, with what it takes to do it back or again.
#[derive(Clone)]
pub(in crate::session) enum FileStep {
    /// A rename or a move, with the identity of the asset.
    Move {
        plan: MovePlan,
        guid: Option<AssetGuid>,
    },
    Folder(PathBuf),
    /// A copy that was made, with its identity, and its files in the trash after Undo.
    Copy {
        copy: PathBuf,
        guid: Option<AssetGuid>,
        gone: Vec<Trashed>,
    },
    Delete {
        plan: DeletePlan,
        gone: Vec<Trashed>,
    },
}

impl FileStep {
    /// What was done, such as "Rename hero.png".
    fn label(&self) -> String {
        let (what, file) = match self {
            Self::Move { plan, .. } if plan.from.parent() == plan.to.parent() => {
                ("Rename", &plan.from)
            }
            Self::Move { plan, .. } => ("Move", &plan.from),
            Self::Folder(folder) => ("New Folder", folder),
            Self::Copy { copy, .. } => ("Duplicate", copy),
            Self::Delete { plan, .. } => ("Delete", &plan.file),
        };
        format!("{what} {}", name_of(file))
    }
}

/// Why a step was not taken.
enum Refusal {
    /// It can go once the person has changed something.
    Now(String),
    /// It can never go again.
    Forever(String),
    /// Files are left where no step expects them, so all steps go.
    Lost(String),
}

/// For the checks, whose reasons are texts.
impl From<String> for Refusal {
    fn from(reason: String) -> Self {
        Self::Now(reason)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Undo,
    Redo,
}

impl EditorSession {
    /// What [`Self::undo_file_step`] would take back, such as "Rename hero.png".
    #[must_use]
    pub fn file_step_to_undo(&self) -> Option<String> {
        self.disks.file_history.undo.last().map(FileStep::label)
    }

    /// What [`Self::redo_file_step`] would do again.
    #[must_use]
    pub fn file_step_to_redo(&self) -> Option<String> {
        self.disks.file_history.redo.last().map(FileStep::label)
    }

    /// Takes back the last thing that was done to files in the Assets pane. Returns whether it
    /// did. A step that is refused writes nothing; a toast and the Console say why.
    pub fn undo_file_step(&mut self) -> bool {
        self.take_file_step(Way::Undo)
    }

    /// Does again what [`Self::undo_file_step`] took back, as that does it.
    pub fn redo_file_step(&mut self) -> bool {
        self.take_file_step(Way::Redo)
    }

    /// Notes what was done, so that it can be taken back. What was undone before cannot be done
    /// again then.
    pub(in crate::session) fn note_file_step(&mut self, step: FileStep) {
        self.disks.file_history.redo.clear();
        let undo = &mut self.disks.file_history.undo;
        undo.push(step);
        if undo.len() > LIMIT {
            undo.remove(0);
        }
    }

    pub(super) fn note_move(&mut self, plan: MovePlan) {
        let guid = guid_of(&plan.to);
        self.note_file_step(FileStep::Move { plan, guid });
    }

    /// Notes that `copy` was made by Duplicate.
    pub(in crate::session) fn note_copy(&mut self, copy: &Path) {
        self.note_file_step(FileStep::Copy {
            copy: copy.to_owned(),
            guid: guid_of(copy),
            gone: Vec::new(),
        });
    }

    fn take_file_step(&mut self, way: Way) -> bool {
        let steps = match way {
            Way::Undo => &mut self.disks.file_history.undo,
            Way::Redo => &mut self.disks.file_history.redo,
        };
        let Some(mut step) = steps.pop() else {
            return false;
        };
        let label = step.label();
        // A copy that is still being written would come to an old name.
        self.wait_for_autosave();
        let taken = match &mut step {
            FileStep::Move { plan, guid } => self.step_move(plan, *guid, way),
            FileStep::Folder(folder) => self.step_folder(folder, way),
            FileStep::Copy { copy, guid, gone } => self.step_copy(copy, *guid, gone, way),
            FileStep::Delete { plan, gone } => self.step_delete(plan, gone, way),
        };
        let history = &mut self.disks.file_history;
        let (same, other) = match way {
            Way::Undo => (&mut history.undo, &mut history.redo),
            Way::Redo => (&mut history.redo, &mut history.undo),
        };
        let reason = match taken {
            Ok(()) => {
                other.push(step);
                let done = if way == Way::Undo {
                    "Undid"
                } else {
                    "Did again"
                };
                self.notify(NoticeLevel::Info, format!("{done}: {label}"));
                return true;
            }
            Err(Refusal::Now(reason)) => {
                same.push(step);
                reason
            }
            Err(Refusal::Forever(reason)) => reason,
            Err(Refusal::Lost(reason)) => {
                *history = FileHistory::default();
                reason
            }
        };
        self.tell_no_file_step(&label, &reason, way);
        false
    }

    fn tell_no_file_step(&mut self, label: &str, reason: &str, way: Way) {
        let title = match way {
            Way::Undo => format!("{label} was not undone"),
            Way::Redo => format!("{label} was not done again"),
        };
        let message = format!("{title}: {reason}");
        self.notify(NoticeLevel::Warn, message.clone());
        let toast = Toast::new(ToastLevel::Warning, title, reason);
        self.push_toast(toast.with_link(ToastLink::Console(Some(message))));
    }

    /// Moves the asset of `plan` back or again, with exactly the files that came along.
    fn step_move(
        &mut self,
        plan: &mut MovePlan,
        guid: Option<AssetGuid>,
        way: Way,
    ) -> Result<(), Refusal> {
        let (from, to) = match way {
            Way::Undo => (&plan.to, &plan.from),
            Way::Redo => (&plan.from, &plan.to),
        };
        let along = plan.along.iter().map(|(old, new)| match way {
            Way::Undo => new.clone(),
            Way::Redo => old.clone(),
        });
        let along: Vec<_> = along.collect();
        for file in std::iter::once(from).chain(&along) {
            self.check_there(file)?;
        }
        self.check_identity(from, guid)?;
        let mut now = self.plan_with(from, to, Some(&along))?;
        // The person agreed to these when the asset moved. The others lose it by this step.
        let accepted: &[PathUser] = match way {
            Way::Undo => &[],
            Way::Redo => &plan.by_path,
        };
        let is_new = |user: &&PathUser| !accepted.contains(user);
        if let Some(user) = known_users(&now.by_path).find(is_new) {
            let shown = self.shown_path(&user.file);
            return Err(Refusal::Now(format!("{shown} names it by its path now")));
        }
        if way == Way::Undo {
            restore_texts(&mut now, plan);
        }
        self.take_move(&now).map_err(|error| match error {
            MoveError::Failed(failure) if !failure.left.is_empty() => {
                let from = self.shown_path(&now.from);
                self.tell_failed_move((&from, now.refusal()), &failure);
                Refusal::Lost("Not all files could be put back".to_owned())
            }
            error => Refusal::Now(error.to_string()),
        })?;
        match way {
            Way::Undo => remove_made_folders(&plan.steps),
            Way::Redo => plan.steps = now.steps,
        }
        Ok(())
    }

    fn step_folder(&mut self, folder: &Path, way: Way) -> Result<(), Refusal> {
        if way == Way::Undo {
            return fs::remove_dir(folder).map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => Refusal::Forever("The folder is gone".to_owned()),
                io::ErrorKind::DirectoryNotEmpty => {
                    Refusal::Now("The folder is not empty".to_owned())
                }
                _ => Refusal::Now(io_reason(&error)),
            });
        }
        let parent = folder.parent().unwrap_or(folder);
        self.create_folder(parent, &name_of(folder))?;
        Ok(())
    }

    /// A copy goes to the trash and comes back from it, so that it keeps its identity.
    fn step_copy(
        &mut self,
        copy: &Path,
        guid: Option<AssetGuid>,
        gone: &mut Vec<Trashed>,
        way: Way,
    ) -> Result<(), Refusal> {
        if way == Way::Redo {
            return self.bring_back(gone);
        }
        self.check_there(copy)?;
        self.check_identity(copy, guid)?;
        let plan = self.plan_delete(copy)?;
        if let Some(user) = known_users(plan.users()).next() {
            let shown = self.shown_path(&user.file);
            return Err(Refusal::Now(format!("{shown} uses it now")));
        }
        // The files of a model are those of the original too, and it may be gone since.
        let own = DeletePlan {
            along: Vec::new(),
            ..plan
        };
        *gone = self.put_in_trash(&own.files())?;
        self.forget_deleted(copy);
        Ok(())
    }

    fn step_delete(
        &mut self,
        plan: &DeletePlan,
        gone: &mut Vec<Trashed>,
        way: Way,
    ) -> Result<(), Refusal> {
        if way == Way::Undo {
            return self.bring_back(gone);
        }
        self.check_there(&plan.file)?;
        if self.plan_delete(&plan.file)? != *plan {
            return Err(Refusal::Now("What uses it has changed".to_owned()));
        }
        *gone = self.put_in_trash(&plan.files())?;
        self.forget_deleted(&plan.file);
        Ok(())
    }

    /// Takes the files `gone` out of the trash: all of them, or none.
    fn bring_back(&mut self, gone: &mut [Trashed]) -> Result<(), Refusal> {
        self.can_move_assets()?;
        gone.iter().try_for_each(|one| self.check_way_back(one))?;
        let trash = Arc::clone(&self.disks.trash);
        for at in (0..gone.len()).rev() {
            let Err(error) = trash.take_back(&gone[at]) else {
                continue;
            };
            let shown = self.shown_path(&gone[at].was);
            let reason = format!("{shown}: {}", io_reason(&error));
            // Those that came back go again, and are at another place in the trash then.
            return Err(match self.put_again(&mut gone[at + 1..]) {
                Ok(()) => Refusal::Now(reason),
                Err(file) => Refusal::Lost(format!("{reason}. {file} is back without it")),
            });
        }
        self.read_moved_content();
        self.picture.collider_previews.invalidate();
        Ok(())
    }

    /// Checks that `trashed` can come back: it is in the trash, and nothing is in its place.
    fn check_way_back(&self, trashed: &Trashed) -> Result<(), Refusal> {
        let shown = self.shown_path(&trashed.was);
        // Any other error can pass, such as a trash that may not be read now.
        let found = trashed.is.symlink_metadata();
        if found.is_err_and(|error| error.kind() == io::ErrorKind::NotFound) {
            let reason = format!("{shown} is not in the trash any more");
            return Err(Refusal::Forever(reason));
        }
        if !trashed.was.parent().is_some_and(Path::is_dir) {
            return Err(Refusal::Now(format!("The folder of {shown} is gone")));
        }
        if let Some(other) = taken(&trashed.was)? {
            let other = self.shown_path(&other);
            return Err(Refusal::Now(format!("{other} is in its place")));
        }
        Ok(())
    }

    /// Puts files that came back in the trash again. Gives the name of the one that cannot go.
    fn put_again(&self, back: &mut [Trashed]) -> Result<(), String> {
        for file in back {
            let put = self.disks.trash.put(&file.was);
            *file = put.map_err(|_| self.shown_path(&file.was))?;
        }
        Ok(())
    }

    fn check_there(&self, file: &Path) -> Result<(), Refusal> {
        if file.is_file() {
            return Ok(());
        }
        Err(Refusal::Now(format!("{} is gone", self.shown_path(file))))
    }

    /// Checks that `file` is the asset that the step left there.
    fn check_identity(&self, file: &Path, guid: Option<AssetGuid>) -> Result<(), Refusal> {
        if guid_of(file) == guid {
            return Ok(());
        }
        let shown = self.shown_path(file);
        Err(Refusal::Now(format!("{shown} is another asset now")))
    }
}

/// The users that name the asset for certain. A file that cannot be read may name anything, and
/// did so when the person agreed.
fn known_users(users: &[PathUser]) -> impl Iterator<Item = &PathUser> {
    let is_known = |user: &&PathUser| !matches!(user.place, UserPlace::Unreadable(_));
    users.iter().filter(is_known)
}

/// Has `back`, a move back, write the texts of before the move `there`, where a file still has
/// the text that the move gave it. A link that still leads to its file would keep its new form.
fn restore_texts(back: &mut MovePlan, there: &MovePlan) {
    let moved = std::iter::once((&there.from, &there.to));
    let moved: Vec<_> = moved
        .chain(there.along.iter().map(|(a, b)| (a, b)))
        .collect();
    for step in &there.steps {
        let Step::Write {
            path,
            before: was,
            after: is,
        } = step
        else {
            continue;
        };
        if fs::read(path).ok().as_ref() != Some(is) {
            continue;
        }
        let old = moved.iter().find(|(_, new)| *new == path);
        let place = old.map_or(path, |(old, _)| *old);
        let writes_it = |step: &Step| matches!(step, Step::Write { path, .. } if path == place);
        back.steps.retain(|step| !writes_it(step));
        back.steps.push(Step::Write {
            path: place.clone(),
            before: is.clone(),
            after: was.clone(),
        });
    }
}

/// Removes the folders that a move made, if nothing is in them.
fn remove_made_folders(steps: &[Step]) {
    for step in steps.iter().rev() {
        if let Step::MakeFolder(folder) = step {
            // One with other files in it stays.
            let _ = fs::remove_dir(folder);
        }
    }
}

fn guid_of(file: &Path) -> Option<AssetGuid> {
    let metadata = VMeta::load(vmeta_path_for(file)).ok()?;
    Some(metadata.guid)
}

fn name_of(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
