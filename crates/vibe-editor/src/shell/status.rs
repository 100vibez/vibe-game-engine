//! The status bar at the bottom of the editor, and the title of its window.

use egui::{vec2, Align, Label, Layout, RichText, Sense};

use crate::session::{EditorSession, Outcome};

use super::icons;
use super::task_paint::{
    progress_bar, spinner, square_at_left, stage_text, units_text, ACCENT, FAILURE,
};
use super::theme::{self, tokens};

/// The name of the editor, with which the window title starts.
const EDITOR_NAME: &str = "Vibe Editor";

/// The width of the small progress bar of the status bar, in points
/// (`docs/editor/design.md`, "Notifications and progress").
const BAR_WIDTH: f32 = 140.0;

/// Draws the status bar: the selection, the number of entities of the active scene, the
/// position of the camera, and at the right what the task that runs does (REQ-EDITOR-084).
/// Gives whether the user clicked the task, to see its notification.
pub(super) fn show(ui: &mut egui::Ui, session: &EditorSession) -> bool {
    ui.horizontal(|ui| {
        ui.label(selection_text(session));
        ui.separator();
        let entities = session
            .active_document()
            .map_or(0, |document| document.entities.len());
        ui.label(format!("Entities: {entities}"));
        ui.separator();
        let camera = session.camera.position();
        ui.label(format!(
            "Camera: ({:.1}, {:.1}, {:.1})",
            camera.x, camera.y, camera.z
        ));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| task(ui, session))
            .inner
    })
    .inner
}

/// What the task that runs does, laid out from the right: the bar, the units, the stage and
/// a spinner; or that the last task failed. Gives whether it was clicked.
fn task(ui: &mut egui::Ui, session: &EditorSession) -> bool {
    if let Some(progress) = session.task_progress() {
        let response = ui
            .scope(|ui| {
                ui.add_space(tokens::SPACE_6);
                let bar = vec2(BAR_WIDTH, tokens::SPACE_4);
                let (bar, _) = ui.allocate_exact_size(bar, Sense::hover());
                progress_bar(ui, bar, progress.units.map(|units| units.fraction()));
                if let Some(units) = progress.units {
                    let font = egui::FontId::monospace(theme::SMALL_SIZE);
                    let units = RichText::new(units_text(units)).font(font).weak();
                    ui.add(Label::new(units).selectable(false));
                }
                ui.add(Label::new(stage_text(&progress)).selectable(false));
                let size = tokens::ICON_SIZE_SMALL;
                let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
                spinner(ui, square_at_left(rect, size), ACCENT);
            })
            .response;
        let response = response.interact(Sense::click());
        let response = response.on_hover_text("Show the progress of the task");
        return response.clicked();
    }
    let failed = session
        .task_end()
        .filter(|end| matches!(end.outcome, Outcome::Failed { .. }));
    if let Some(end) = failed {
        let text = format!("{} failed", end.task.name());
        ui.label(RichText::new(text).color(FAILURE));
        let icon = theme::icon_font(tokens::ICON_SIZE_SMALL, true);
        ui.label(RichText::new(icons::ERROR).font(icon).color(FAILURE));
    }
    false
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
