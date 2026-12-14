//! Notifications and progress (`docs/editor/design.md`, "Notifications and progress";
//! ADR-0070): the long work in the status bar with the list of all tasks
//! (REQ-EDITOR-150, REQ-EDITOR-151), the toasts at the bottom right (REQ-EDITOR-152,
//! REQ-EDITOR-153) and the bell that lists the toasts of the session (REQ-EDITOR-154).
//! Nothing here blocks the editor: no long work opens a modal dialog.

mod bell;
mod task_list;
mod tasks;
mod toast_card;
mod toasts;

use std::time::Instant;

use crate::session::{TaskId, ToastId, ToastLink};

use super::{layout, EditorShell, Pane};

pub(super) use bell::bell;
pub(super) use tasks::tasks;

/// What the user did on the status bar, a toast or a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum NoticeAction {
    /// Bring the Console to the front.
    ShowConsole,
    /// Cancel a task.
    Cancel(TaskId),
    /// Follow the link of a toast.
    Follow(ToastLink),
    /// Close a toast.
    Close(ToastId),
    /// The pointer is over a toast: keep it open.
    Keep(ToastId),
    /// The list of the bell was opened: its toasts are seen.
    Seen,
    /// Forget the toasts of the session.
    Clear,
}

/// What the notifications remember between frames.
#[derive(Debug, Default)]
pub(super) struct NotificationsState {
    /// Whether the list of tasks should open in the next frame.
    open_task_list: bool,
}

impl NotificationsState {
    /// Opens the list of tasks of the status bar in the next frame.
    pub(super) fn request_task_list(&mut self) {
        self.open_task_list = true;
    }

    /// Whether the list of tasks was asked for; the request is then taken.
    pub(super) fn take_task_list_request(&mut self) -> bool {
        std::mem::take(&mut self.open_task_list)
    }
}

impl EditorShell {
    /// Draws the open toasts at the bottom right, above the status bar whose top is at
    /// `status_top`, and does what was clicked on them.
    pub(super) fn toasts_ui(&mut self, ctx: &egui::Context, status_top: f32) {
        let now = Instant::now();
        self.session.expire_toasts(now);
        let actions = toasts::show(ctx, &self.session, status_top, now);
        for action in actions {
            self.perform_notice(action);
        }
    }

    /// Does what the user asked for on the status bar, a toast or a list.
    pub(super) fn perform_notice(&mut self, action: NoticeAction) {
        match action {
            NoticeAction::ShowConsole => layout::show_pane(&mut self.tree, Pane::Console),
            NoticeAction::Cancel(id) => {
                self.session.cancel(id);
            }
            NoticeAction::Follow(link) => self.follow(link),
            NoticeAction::Close(id) => self.session.close_toast(id),
            NoticeAction::Keep(id) => self.session.keep_toast(id, Instant::now()),
            NoticeAction::Seen => self.session.mark_toasts_seen(),
            NoticeAction::Clear => self.session.clear_toasts(),
        }
    }

    /// Shows what `link` leads to: the Console at an entry, or a folder.
    fn follow(&mut self, link: ToastLink) {
        match link {
            ToastLink::Console(reveal) => {
                layout::show_pane(&mut self.tree, Pane::Console);
                if let Some(text) = reveal {
                    self.console.reveal(text);
                }
            }
            ToastLink::Folder(folder) => {
                if let Err(error) = open::that_detached(&folder) {
                    log::warn!("Cannot show {}: {error}", folder.display());
                }
            }
        }
    }
}

/// The header of a list over the status bar: `title` at the left, what `right` adds at
/// the right, 12 points in from the edges.
fn list_header<R>(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let margin = egui::Margin::symmetric(super::theme::tokens::SPACE_12 as i8, 0);
    let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.horizontal(|ui| {
            let title = egui::RichText::new(title).text_style(super::theme::section());
            ui.add(egui::Label::new(title).selectable(false));
            let layout = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(layout, right).inner
        })
        .inner
    });
    shown.inner
}

/// A time before `now`, in words: "now", "4 min ago", "2 h ago".
#[must_use]
fn ago(then: Instant, now: Instant) -> String {
    let seconds = now.saturating_duration_since(then).as_secs();
    match seconds {
        0..60 => "now".to_owned(),
        60..3600 => format!("{} min ago", seconds / 60),
        _ => format!("{} h ago", seconds / 3600),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn req_editor_154_the_time_of_a_toast_reads_in_words() {
        let then = Instant::now();
        assert_eq!(ago(then, then + Duration::from_secs(59)), "now");
        assert_eq!(ago(then, then + Duration::from_secs(250)), "4 min ago");
        assert_eq!(ago(then, then + Duration::from_secs(7300)), "2 h ago");
    }
}
