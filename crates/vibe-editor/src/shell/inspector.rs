//! The Inspector pane: the values of the selected entity, which the user changes here.
//!
//! The pane reads the scene on every frame, so it always shows the current values. Every
//! change goes through an operation of the session, so that it can be undone. Between frames
//! the pane keeps only what a field needs while the user is working in it.

mod components;
mod physics;

use std::ops::RangeInclusive;
use std::path::Path;

use glam::{EulerRot, Quat, Vec3};
use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::{ComponentData, EntityData};

use crate::session::{EditorSession, NewComponent};

/// How much a transform field changes per point of drag: position, rotation in degrees, scale.
const POSITION_SPEED: f64 = 0.05;
const ROTATION_SPEED: f64 = 0.5;
const SCALE_SPEED: f64 = 0.01;
/// Rotation angles are shown rounded to this many degrees, so that 90 is not 89.99999.
const DEGREE_STEP: f32 = 0.001;
const AXES: [&str; 3] = ["X", "Y", "Z"];

/// What the Inspector pane remembers between frames.
#[derive(Default)]
pub(super) struct InspectorState {
    /// The text field the user is typing in, with the text typed so far.
    text: Option<TextBuffer>,
    /// Whether the field of `text` was drawn this frame.
    text_drawn: bool,
    /// The drag in progress on a number field. Changes that carry it are one undo step.
    drag: Option<Uuid>,
    /// The rotation last set here, with the angles the user gave it.
    rotation: Option<ShownRotation>,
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
    Component {
        entity: Uuid,
        component: String,
        key: String,
    },
}

/// A rotation and the Euler angles, in degrees, that the user set it with.
struct ShownRotation {
    entity: Uuid,
    rotation: Quat,
    degrees: [f32; 3],
}

/// A change the user made this frame. Applied after the pane is drawn.
enum Action {
    SetEnabled(Uuid, bool),
    SetTransform(Uuid, Transform, Option<Uuid>),
    SetComponent(Uuid, String, ComponentData, Option<Uuid>),
    AddComponent(Uuid, NewComponent),
    RemoveComponent(Uuid, String),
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
    Entity(EntityData),
    Several(usize),
    Asset(std::path::PathBuf),
}

/// Draws the Inspector pane.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession, state: &mut InspectorState) {
    state.text_drawn = false;
    let mut actions = Vec::new();
    let editing = session.play_state().is_editing();
    match shown(session) {
        Shown::Nothing => message(ui, "Nothing is selected"),
        Shown::Several(count) => message(ui, &format!("{count} entities selected")),
        Shown::Asset(path) => asset(ui, &path),
        Shown::Entity(entity) => {
            let addable = session.addable_components(entity.id);
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    let mut fields = Fields {
                        state: &mut *state,
                        actions: &mut actions,
                    };
                    // In play mode the session refuses every change, so the fields are
                    // shown disabled.
                    ui.add_enabled_ui(editing, |ui| fields.entity(ui, &entity, &addable));
                });
        }
    }
    // A field that is no longer drawn has lost the focus: apply what was typed in it.
    if !state.text_drawn {
        if let Some(buffer) = state.text.take() {
            if !ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                actions.push(Action::CommitText(buffer.target, buffer.text));
            }
        }
    }
    for action in actions {
        apply(action, session);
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
    let selected: Vec<&EntityData> = session
        .selection()
        .iter()
        .filter_map(|&id| document.get_entity(id))
        .collect();
    match selected.as_slice() {
        [] => Shown::Nothing,
        [entity] => Shown::Entity((*entity).clone()),
        several => Shown::Several(several.len()),
    }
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

fn message(ui: &mut egui::Ui, text: &str) {
    ui.centered_and_justified(|ui| ui.weak(text));
}

/// An asset selected in the asset browser: its path.
fn asset(ui: &mut egui::Ui, path: &Path) {
    ui.strong("Asset");
    egui::Grid::new("asset").num_columns(2).show(ui, |ui| {
        ui.label("Path");
        ui.add(egui::Label::new(path.display().to_string()).wrap());
        ui.end_row();
    });
}

/// The fields of one entity, and the changes made in them this frame.
struct Fields<'a> {
    state: &'a mut InspectorState,
    actions: &'a mut Vec<Action>,
}

