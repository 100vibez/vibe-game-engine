//! The project browser: the recent projects, and the ways to open or create another.

use std::path::PathBuf;

use crate::recent_projects::{format_relative_time, RecentProject};

/// The width of the dialog's content, in points.
const WIDTH: f32 = 520.0;
/// The most height the list of projects takes before it scrolls, in points.
const LIST_HEIGHT: f32 = 260.0;

/// What the project browser remembers while it is open.
#[derive(Default)]
pub(super) struct BrowserState {
    /// The folder of the selected recent project.
    selected: Option<PathBuf>,
    /// Why the last attempt to open a project failed.
    pub error: Option<String>,
}

/// What the user chose in the project browser.
pub(super) enum BrowserAction {
    /// Open the project in this folder.
    Open(PathBuf),
    /// Choose a project folder in a file dialog.
    OpenOther,
    /// Show the New Project dialog.
    NewProject,
    /// Close the browser.
    Close,
}

/// Draws the project browser over the editor.
pub(super) fn show(
    ctx: &egui::Context,
    state: &mut BrowserState,
    projects: &[RecentProject],
) -> Option<BrowserAction> {
    let mut action = None;
    let modal = egui::Modal::new(egui::Id::unique("project_browser")).show(ctx, |ui| {
        ui.set_width(WIDTH);
        ui.heading("Open Project");
        ui.add_space(4.0);
        ui.label("Recent projects");
        egui::ScrollArea::vertical()
            .max_height(LIST_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| project_list(ui, state, projects, &mut action));
        if let Some(error) = &state.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.separator();
        buttons(ui, state, &mut action);
    });
    if action.is_none() && modal.should_close() {
        action = Some(BrowserAction::Close);
    }
    action
}

/// One row per recent project: a click selects it, a double click opens it.
fn project_list(
    ui: &mut egui::Ui,
    state: &mut BrowserState,
    projects: &[RecentProject],
    action: &mut Option<BrowserAction>,
) {
    if projects.is_empty() {
        ui.weak("No recent projects");
        return;
    }
    for project in projects {
        let selected = state.selected.as_ref() == Some(&project.path);
        let button = egui::Button::selectable(selected, project.name.as_str())
            .min_size(egui::vec2(ui.available_width(), 0.0));
        let response = ui.add(button);
        ui.horizontal(|ui| {
            ui.weak(project.path.display().to_string());
            ui.weak(format!("· {}", format_relative_time(project.last_opened)));
        });
        ui.add_space(4.0);
        if response.clicked() {
            state.selected = Some(project.path.clone());
        }
        if response.double_clicked() {
            *action = Some(BrowserAction::Open(project.path.clone()));
        }
    }
}

fn buttons(ui: &mut egui::Ui, state: &BrowserState, action: &mut Option<BrowserAction>) {
    ui.horizontal(|ui| {
        let open = egui::Button::new("Open");
        if ui.add_enabled(state.selected.is_some(), open).clicked() {
            *action = state.selected.clone().map(BrowserAction::Open);
        }
        if ui.button("Open Other...").clicked() {
            *action = Some(BrowserAction::OpenOther);
        }
        if ui.button("New Project...").clicked() {
            *action = Some(BrowserAction::NewProject);
        }
        if ui.button("Cancel").clicked() {
            *action = Some(BrowserAction::Close);
        }
    });
}
