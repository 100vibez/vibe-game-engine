//! The status bar at the bottom of the editor, and the title of its window.

use crate::session::EditorSession;

/// The name of the editor, with which the window title starts.
const EDITOR_NAME: &str = "Vibe Editor";

/// Draws the status bar: the selection, the number of entities of the active scene and the
/// position of the camera.
pub(super) fn show(ui: &mut egui::Ui, session: &EditorSession) {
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
    });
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
