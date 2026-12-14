//! Toasts: short messages at the bottom right of the editor that say how something ended
//! (REQ-EDITOR-152 to REQ-EDITOR-154, ADR-0070). The session keeps every toast it posted,
//! for the bell of the status bar; the interface draws those that are open.
//!
//! A toast of success or of information closes by itself after [`TOAST_LIFE`]; a warning
//! or an error stays until it is closed, and is a line of the Console too.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::cargo_output::FirstError;

use super::{EditorSession, NoticeLevel};

/// How long a toast of success or of information stays open after it was posted, or after
/// the pointer left it.
pub const TOAST_LIFE: Duration = Duration::from_secs(5);

/// The most toasts that the session keeps; the oldest are forgotten first.
const MAX_TOASTS: usize = 100;

/// What a toast says about how something ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToastLevel {
    /// It went well.
    Success,
    /// Something to know, neither good nor bad: work that was cancelled.
    Info,
    /// It was done only in part, or something needs a look.
    Warning,
    /// It failed.
    Error,
}

impl ToastLevel {
    /// Whether a toast of this level stays open until it is closed.
    #[must_use]
    pub fn stays(self) -> bool {
        matches!(self, Self::Warning | Self::Error)
    }
}

/// What the line of a toast leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastLink {
    /// The Console, scrolled to the entry that starts with the text, when there is one.
    Console(Option<String>),
    /// A folder, shown in the file manager of the system.
    Folder(PathBuf),
}

impl ToastLink {
    /// The words of the link.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Console(_) => "Show in Console",
            Self::Folder(_) => "Show in folder",
        }
    }
}

/// What a toast says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    /// How it ended.
    pub level: ToastLevel,
    /// What ended, and how: "Build complete".
    pub title: String,
    /// One line more: where, how long, why.
    pub line: String,
    /// Where the user can see more.
    pub link: Option<ToastLink>,
    /// The first error of a task that failed, shown in a box (REQ-EDITOR-087).
    pub error: Option<FirstError>,
}

impl Toast {
    /// A toast of `level` with `title` and `line`, without a link.
    #[must_use]
    pub fn new(level: ToastLevel, title: impl Into<String>, line: impl Into<String>) -> Self {
        Self {
            level,
            title: title.into(),
            line: line.into(),
            link: None,
            error: None,
        }
    }

    /// The same toast with `link`.
    #[must_use]
    pub fn with_link(mut self, link: ToastLink) -> Self {
        self.link = Some(link);
        self
    }
}

/// The id of a toast that was posted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ToastId(u64);

/// A toast that the session posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedToast {
    /// Its id.
    pub id: ToastId,
    /// What it says.
    pub toast: Toast,
    /// When it was posted.
    pub posted: Instant,
    /// Whether it is shown at the bottom right.
    pub open: bool,
    /// When it closes by itself: `None` for one that stays.
    pub closes_at: Option<Instant>,
    /// Whether the user has seen it in the list of the bell, or closed it.
    pub seen: bool,
}

/// The toasts of the session and the ids given so far.
#[derive(Debug, Default)]
pub(super) struct Toasts {
    posted: Vec<PostedToast>,
    next_id: u64,
}

impl EditorSession {
    /// Posts `toast`: it opens at the bottom right and is kept for the bell. A warning or an
    /// error is also written to the Console, as its title and its line.
    pub fn post_toast(&mut self, toast: Toast) -> ToastId {
        let level = match toast.level {
            ToastLevel::Warning => Some(NoticeLevel::Warn),
            ToastLevel::Error => Some(NoticeLevel::Error),
            ToastLevel::Success | ToastLevel::Info => None,
        };
        if let Some(level) = level {
            self.notify(level, format!("{}: {}", toast.title, toast.line));
        }
        self.push_toast(toast)
    }

    /// Posts `toast` without a line in the Console: the work that it ends has written its
    /// own lines there.
    pub(super) fn push_toast(&mut self, toast: Toast) -> ToastId {
        let list = &mut self.toasts;
        list.next_id += 1;
        let id = ToastId(list.next_id);
        let posted = Instant::now();
        let closes_at = (!toast.level.stays()).then(|| posted + TOAST_LIFE);
        list.posted.push(PostedToast {
            id,
            toast,
            posted,
            open: true,
            closes_at,
            seen: false,
        });
        if list.posted.len() > MAX_TOASTS {
            list.posted.remove(0);
        }
        id
    }

    /// Every toast of the session that is kept, the oldest first.
    #[must_use]
    pub fn toasts(&self) -> &[PostedToast] {
        &self.toasts.posted
    }

    /// The toasts that are open, the oldest first.
    pub fn open_toasts(&self) -> impl Iterator<Item = &PostedToast> {
        self.toasts.posted.iter().filter(|toast| toast.open)
    }

