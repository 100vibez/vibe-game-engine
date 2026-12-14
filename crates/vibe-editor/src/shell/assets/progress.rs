//! The pictures of the assets as work in the background of the status bar (REQ-EDITOR-150):
//! from the moment pictures have been in work for [`SHOW_AFTER`] until none is.

use std::time::{Duration, Instant};

use crate::session::{EditorSession, TaskId, Units};

/// How long pictures are in work before the status bar shows it, so that the pictures of a
/// small folder, made in a moment, do not make the status bar flicker.
const SHOW_AFTER: Duration = Duration::from_millis(500);

/// The name of the task.
const NAME: &str = "Thumbnails";

/// Its stage.
const STAGE: &str = "Drawing the pictures of the assets";

/// The task of the pictures in work, as the status bar lists it.
#[derive(Debug, Default)]
pub(super) struct ThumbnailTask {
    /// Since when pictures are in work, while there are some.
    since: Option<Instant>,
    /// The task in the list, once it is shown.
    id: Option<TaskId>,
    /// The pictures of this run of work: done and in work.
    planned: u32,
    /// The pictures in work at the last report.
    last: u32,
}

impl ThumbnailTask {
    /// Reports that `in_work` pictures are in work at `now`.
    pub(super) fn report(&mut self, session: &mut EditorSession, in_work: usize, now: Instant) {
        let in_work = u32::try_from(in_work).unwrap_or(u32::MAX);
        if in_work == 0 {
            if let Some(id) = self.id.take() {
                session.end_background_task(id);
            }
            *self = Self::default();
            return;
        }
        if in_work > self.last {
            self.planned += in_work - self.last;
        }
        self.last = in_work;
        let since = *self.since.get_or_insert(now);
        if self.id.is_none() && now.saturating_duration_since(since) >= SHOW_AFTER {
            self.id = Some(session.start_background_task(NAME, STAGE, false));
        }
        if let Some(id) = self.id {
            let units = Units {
                done: self.planned - in_work,
                planned: self.planned,
            };
            session.update_background_task(id, None, Some(units));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_150_pictures_in_work_are_a_task_after_a_moment() {
        let file = std::env::temp_dir().join("vibe-editor-thumbnail-task-preferences.json");
        let mut session = EditorSession::with_preferences_path(file);
        let mut task = ThumbnailTask::default();
        let start = Instant::now();
        task.report(&mut session, 6, start);
        assert!(session.tasks().is_empty(), "not at once");
        task.report(&mut session, 10, start + Duration::from_millis(100));
        task.report(&mut session, 4, start + SHOW_AFTER);
        let tasks = session.tasks();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].name, NAME);
        assert!(!tasks[0].cancellable);
        assert_eq!(
            tasks[0].units,
            Some(Units {
                done: 6,
                planned: 10
            })
        );
        task.report(&mut session, 0, start + SHOW_AFTER * 2);
        assert!(session.tasks().is_empty());
    }
}
