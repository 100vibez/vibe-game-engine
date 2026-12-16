//! The toast of the end of Play, Build, Run Build or Update Game Components (REQ-EDITOR-155,
//! ADR-0070): how the task ended, in a title and a line, with the first error of a failure
//! and a link to where more is shown.

use super::activity::{Outcome, Task, TaskEnd};
use super::tasks::clock;
use super::toasts::{Toast, ToastLevel, ToastLink};
use super::EditorSession;

impl EditorSession {
    /// Posts the toast of `end`. It writes no line to the Console: the task has written its
    /// own lines there, the reason of a failure among them (REQ-EDITOR-087).
    pub(super) fn post_task_end_toast(&mut self, end: &TaskEnd) {
        let build_folder = match (&end.outcome, end.task) {
            (Outcome::Done(_), Task::Build) => self.build_folder(),
            _ => None,
        };
        let mut toast = task_end_toast(end, self.game_in_viewport());
        if let Some(folder) = build_folder {
            toast.link = Some(ToastLink::Folder(folder));
        }
        self.push_toast(toast);
    }
}

/// The toast that says how `end` ended. A game that runs plays in the Viewport when
/// `in_viewport` is set, and in a window of its own otherwise (REQ-EDITOR-250).
fn task_end_toast(end: &TaskEnd, in_viewport: bool) -> Toast {
    let name = end.task.name();
    let took = clock(end.elapsed);
    match &end.outcome {
        Outcome::Running => {
            let place = if in_viewport {
                "the Viewport"
            } else {
                "its own window"
            };
            Toast::new(
                ToastLevel::Success,
                "The game is running",
                format!("It plays in {place} after {took}. Stop ends it"),
            )
        }
        Outcome::Done(message) => done_toast(end.task, message, &took),
        Outcome::Failed { reason, error } => {
            let reveal = error.as_ref().map(|error| format!("game: {}", error.line));
            let mut toast = Toast::new(ToastLevel::Error, format!("{name} failed"), reason)
                .with_link(ToastLink::Console(reveal));
            toast.error.clone_from(error);
            toast
        }
        Outcome::Cancelled => Toast::new(
            ToastLevel::Info,
            format!("{name} cancelled"),
            format!("Stopped after {took}"),
        ),
    }
}

/// The toast of a task that is done.
fn done_toast(task: Task, message: &str, took: &str) -> Toast {
    match task {
        Task::Build => Toast::new(
            ToastLevel::Success,
            "Build complete",
            format!("Built into Build/ in {took}"),
        ),
        Task::ComponentTypes => Toast::new(
            ToastLevel::Success,
            "Game components updated",
            format!("In {took}. The Inspector offers them"),
        ),
        // The game ended by itself before its window showed a picture.
        Task::Play | Task::RunBuild => Toast::new(ToastLevel::Info, "The game ended", message),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::cargo_output::FirstError;

    fn end(task: Task, outcome: Outcome) -> TaskEnd {
        TaskEnd {
            task,
            outcome,
            elapsed: Duration::from_secs(72),
            at: Instant::now(),
        }
    }

    #[test]
    fn req_editor_155_each_end_has_its_level_and_words() {
        let running = task_end_toast(&end(Task::Play, Outcome::Running), false);
        assert_eq!(running.level, ToastLevel::Success);
        assert_eq!(running.title, "The game is running");
        let built = task_end_toast(&end(Task::Build, Outcome::Done("Built".into())), false);
        assert_eq!(
            (built.level, built.title.as_str(), built.line.as_str()),
            (
                ToastLevel::Success,
                "Build complete",
                "Built into Build/ in 1:12"
            )
        );
        let cancelled = task_end_toast(&end(Task::Play, Outcome::Cancelled), false);
        assert_eq!(cancelled.level, ToastLevel::Info);
        assert_eq!(cancelled.title, "Play cancelled");
        assert_eq!(cancelled.line, "Stopped after 1:12");
    }

    #[test]
    fn req_editor_155_the_running_game_says_where_it_plays() {
        let in_viewport = task_end_toast(&end(Task::Play, Outcome::Running), true);
        assert_eq!(
            in_viewport.line,
            "It plays in the Viewport after 1:12. Stop ends it"
        );
        let in_window = task_end_toast(&end(Task::Play, Outcome::Running), false);
        assert_eq!(
            in_window.line,
            "It plays in its own window after 1:12. Stop ends it"
        );
    }

    #[test]
    fn req_editor_155_a_failure_keeps_the_first_error_and_leads_to_it() {
        let error = FirstError {
            line: "error[E0425]: cannot find value".into(),
            message: "error[E0425]: cannot find value".into(),
            location: Some("src/main.rs:4:2".into()),
        };
        let outcome = Outcome::Failed {
            reason: "The game did not compile".into(),
            error: Some(error.clone()),
        };
        let toast = task_end_toast(&end(Task::Play, outcome), false);
        assert_eq!(toast.level, ToastLevel::Error);
        assert_eq!(toast.title, "Play failed");
        assert_eq!(toast.line, "The game did not compile");
        assert_eq!(toast.error, Some(error));
        let reveal = "game: error[E0425]: cannot find value".to_owned();
        assert_eq!(toast.link, Some(ToastLink::Console(Some(reveal))));
    }
}
