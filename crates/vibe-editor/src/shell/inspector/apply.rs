//! The changes made in the Inspector pane, applied to the session after the pane is drawn.
//!
//! A change of one entity is an operation of the session on that entity. A change of
//! several is one operation on all of them, so that it is one undo step (ADR-0066).

use serde_json::Value;
use uuid::Uuid;

use crate::commands::EntityValues;
use crate::session::EditorSession;

use super::patch::{changes, set_at};
use super::transform::{degrees_from_rotation, rotation_from_degrees};
use super::{Action, Part, TextTarget};

/// Applies one change through an operation of the session, so that it can be undone.
pub(super) fn apply(action: Action, session: &mut EditorSession) {
    match action {
        Action::Align(pair, change) => pair.apply(session, change),
        Action::SetEnabled(entities, enabled) => {
            let verb = if enabled { "Enable" } else { "Disable" };
            let describe = format!("{verb} {}", count(&entities));
            session.set_values_of_entities(&entities, None, &describe, |values| {
                values.enabled = enabled;
            });
        }
        Action::SetTransform(entity, transform, drag) => {
            session.set_entity_transform(entity, transform, drag);
        }
        Action::SetTransformAxis {
            entities,
            part,
            axis,
            value,
            drag,
        } => {
            let describe = format!("Change the transform of {}", count(&entities));
            session.set_values_of_entities(&entities, drag, &describe, |values| {
                set_axis(values, part, axis, value);
            });
        }
        Action::ResetTransform(entities, part) => {
            let describe = format!("Reset the {part:?} of {}", count(&entities));
            session.set_values_of_entities(&entities, None, &describe, |values| {
                reset_part(values, part);
            });
        }
        Action::SetComponent(entity, component, data, drag) => {
            session.set_component(entity, &component, data, drag);
        }
        other => apply_to_components(other, session),
    }
}

/// Applies a change of several components at once.
fn apply_to_components(action: Action, session: &mut EditorSession) {
    match action {
        Action::PatchComponent {
            entities,
            component,
            before,
            after,
            drag,
        } => {
            let places = changes(&before, &after);
            let describe = format!("Change {component} of {}", count(&entities));
            session.set_values_of_entities(&entities, drag, &describe, |values| {
                for (place, value) in &places {
                    set_in_component(values, &component, place, value.clone());
                }
            });
        }
        Action::SetField {
            entities,
            component,
            key,
            value,
        } => {
            let describe = format!("Reset {key} of {component}");
            session.set_values_of_entities(&entities, None, &describe, |values| {
                set_in_component(
                    values,
                    &component,
                    std::slice::from_ref(&key),
                    value.clone(),
                );
            });
        }
        Action::ReplaceComponent(entities, component, data) => {
            let describe = format!("Set the values of {component} of {}", count(&entities));
            session.set_values_of_entities(&entities, None, &describe, |values| {
                if let Some(own) = values.components.get_mut(&component) {
                    own.clone_from(&data);
                }
            });
        }
        Action::RemoveComponent(entities, component) => {
            let describe = format!("Remove {component} from {}", count(&entities));
            session.set_values_of_entities(&entities, None, &describe, |values| {
                values.components.remove(&component);
            });
        }
        other => apply_other(other, session),
    }
}

/// Applies the addition of a component, a change of the tags or a text.
fn apply_other(action: Action, session: &mut EditorSession) {
    match action {
        Action::AddComponent(entity, component) => {
            session.add_component(entity, component);
        }
        Action::AddGameComponent(entity, component) => {
            session.add_game_component(entity, &component);
        }
        Action::WriteComponentTypes => {
            session.write_component_types();
        }
        Action::RemoveTag(entity, tag) => {
            session.remove_entity_tag(entity, &tag);
        }
        Action::CommitText(target, text) => commit_text(session, target, text),
        _ => {}
    }
}

/// "3 entities", or the name of the one.
fn count(entities: &[Uuid]) -> String {
    match entities.len() {
        1 => "1 entity".to_owned(),
        n => format!("{n} entities"),
    }
}

/// Sets one number of a part of the transform; an angle of the rotation is in degrees.
fn set_axis(values: &mut EntityValues, part: Part, axis: usize, value: f32) {
    let transform = &mut values.transform;
    match part {
        Part::Position => transform.position[axis] = value,
        Part::Scale => transform.scale[axis] = value,
        Part::Rotation => {
            let mut degrees = degrees_from_rotation(transform.rotation);
            degrees[axis] = value;
            transform.rotation = rotation_from_degrees(degrees);
        }
    }
}

/// Puts a part of the transform back to its default: no move, no turn, a scale of one.
fn reset_part(values: &mut EntityValues, part: Part) {
    let default = vibe_core::Transform::default();
    let transform = &mut values.transform;
    match part {
        Part::Position => transform.position = default.position,
        Part::Rotation => transform.rotation = default.rotation,
        Part::Scale => transform.scale = default.scale,
    }
}

/// Sets the field at `place` of the component `component`, when the entity has it.
fn set_in_component(values: &mut EntityValues, component: &str, place: &[String], value: Value) {
    if let Some(data) = values.components.get_mut(component) {
        set_at(&mut data.0, None, place, value);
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
        TextTarget::NewTag(entity) => {
            session.add_entity_tag(entity, &text);
        }
        TextTarget::Component {
            entities,
            component,
            path,
        } => {
            let default = session
                .component_type(&component)
                .map(|kind| kind.default.clone());
            let describe = format!("Change {component} of {}", count(&entities));
            let text = Value::String(text);
            session.set_values_of_entities(&entities, None, &describe, |values| {
                if let Some(data) = values.components.get_mut(&component) {
                    set_at(&mut data.0, default.as_ref(), &path, text.clone());
                }
            });
        }
    }
}