    /// Closes the toast `id`; it stays in the list of the bell.
    pub fn close_toast(&mut self, id: ToastId) {
        if let Some(toast) = self.toast_mut(id) {
            toast.open = false;
            toast.seen = true;
        }
    }

    /// Closes the toasts whose time is over at `now`.
    pub fn expire_toasts(&mut self, now: Instant) {
        for toast in &mut self.toasts.posted {
            if toast.closes_at.is_some_and(|at| at <= now) {
                toast.open = false;
            }
        }
    }

    /// Starts the time of the toast `id` again at `now`, while the pointer is over it, so
    /// that it does not close while it is read. A toast that stays is not changed.
    pub fn keep_toast(&mut self, id: ToastId, now: Instant) {
        if let Some(toast) = self.toast_mut(id) {
            if toast.closes_at.is_some() {
                toast.closes_at = Some(now + TOAST_LIFE);
            }
        }
    }

    /// Forgets every toast: the list of the bell is empty and none is open.
    pub fn clear_toasts(&mut self) {
        self.toasts.posted.clear();
    }

    /// Marks every toast as seen, when the list of the bell is shown.
    pub fn mark_toasts_seen(&mut self) {
        for toast in &mut self.toasts.posted {
            toast.seen = true;
        }
    }

    /// The most important level of the toasts that stay and have not been seen, for the
    /// mark of the bell.
    #[must_use]
    pub fn unseen_level(&self) -> Option<ToastLevel> {
        let unseen = self.toasts.posted.iter().filter(|toast| !toast.seen);
        let levels = unseen.map(|toast| toast.toast.level);
        levels.filter(|level| level.stays()).max()
    }

    fn toast_mut(&mut self, id: ToastId) -> Option<&mut PostedToast> {
        self.toasts.posted.iter_mut().find(|toast| toast.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> EditorSession {
        let file = std::env::temp_dir().join("vibe-editor-toasts-test-preferences.json");
        EditorSession::with_preferences_path(file)
    }

    #[test]
    fn req_editor_153_success_closes_by_itself_and_an_error_stays() {
        let mut session = session();
        let done = session.post_toast(Toast::new(ToastLevel::Success, "Built", "In 0:12"));
        let failed = session.post_toast(Toast::new(ToastLevel::Error, "Failed", "No game"));
        let posted = session.toasts()[0].posted;
        session.expire_toasts(posted + Duration::from_millis(4_999));
        assert_eq!(session.open_toasts().count(), 2);
        // The pointer over the toast starts its time again.
        session.keep_toast(done, posted + Duration::from_secs(4));
        session.expire_toasts(posted + TOAST_LIFE + Duration::from_secs(1));
        assert_eq!(session.open_toasts().count(), 2);
        session.expire_toasts(posted + Duration::from_secs(60));
        let open: Vec<ToastId> = session.open_toasts().map(|toast| toast.id).collect();
        assert_eq!(open, [failed], "the error stays until it is closed");
        session.close_toast(failed);
        assert_eq!(session.open_toasts().count(), 0);
        assert_eq!(session.toasts().len(), 2, "the bell keeps both");
    }

    #[test]
    fn req_editor_153_warnings_and_errors_are_in_the_console() {
        let mut session = session();
        session.post_toast(Toast::new(ToastLevel::Success, "Built", "In 0:12"));
        session.post_toast(Toast::new(ToastLevel::Warning, "Slow", "It took long"));
        session.post_toast(Toast::new(ToastLevel::Error, "Failed", "No game"));
        let notices = session.take_notices();
        let lines: Vec<(NoticeLevel, &str)> = notices
            .iter()
            .map(|notice| (notice.level, notice.message.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (NoticeLevel::Warn, "Slow: It took long"),
                (NoticeLevel::Error, "Failed: No game")
            ]
        );
    }

    #[test]
    fn req_editor_154_the_bell_marks_what_was_not_seen() {
        let mut session = session();
        session.post_toast(Toast::new(ToastLevel::Success, "Built", ""));
        assert_eq!(session.unseen_level(), None, "success needs no mark");
        let warning = session.post_toast(Toast::new(ToastLevel::Warning, "Slow", ""));
        session.post_toast(Toast::new(ToastLevel::Error, "Failed", ""));
        assert_eq!(session.unseen_level(), Some(ToastLevel::Error));
        session.mark_toasts_seen();
        assert_eq!(session.unseen_level(), None);
        session.post_toast(Toast::new(ToastLevel::Warning, "Again", ""));
        assert_eq!(session.unseen_level(), Some(ToastLevel::Warning));
        session.close_toast(warning);
        session.clear_toasts();
        assert!(session.toasts().is_empty());
        assert_eq!(session.unseen_level(), None);
    }
}