impl Fields<'_> {
    fn entity(&mut self, ui: &mut egui::Ui, entity: &EntityData, addable: &[NewComponent]) {
        // The name field keeps one id for every entity, so that a name being typed is
        // still applied to its entity when a click selects another one.
        let name_id = ui.make_persistent_id("inspector_name");
        ui.horizontal(|ui| {
            let label = ui.label("Name");
            let target = TextTarget::Name(entity.id);
            self.text_field(ui, name_id, &entity.name, target)
                .labelled_by(label.id);
        });
        let mut enabled = entity.enabled;
        if ui.checkbox(&mut enabled, "Enabled").changed() {
            self.actions.push(Action::SetEnabled(entity.id, enabled));
        }
        // The other fields have an id per entity: an unfinished edit never moves to another.
        ui.push_id(entity.id, |ui| {
            egui::CollapsingHeader::new("Transform")
                .default_open(true)
                .show(ui, |ui| self.transform(ui, entity));
            components::show(self, ui, entity);
        });
        components::add_menu(self, ui, entity.id, addable);
    }

    fn transform(&mut self, ui: &mut egui::Ui, entity: &EntityData) {
        let current = entity.transform;
        egui::Grid::new("transform").num_columns(2).show(ui, |ui| {
            let mut position = current.position.to_array();
            if let Some(change) = self.vector(ui, "Position", &mut position, POSITION_SPEED) {
                let transform = Transform {
                    position: Vec3::from_array(position),
                    ..current
                };
                self.actions
                    .push(Action::SetTransform(entity.id, transform, change.drag));
            }
            ui.end_row();

            let mut degrees = self.shown_degrees(entity.id, current.rotation);
            if let Some(change) = self.vector(ui, "Rotation", &mut degrees, ROTATION_SPEED) {
                let rotation = rotation_from_degrees(degrees);
                self.state.rotation = Some(ShownRotation {
                    entity: entity.id,
                    rotation,
                    degrees,
                });
                let transform = Transform {
                    rotation,
                    ..current
                };
                self.actions
                    .push(Action::SetTransform(entity.id, transform, change.drag));
            }
            ui.end_row();

            let mut scale = current.scale.to_array();
            if let Some(change) = self.vector(ui, "Scale", &mut scale, SCALE_SPEED) {
                let transform = Transform {
                    scale: Vec3::from_array(scale),
                    ..current
                };
                self.actions
                    .push(Action::SetTransform(entity.id, transform, change.drag));
            }
            ui.end_row();
        });
    }

    /// The angles to show for `rotation`: those the user set it with, while it is unchanged.
    fn shown_degrees(&self, entity: Uuid, rotation: Quat) -> [f32; 3] {
        match &self.state.rotation {
            Some(shown) if shown.entity == entity && shown.rotation == rotation => shown.degrees,
            _ => degrees_from_rotation(rotation),
        }
    }

    /// A row with a label and three number fields. Returns the change, if any.
    fn vector(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        values: &mut [f32; 3],
        speed: f64,
    ) -> Option<NumberChange> {
        ui.label(name);
        let mut change = None;
        ui.horizontal(|ui| {
            for (value, axis) in values.iter_mut().zip(AXES) {
                let label = format!("{name} {axis}");
                change = self.number(ui, value, speed, &label).or(change);
            }
        });
        change
    }

    /// A number field that is dragged or typed into, named `name` for assistive technology.
    ///
    /// Returns `None` when the value did not change.
    fn number<N: egui::emath::Numeric>(
        &mut self,
        ui: &mut egui::Ui,
        value: &mut N,
        speed: f64,
        name: &str,
    ) -> Option<NumberChange> {
        self.number_in(ui, value, speed, f64::NEG_INFINITY..=f64::INFINITY, name)
    }

    /// A [`Self::number`] that can only be set to a value in `range`. A value outside of it
    /// that the scene already has stays until the user changes it.
    fn number_in<N: egui::emath::Numeric>(
        &mut self,
        ui: &mut egui::Ui,
        value: &mut N,
        speed: f64,
        range: RangeInclusive<f64>,
        name: &str,
    ) -> Option<NumberChange> {
        let field = egui::DragValue::new(value)
            .speed(speed)
            .range(range)
            .clamp_existing_to_range(false)
            .update_while_editing(false);
        let response = ui.add(field).accessible_name(name);
        if response.drag_started() {
            self.state.drag = Some(Uuid::new_v4());
        }
        if !response.changed() {
            return None;
        }
        let drag = if response.dragged() {
            self.state.drag
        } else {
            None
        };
        Some(NumberChange { drag })
    }

    /// A one-line text field whose text is applied to `target` when it loses the focus.
    fn text_field(
        &mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        current: &str,
        target: TextTarget,
    ) -> egui::Response {
        let editing = self.state.text.as_ref().filter(|buffer| buffer.id == id);
        let mut text = editing.map_or_else(|| current.to_owned(), |buffer| buffer.text.clone());
        let field = egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(f32::INFINITY);
        let response = ui.add(field);
        if response.lost_focus() {
            let buffer = self.state.text.take().filter(|buffer| buffer.id == id);
            let cancelled = ui.input(|input| input.key_pressed(egui::Key::Escape));
            if let (Some(buffer), false) = (buffer, cancelled) {
                self.actions.push(Action::CommitText(buffer.target, text));
            }
        } else if response.has_focus() {
            let target = match self.state.text.take() {
                // Keep the entity the text was first typed for.
                Some(buffer) if buffer.id == id => buffer.target,
                // The focus came here from a field drawn below this one, which loses it
                // later in this frame and would find no text: apply its text now.
                Some(buffer) => {
                    self.actions
                        .push(Action::CommitText(buffer.target, buffer.text));
                    target
                }
                None => target,
            };
            self.state.text = Some(TextBuffer { id, text, target });
            self.state.text_drawn = true;
        }
        response
    }
}

