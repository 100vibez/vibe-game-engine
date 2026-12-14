//! The status bar at the bottom of the editor, and the title of its window.
//!
//! From the left: the last message of the Console (REQ-EDITOR-156); at the right the long
//! work that runs (REQ-EDITOR-150), the selection and the number of entities, the camera
//! (REQ-EDITOR-047), and the bell of the notifications (REQ-EDITOR-154).

use egui::{vec2, Align, Align2, Layout, Margin, RichText, Sense, Ui};

use crate::session::{EditorSession, Notice, NoticeLevel};

use super::console_log::ConsoleLog;
use super::icons;
use super::notifications::{bell, tasks, NoticeAction};
use super::status_message;
use super::theme::{self, tokens};

/// The accessible name of the last message.
const LAST_MESSAGE: &str = "Last message";

/// The name of the editor, with which the window title starts.
const EDITOR_NAME: &str = "Vibe Editor";

/// The frame of the status bar: `bg.base`, 8 points in from the edges of the window.
pub(super) fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(tokens::BG_BASE)
        .inner_margin(Margin::symmetric(tokens::SPACE_8 as i8, 0))
}

/// Draws the status bar and gives what was clicked. `console` gives the last message;
/// `open_task_list` opens the list of tasks as a click would.
pub(super) fn show(
    ui: &mut Ui,
    session: &EditorSession,
    console: &ConsoleLog,
    open_task_list: bool,
) -> Option<NoticeAction> {
    let layout = Layout::right_to_left(Align::Center);
    ui.with_layout(layout, |ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
        let mut action = bell(ui, session);
        divider(ui);
        small(ui, &camera_text(session));
        divider(ui);
        small(ui, &entities_text(session));
        divider(ui);
        small(ui, &selection_text(session));
        let running = session.tasks();
        if !running.is_empty() {
            divider(ui);
            action = tasks(ui, &running, open_task_list).or(action);
        }
        let left = Layout::left_to_right(Align::Center);
        let message = ui
            .with_layout(left, |ui| last_message(ui, session, console))
            .inner;
        message.or(action)
    })
    .inner
}

/// A label in Small text and `text.secondary`.
fn small(ui: &mut Ui, text: &str) {
    let text = RichText::new(text).small().color(tokens::TEXT_SECONDARY);
    ui.add(egui::Label::new(text).selectable(false));
}

/// A short vertical line between the groups of the bar.
fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, tokens::SPACE_12), Sense::hover());
    let stroke = egui::Stroke::new(1.0, tokens::LINE_STRONG);
    ui.painter().vline(rect.center().x, rect.y_range(), stroke);
}

/// The last message of the Console with the icon of its level, cut to the space left: not
/// a line of the program of a task that runs, and with no absolute path
/// (`status_message.rs`). Gives `ShowConsole` when it was clicked.
fn last_message(
    ui: &mut Ui,
    session: &EditorSession,
    console: &ConsoleLog,
) -> Option<NoticeAction> {
    let task_runs = session.task_progress().is_some();
    let notice = status_message::pick(console.lines(), task_runs)?;
    let root = session
        .project
        .as_ref()
        .map(|project| project.root.display().to_string());
    let first = status_message::shown_text(&notice.message, root.as_deref());
    let height = tokens::ROW_HEIGHT - tokens::SPACE_4;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
    }
    let (glyph, colour) = level_look(notice);
    let icon_size = tokens::ICON_SIZE_SMALL - 1.0;
    let icon_at = rect.left_center() + vec2(tokens::SPACE_4 + icon_size * 0.5, 0.0);
    let painter = ui.painter_at(rect);
    let font = theme::icon_font(icon_size, true);
    painter.text(icon_at, Align2::CENTER_CENTER, glyph, font, colour);
    let text_left = rect.left() + tokens::SPACE_4 + icon_size + tokens::SPACE_6;
    let mut job = egui::text::LayoutJob::simple_singleline(
        first.clone(),
        egui::FontId::proportional(theme::SMALL_SIZE),
        tokens::TEXT_SECONDARY,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - text_left).max(0.0));
    let galley = ui.painter().layout_job(job);
    let at = egui::pos2(text_left, rect.center().y - galley.size().y * 0.5);
    painter.galley(at, galley, tokens::TEXT_SECONDARY);
    // The message is the value of the button, not its name, so that a search for the
    // words of a message finds the Console's line.
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::Button, true, LAST_MESSAGE);
        info.current_text_value = Some(first.clone());
        info
    });
    let tip = format!("{}\n\nClick to show the Console", notice.message);
    response
        .on_hover_text(tip)
        .clicked()
        .then_some(NoticeAction::ShowConsole)
}

/// The icon of the level of `notice` and its colour.
fn level_look(notice: &Notice) -> (char, egui::Color32) {
    match notice.level {
        NoticeLevel::Info => (icons::INFO, tokens::TEXT_SECONDARY),
        NoticeLevel::Warn => (icons::WARNING, tokens::STATE_WARNING),
        NoticeLevel::Error => (icons::ERROR, tokens::STATE_ERROR),
    }
}

/// The number of entities of the active scene.
fn entities_text(session: &EditorSession) -> String {
    let entities = session
        .active_document()
        .map_or(0, |document| document.entities.len());
    format!("Entities: {entities}")
}

/// The position of the camera, one decimal each.
fn camera_text(session: &EditorSession) -> String {
    let camera = session.camera.position();
    format!(
        "Camera: ({:.1}, {:.1}, {:.1})",
        camera.x, camera.y, camera.z
    )
}

/// What is selected: nothing, one entity by name, or how many entities. The text starts
/// with "Selection:", so that it differs from what the Inspector says.
fn selection_text(session: &EditorSession) -> String {
    match session.selection() {
        [] => "Selection: none".to_string(),
        [entity] => {
            let document = session.active_document();
            let name = document
                .and_then(|document| document.get_entity(*entity))
                .map_or("1 entity", |entity| entity.name.as_str());
            format!("Selection: {name}")
        }
        several => format!("Selection: {} entities", several.len()),
    }
}

/// The title of the editor's window: the editor, the open project and the active scene,
/// with `*` after a scene that would lose changes if it were closed.
pub(super) fn window_title(session: &EditorSession) -> String {
    let mut title = EDITOR_NAME.to_string();
    if let Some(project) = &session.project {
        title.push_str(" - ");
        title.push_str(project.name());
    }
    if let Some(scene) = session.scenes.active_scene() {
        title.push_str(" - ");
        title.push_str(scene.display_name());
        let unsaved = session.unsaved_scenes();
        if unsaved.iter().any(|other| other.tab_id == scene.tab_id()) {
            title.push('*');
        }
    }
    title
}
