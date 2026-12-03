//! The folder tree of the Assets pane.

use super::scan::Folder;
use super::{Action, Content};

/// Indentation of one tree level, in points.
const INDENT: f32 = 16.0;

/// Draws the content folder and the folders below it, down to the collapsed ones.
pub(super) fn show(ui: &mut egui::Ui, content: &Content, actions: &mut Vec<Action>) {
    egui::ScrollArea::both()
        .id_salt("assets_folder_tree")
        .auto_shrink(false)
        .show(ui, |ui| row(ui, content, &content.tree, 0, actions));
}

fn row(
    ui: &mut egui::Ui,
    content: &Content,
    folder: &Folder,
    depth: usize,
    actions: &mut Vec<Action>,
) {
    let path = &folder.entry.path;
    let expanded = content.expanded.contains(path);
    ui.horizontal(|ui| {
        ui.add_space(INDENT * depth as f32);
        arrow(ui, folder, expanded, actions);
        let selected = content.current == *path;
        let button = egui::Button::selectable(selected, folder.entry.name.as_str());
        if ui.add(button).clicked() {
            actions.push(Action::Navigate(path.clone()));
        }
    });
    if expanded {
        for child in &folder.folders {
            row(ui, content, child, depth + 1, actions);
        }
    }
}

/// The arrow that hides or shows the subfolders. A folder with none gets its space.
fn arrow(ui: &mut egui::Ui, folder: &Folder, expanded: bool, actions: &mut Vec<Action>) {
    let size = egui::Vec2::splat(ui.spacing().icon_width);
    if folder.folders.is_empty() {
        ui.allocate_exact_size(size, egui::Sense::hover());
        return;
    }
    let (_, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let verb = if expanded { "Collapse" } else { "Expand" };
    response.widget_info(|| {
        let label = format!("{verb} {}", folder.entry.name);
        egui::WidgetInfo::labeled(egui::Role::Button, true, label)
    });
    let openness = if expanded { 1.0 } else { 0.0 };
    egui::collapsing_header::paint_default_icon(ui, openness, &response);
    if response.clicked() {
        actions.push(Action::Toggle(folder.entry.path.clone()));
    }
}
