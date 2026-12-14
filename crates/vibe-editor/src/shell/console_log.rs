//! The lines of the Console pane and which of them are shown. No interface code: the pane
//! that draws them is `console.rs`.

use std::collections::VecDeque;

use crate::session::{Notice, NoticeLevel};

/// The levels of the Console's lines, in the order of its filter buttons.
pub const CONSOLE_LEVELS: [NoticeLevel; 3] =
    [NoticeLevel::Info, NoticeLevel::Warn, NoticeLevel::Error];

/// The messages kept by the Console, with its level filters and its search text.
///
/// It keeps at most [`ConsoleLog::MAX_LINES`] lines; a new line over the limit drops the
/// oldest. Filters and search choose which lines are shown; they never remove one.
#[derive(Debug, Clone)]
pub struct ConsoleLog {
    lines: VecDeque<Notice>,
    /// Whether each level of [`CONSOLE_LEVELS`] is shown, in the same order.
    shown: [bool; 3],
    search: String,
    /// The message of the line to scroll to in the next frame.
    reveal: Option<String>,
    /// The message of the line that is marked, after it was revealed.
    marked: Option<String>,
}

impl Default for ConsoleLog {
    fn default() -> Self {
        Self {
            lines: VecDeque::new(),
            shown: [true; 3],
            search: String::new(),
            reveal: None,
            marked: None,
        }
    }
}

impl ConsoleLog {
    /// The most lines the Console keeps.
    pub const MAX_LINES: usize = 1000;

    /// Adds `notices` after the kept lines, dropping the oldest lines over the limit.
    pub fn extend(&mut self, notices: impl IntoIterator<Item = Notice>) {
        self.lines.extend(notices);
        let excess = self.lines.len().saturating_sub(Self::MAX_LINES);
        self.lines.drain(..excess);
    }

    /// Removes every kept line. The filters and the search text stay.
    pub fn clear(&mut self) {
        self.lines.clear();
        self.marked = None;
    }

    /// Scrolls the Console, in its next frame, to the newest line with the message
    /// `message`, and marks that line, as Show in Console does for the first error of a
    /// task (REQ-EDITOR-087).
    pub fn reveal(&mut self, message: String) {
        self.reveal = Some(message.clone());
        self.marked = Some(message);
    }

    /// The message to scroll to in this frame, once.
    pub(super) fn take_reveal(&mut self) -> Option<String> {
        self.reveal.take()
    }

    /// The message of the line that is marked, if any.
    #[must_use]
    pub fn marked(&self) -> Option<&str> {
        self.marked.as_deref()
    }

    /// The number of kept lines.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether no line is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The kept lines, oldest first, whether shown or not.
    pub fn lines(&self) -> impl DoubleEndedIterator<Item = &Notice> {
        self.lines.iter()
    }

    /// The number of kept lines of `level`, whether shown or not.
    #[must_use]
    pub fn count(&self, level: NoticeLevel) -> usize {
        self.lines.iter().filter(|line| line.level == level).count()
    }

    /// Whether lines of `level` are shown.
    #[must_use]
    pub fn is_shown(&self, level: NoticeLevel) -> bool {
        self.shown[slot(level)]
    }

    /// Shows or hides the lines of `level`.
    pub fn set_shown(&mut self, level: NoticeLevel, shown: bool) {
        self.shown[slot(level)] = shown;
    }

    /// The search text.
    #[must_use]
    pub fn search(&self) -> &str {
        &self.search
    }

    /// The search text, to edit.
    pub fn search_mut(&mut self) -> &mut String {
        &mut self.search
    }

    /// The lines that are shown, oldest first: their level is shown and their message
    /// contains the search text, ignoring letter case.
    #[must_use]
    pub fn visible(&self) -> Vec<&Notice> {
        let search = self.search.to_lowercase();
        self.lines
            .iter()
            .filter(|line| self.is_shown(line.level))
            .filter(|line| search.is_empty() || line.message.to_lowercase().contains(&search))
            .collect()
    }
}

/// The text of a line as the Console shows it: `[LEVEL] message`.
pub(super) fn console_line(notice: &Notice) -> String {
    let level = match notice.level {
        NoticeLevel::Info => "INFO",
        NoticeLevel::Warn => "WARN",
        NoticeLevel::Error => "ERROR",
    };
    format!("[{level}] {}", notice.message)
}

/// The position of `level` in [`CONSOLE_LEVELS`].
fn slot(level: NoticeLevel) -> usize {
    match level {
        NoticeLevel::Info => 0,
        NoticeLevel::Warn => 1,
        NoticeLevel::Error => 2,
    }
}