/// The Euler angles of `rotation` in degrees, in the order X, Y, Z.
fn degrees_from_rotation(rotation: Quat) -> [f32; 3] {
    let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
    // Adding 0.0 turns -0.0 into 0.0, which is shown without a sign.
    [x, y, z].map(|angle| (angle.to_degrees() / DEGREE_STEP).round() * DEGREE_STEP + 0.0)
}

/// The rotation given by Euler angles in degrees, in the order X, Y, Z.
fn rotation_from_degrees([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::XYZ,
        x.to_radians(),
        y.to_radians(),
        z.to_radians(),
    )
}

fn apply(action: Action, session: &mut EditorSession) {
    match action {
        Action::SetEnabled(entity, enabled) => {
            session.set_entity_enabled(entity, enabled);
        }
        Action::SetTransform(entity, transform, drag) => {
            session.set_entity_transform(entity, transform, drag);
        }
        Action::SetComponent(entity, component, data, drag) => {
            session.set_component(entity, &component, data, drag);
        }
        Action::AddComponent(entity, component) => {
            session.add_component(entity, component);
        }
        Action::RemoveComponent(entity, component) => {
            session.remove_component(entity, &component);
        }
        Action::CommitText(target, text) => commit_text(session, target, text),
    }
}

fn commit_text(session: &mut EditorSession, target: TextTarget, text: String) {
    let Some(document) = session.active_document() else {
        return;
    };
    match target {
        TextTarget::Name(entity) => {
            let Some(old_name) = document.get_entity(entity).map(|e| e.name.clone()) else {
                return;
            };
            session.rename_entity(entity, old_name, text);
        }
        TextTarget::Component {
            entity,
            component,
            key,
        } => {
            let Some(mut data) = document
                .get_entity(entity)
                .and_then(|e| e.components.get(&component))
                .cloned()
            else {
                return;
            };
            data.set(&key, serde_json::Value::String(text));
            session.set_component(entity, &component, data, None);
        }
    }
}
