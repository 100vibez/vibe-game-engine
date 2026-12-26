//! Renames and moves an asset of the project (REQ-EDITOR-276, ADR-0142).
//!
//! Scenes name an asset by its identity, so a move changes the file and its `.vmeta` and no
//! scene. [`EditorSession::plan_move`] checks a move and says what names the asset by its path;
//! it only reads. [`EditorSession::move_asset`] carries the plan out. When a write fails, the
//! files go back. The tabs, views and lists of the editor follow a scene that moved.

mod files;
mod follow;
mod group;
mod models;
pub mod names;
mod plan;
mod users;

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use files::{LeftFile, MoveDisk, MoveFailure};
pub use plan::is_asset;
pub use users::{PathUser, UserPlace};

pub(super) use files::Disk;
use files::Step;

use super::toasts::{Toast, ToastLevel, ToastLink};
use super::{EditorSession, NoticeLevel};

/// A move that passed its checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovePlan {
    from: PathBuf,
    to: PathBuf,
    /// What changes on the disk, in this order.
    steps: Vec<Step>,
    by_path: Vec<PathUser>,
}

impl MovePlan {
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

    /// What names the asset by its path, and does not find it after the move. When there is
    /// something, the person decides whether to move.
    #[must_use]
    pub fn by_path(&self) -> &[PathUser] {
        &self.by_path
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
            Ok(()) => {
                let to = self.shown_path(&plan.to);
                self.notify(NoticeLevel::Info, format!("Moved {from} to {to}"));
            }
            Err(MoveError::Refused(reason)) => {
                self.tell_refused_move(&plan.from, reason);
            }
            Err(MoveError::Failed(failure)) => self.tell_failed_move(&from, failure),
        }
        moved
    }

    /// Says that `file` did not move for `reason`, in the Console and as a toast.
    pub fn tell_refused_move(&mut self, file: &Path, reason: &str) {
        let shown = self.shown_path(file);
        self.notify(NoticeLevel::Warn, format!("{shown} did not move: {reason}"));
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let title = format!("{name} did not move");
        self.push_toast(Toast::new(ToastLevel::Warning, title, reason));
    }

    fn carry_out(&mut self, plan: &MovePlan) -> Result<(), MoveError> {
        // A copy that is still being written would come to the old name.
        self.wait_for_autosave();
        let now = self.plan_of(&plan.from, &plan.to);
        let now = now.map_err(MoveError::Refused)?;
        if now.by_path != plan.by_path {
            let reason = "The files that name it have changed. Look at the list again";
            return Err(MoveError::Refused(reason.to_owned()));
        }
        self.keep_view();
        let followers = self.followers_of(&plan.from);
        let taken = files::take_all(&now.steps, self.disks.moves.as_ref());
        if let Err(failure) = taken {
            if !failure.left.is_empty() {
                self.read_moved_content();
            }
            return Err(MoveError::Failed(failure));
        }
        self.read_moved_content();
        self.follow(followers, &plan.to);
        Ok(())
    }

    /// Has the registry and the identities know the files as they are now, before the next
    /// frame asks for one.
    fn read_moved_content(&mut self) {
        self.rescan_content();
        self.read_identities_now();
    }

    fn tell_failed_move(&mut self, from: &str, failure: &MoveFailure) {
        let file = self.shown_path(&failure.file);
        let reason = &failure.reason;
        let message = format!("{from} did not move. {file}: {reason}");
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
            let message = if was == is {
                format!("{is} has its new content and could not be put back: {reason}")
            } else {
                format!("{was} is at {is} now and could not be put back: {reason}")
            };
            self.notify(NoticeLevel::Error, message);
        }
    }
}

#[cfg(test)]
mod tests;
