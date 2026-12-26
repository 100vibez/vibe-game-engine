//! Renames and moves an asset of the project (REQ-EDITOR-276, ADR-0142).
//!
//! Scenes name an asset by its identity, so a move changes the file and its `.vmeta` and no
//! scene. [`EditorSession::plan_move`] checks a move and says what names the asset by its path;
//! it only reads. [`EditorSession::move_asset`] carries the plan out. When a write fails, the
//! files go back. The tabs, views and lists of the editor follow a scene that moved.

mod delete;
mod files;
mod follow;
mod group;
mod models;
pub mod names;
mod plan;
mod undo;
mod users;

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use delete::DeletePlan;
pub use files::{LeftFile, MoveDisk, MoveFailure};
pub use plan::is_asset;
pub(super) use users::{each_file, each_text};
pub use users::{PathUser, UserPlace};

pub(super) use files::Disk;
use files::Step;
pub(super) use plan::{check_source, taken, InContent};
pub(super) use undo::{FileHistory, FileStep};

use super::toasts::{Toast, ToastLevel, ToastLink};
use super::{EditorSession, NoticeLevel};

/// Said of an asset that stays in its folder.
pub const DID_NOT_MOVE: &str = "did not move";
/// Said of an asset that keeps its name.
pub const WAS_NOT_RENAMED: &str = "was not renamed";

/// A move that passed its checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovePlan {
    from: PathBuf,
    to: PathBuf,
    /// What changes on the disk, in this order.
    steps: Vec<Step>,
    by_path: Vec<PathUser>,
    along: Vec<(PathBuf, PathBuf)>,
    relinked: Vec<PathBuf>,
}

impl MovePlan {
    /// What did not come about when this move is refused.
    fn refusal(&self) -> &'static str {
        if self.from.parent() == self.to.parent() {
            WAS_NOT_RENAMED
        } else {
            DID_NOT_MOVE
        }
    }

    /// The file as it is named now.
    #[must_use]
    pub fn from(&self) -> &Path {
        &self.from
    }

    /// The file as it is named after the move.
    #[must_use]
    pub fn to(&self) -> &Path {
        &self.to
    }

    /// What names the asset or a file that comes along by its path, and does not find it after the move. When there is
    /// something, the person decides whether to move.
    #[must_use]
    pub fn by_path(&self) -> &[PathUser] {
        &self.by_path
    }

    /// The files that come along with a model, since no other model uses them: each as it is
    /// named now and after the move.
    #[must_use]
    pub fn along(&self) -> &[(PathBuf, PathBuf)] {
        &self.along
    }

    /// The other models whose links change, since a picture that they name moves.
    #[must_use]
    pub fn relinked(&self) -> &[PathBuf] {
        &self.relinked
    }
}

/// Why an asset did not move.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MoveError {
    /// A check refused the move, and nothing was written. The text is for the person.
    #[error("{0}")]
    Refused(String),
    /// A file could not be changed.
    #[error("{}: {}", .0.file.display(), .0.reason)]
    Failed(MoveFailure),
}

impl EditorSession {
    /// Lets a move change the files with `disk`: for a test that makes a change fail.
    pub fn set_move_disk(&mut self, disk: Arc<dyn MoveDisk>) {
        self.disks.moves = disk;
    }

    /// Carries out `plan`: the file and what belongs to it get their new paths, and the editor
    /// follows. The checks are made again first, since files can have changed.
    ///
    /// # Errors
    ///
    /// [`MoveError::Refused`] when a check fails now or something else names the asset by its
    /// path than the plan says; nothing is written then. [`MoveError::Failed`] when a file
    /// could not be changed: the files are where they were, but for those that it lists.
    /// Either is in the Console too.
    pub fn move_asset(&mut self, plan: &MovePlan) -> Result<(), MoveError> {
        let moved = self.carry_out(plan);
        let from = self.shown_path(&plan.from);
        match &moved {
            Ok(now) => {
                self.note_move(now.clone());
                let to = self.shown_path(&plan.to);
                let mut message = format!("Moved {from} to {to}");
                let along: Vec<_> = plan.along.iter().map(|(_, to)| to).collect();
                let lists = [
                    ("With it came", along),
                    ("Links changed in", plan.relinked.iter().collect()),
                ];
                for (words, files) in lists.iter().filter(|(_, files)| !files.is_empty()) {
                    let files: Vec<_> = files.iter().map(|file| self.shown_path(file)).collect();
                    message.push_str(&format!(". {words} {}", files.join(", ")));
                }
                self.notify(NoticeLevel::Info, message);
            }
            Err(MoveError::Refused(reason)) => {
                self.tell_refused_move(&plan.from, plan.refusal(), reason);
            }
            Err(MoveError::Failed(failure)) => {
                self.tell_failed_move((&from, plan.refusal()), failure);
            }
        }
        moved.map(|_| ())
    }

