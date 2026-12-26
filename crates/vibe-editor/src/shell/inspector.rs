//! The Inspector pane: the values of the selected entities, which the user changes here
//! (`docs/editor/design.md`, "Inspector").
//!
//! The pane reads the scene on every frame, so it always shows the current values. Every
//! change goes through an operation of the session, so that it can be undone. Between frames
//! the pane keeps only what a field needs while the user is working in it.
//!
//! One entity shows its header, its transform and a section per component. Several show the
//! components that they all have, with a value in which they differ shown as mixed; a change
//! there goes to each of them, as one undo step (ADR-0066).

mod add;
mod alignment;
mod apply;
mod axes;
mod colour;
mod components;
mod drag;
mod empty;
mod environment;
mod fields;
mod glow;
mod header;
mod kinds;
mod mesh;
mod numbers;
mod patch;
mod physics;
mod row;
mod section;
mod several;
mod tags;
mod transform;
mod values;
mod words;

use std::path::Path;

use glam::Quat;
use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::ComponentData;

use apply::apply;
use fields::Fields;
use several::View;

use super::theme::tokens;
use crate::session::{EditorSession, NewComponent};

pub(super) use environment::{show as show_environment, EnvironmentState};

/// What the Inspector pane remembers between frames.
pub(super) struct InspectorState {
    /// The text field the user is typing in, with the text typed so far.
    text: Option<TextBuffer>,
    /// Whether the field of `text` was drawn this frame.
    text_drawn: bool,
    /// The drag in progress on a number field. Changes that carry it are one undo step.
    drag: Option<Uuid>,
    /// The rotation last set here, with the angles the user gave it.
    rotation: Option<ShownRotation>,
    /// The colour picker opened last. Its changes are one undo step.
    picker: Option<Uuid>,
    /// The width of the column of the names of properties, the same in every section, once
    /// the user has dragged its edge; before, it follows the width of the pane.
    label_width: Option<f32>,
    /// The search of properties: only the rows whose name has it are shown.
    search: String,
    /// The values of a component copied with Copy Values: its name and its data.
    copied: Option<(String, ComponentData)>,
    /// The search in the list of Add Component.
    add_search: String,
}

impl Default for InspectorState {
    fn default() -> Self {
        Self {
            text: None,
            text_drawn: false,
            drag: None,
            rotation: None,
            picker: None,
            label_width: None,
            search: String::new(),
            copied: None,
            add_search: String::new(),
        }
    }
}

/// A text field being edited: its text is applied when the field loses the focus.
struct TextBuffer {
    id: egui::Id,
    text: String,
    target: TextTarget,
}

/// What a text field changes.
#[derive(Clone)]
enum TextTarget {
    Name(Uuid),
    /// A text of a component of each of `entities`, at the path of its field: see
    /// [`vibe_scene::ComponentType`].
    Component {
        entities: Vec<Uuid>,
        component: String,
        path: Vec<String>,
    },
    /// The field for a new tag of an entity.
    NewTag(Uuid),
}

/// A rotation and the Euler angles, in degrees, that the user set it with.
struct ShownRotation {
    entity: Uuid,
    rotation: Quat,
    degrees: [f32; 3],
}

/// A part of the transform, for a change of several entities or a reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Position,
    Rotation,
    Scale,
}

/// A change the user made this frame. Applied after the pane is drawn.
enum Action {
    Align(alignment::Alignment, alignment::Change),
    SetEnabled(Vec<Uuid>, bool),
    SetTransform(Uuid, Transform, Option<Uuid>),
    /// One number of a part of the transform of each entity, in degrees for the rotation.
    SetTransformAxis {
        entities: Vec<Uuid>,
        part: Part,
        axis: usize,
        value: f32,
        drag: Option<Uuid>,
    },
    ResetTransform(Vec<Uuid>, Part),
    SetComponent(Uuid, String, ComponentData, Option<Uuid>),
    /// Explicit edits to the component of each selected entity, including mixed
    /// channels set to the value already shown by the first entity.
    PatchComponent {
        entities: Vec<Uuid>,
        component: String,
        places: Vec<(Vec<String>, serde_json::Value)>,
        drag: Option<Uuid>,
    },
    /// The field `key` of the component of each entity is set to `value`.
    SetField {
        entities: Vec<Uuid>,
        component: String,
        key: String,
        value: serde_json::Value,
    },
    /// The component of each entity is set to `data`: a reset or a paste.
    ReplaceComponent(Vec<Uuid>, String, ComponentData),
    AddComponent(Uuid, NewComponent),
    AddGameComponent(Uuid, String),
    /// Run the program of the game, so that the editor knows its components again.
    WriteComponentTypes,
    RemoveComponent(Vec<Uuid>, String),
    RemoveTag(Uuid, String),
    CommitText(TextTarget, String),
}