    /// Says that `file` stays as it is for `reason`, in the Console and as a toast. `what` is
    /// what did not come about: [`DID_NOT_MOVE`] or [`WAS_NOT_RENAMED`].
    pub fn tell_refused_move(&mut self, file: &Path, what: &str, reason: &str) {
        let shown = self.shown_path(file);
        self.notify(NoticeLevel::Warn, format!("{shown} {what}: {reason}"));
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let title = format!("{name} {what}");
        self.push_toast(Toast::new(ToastLevel::Warning, title, reason));
    }

    /// Gives the plan as it was carried out.
    fn carry_out(&mut self, plan: &MovePlan) -> Result<MovePlan, MoveError> {
        // A copy that is still being written would come to the old name.
        self.wait_for_autosave();
        let now = self.plan_of(&plan.from, &plan.to);
        let now = now.map_err(MoveError::Refused)?;
        let shown = |plan: &MovePlan| {
            (
                plan.by_path.clone(),
                plan.along.clone(),
                plan.relinked.clone(),
            )
        };
        if shown(&now) != shown(plan) {
            let reason = "What names it or moves with it has changed. Try again";
            return Err(MoveError::Refused(reason.to_owned()));
        }
        self.take_move(&now)?;
        Ok(now)
    }

    /// Changes the files as `now` says, which was made a moment ago, and has the editor follow.
    fn take_move(&mut self, now: &MovePlan) -> Result<(), MoveError> {
        self.keep_view();
        let followers = self.followers_of(&now.from);
        let taken = files::take_all(&now.steps, self.disks.moves.as_ref());
        if let Err(failure) = taken {
            if !failure.left.is_empty() {
                self.disks.file_history = FileHistory::default();
                // No scan of the registry: it would give an asset whose `.vmeta` is elsewhere a
                // new identity.
                self.read_identities_now();
            }
            return Err(MoveError::Failed(failure));
        }
        self.read_moved_content();
        self.follow(followers, &now.to);
        Ok(())
    }

    /// Has the registry and the identities know the files as they are now, before the next
    /// frame asks for one.
    fn read_moved_content(&mut self) {
        self.rescan_content();
        self.read_identities_now();
    }

    fn tell_failed_move(&mut self, (from, what): (&str, &str), failure: &MoveFailure) {
        let file = self.shown_path(&failure.file);
        let reason = &failure.reason;
        let message = format!("{from} {what}. {file}: {reason}");
        self.notify(NoticeLevel::Error, message.clone());
        let state = if failure.left.is_empty() {
            "All files are where they were"
        } else {
            "Not all files could be put back"
        };
        let line = format!("{reason}. {state}");
        let toast = Toast::new(ToastLevel::Error, "Move failed", line);
        self.push_toast(toast.with_link(ToastLink::Console(Some(message))));
        for left in &failure.left {
            let (was, is) = (self.shown_path(&left.was), self.shown_path(&left.is));
            let reason = &left.reason;
            let mut message = if was == is {
                format!("{is} has its new content and could not be put back: {reason}")
            } else {
                format!("{was} is at {is} now and could not be put back: {reason}")
            };
            if let Some((asset, settings)) = failure.parted(left) {
                let beside = self.shown_path(&vibe_assets::vmeta_path_for(&asset));
                let (asset, settings) = (self.shown_path(&asset), self.shown_path(&settings));
                message.push_str(&format!(
                    ". The settings of {asset} with its identity are at {settings}. Rename them \
                     to {beside} before the next move, import or start of the editor: each of \
                     these gives an asset without settings a new identity, and scenes do not \
                     find it then"
                ));
            }
            self.notify(NoticeLevel::Error, message);
        }
    }
}

#[cfg(test)]
mod tests;