/// A change made in a number field.
#[derive(Clone, Copy)]
struct NumberChange {
    /// The drag the change belongs to, or `None` for a typed value.
    drag: Option<Uuid>,
}

/// What the pane shows for the current selection.
enum Shown {
    Nothing,
    Entities(Box<View>),
    Asset(std::path::PathBuf),
}

/// Draws the Inspector pane.
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &mut EditorSession,
    state: &mut InspectorState,
    assets: &mut super::assets::AssetsState,
) {
    state.text_drawn = false;
    if session.prepare_collider_previews() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
    }
    let mut actions = Vec::new();
    let editable = session.scene_editable();
    // The pane draws to its edges, so that the headers of sections span it; rows keep the
    // inner margin of a pane.
    let margin = egui::vec2(tokens::PANE_MARGIN_X, tokens::PANE_MARGIN_Y);
    let rect = ui.max_rect().expand2(margin);
    let clip = ui.clip_rect().expand2(margin).intersect(rect);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    ui.set_clip_rect(clip);
    match shown(session) {
        Shown::Nothing => empty::nothing_selected(&mut ui),
        Shown::Asset(path) => {
            egui::ScrollArea::vertical().show(&mut ui, |ui| {
                empty::asset(ui, &path, |ui| assets.inspect(ui, session));
            });
        }
        Shown::Entities(view) => {
            let mut fields = Fields::new(state, &mut actions, session, &view);
            // While the scene cannot be changed, during a Play that does not show the game
            // in the Viewport, the session refuses every change: the fields are disabled.
            ui.add_enabled_ui(editable, |ui| fields.view(ui, &view));
        }
    }
    commit_left_text(&ui, state, &mut actions);
    for action in actions {
        apply(action, session);
    }
}

/// A field that is no longer drawn has lost the focus: what was typed in it is applied,
/// unless Escape was pressed.
fn commit_left_text(ui: &egui::Ui, state: &mut InspectorState, actions: &mut Vec<Action>) {
    if state.text_drawn {
        return;
    }
    if let Some(buffer) = state.text.take() {
        if !ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            actions.push(Action::CommitText(buffer.target, buffer.text));
        }
    }
}

/// What the selection of the session is, as far as the pane is concerned.
fn shown(session: &EditorSession) -> Shown {
    if let Some(path) = &session.selected_asset_path {
        return Shown::Asset(asset_path_to_show(session, path));
    }
    let Some(document) = session.active_document() else {
        return Shown::Nothing;
    };
    let selected: Vec<_> = session
        .selection()
        .iter()
        .filter_map(|&id| document.get_entity(id))
        .cloned()
        .collect();
    if selected.is_empty() {
        return Shown::Nothing;
    }
    let view = View::of(selected, |name| session.component_type(name));
    Shown::Entities(Box::new(view))
}

/// The path of an asset as the pane shows it: from the project's folder when the asset is
/// inside the open project, whole otherwise.
fn asset_path_to_show(session: &EditorSession, path: &Path) -> std::path::PathBuf {
    let inside_project = session
        .project
        .as_ref()
        .and_then(|project| path.strip_prefix(&project.root).ok());
    inside_project.unwrap_or(path).to_path_buf()
}

/// The components that can be added to the entity shown: those of the engine that the
/// editor knows, and those that the game describes.
struct Addable {
    built_in: Vec<NewComponent>,
    game: Vec<String>,
}

#[cfg(test)]
mod field_layout;
