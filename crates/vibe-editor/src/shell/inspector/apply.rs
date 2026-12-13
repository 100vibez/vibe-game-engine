//! The changes made in the Inspector pane, applied to the session after the pane is drawn.

use serde_json::{Map, Value};

use crate::session::EditorSession;

use super::{Action, TextTarget};

/// Applies one change through an operation of the session, so that it can be undone.
pub(super) fn apply(action: Action, session: &mut EditorSession) {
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
        Action::AddGameComponent(entity, component) => {
            session.add_game_component(entity, &component);
        }
        Action::RemoveComponent(entity, component) => {
            session.remove_component(entity, &component);
        }
        Action::RemoveTag(entity, tag) => {
            session.remove_entity_tag(entity, &tag);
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
        TextTarget::NewTag(entity) => {
            session.add_entity_tag(entity, &text);
        }
        TextTarget::Component {
            entity,
            component,
            path,
        } => {
            let Some(mut data) = document
                .get_entity(entity)
                .and_then(|e| e.components.get(&component))
                .cloned()
            else {
                return;
            };
            let default = session.component_type(&component).map(|kind| &kind.default);
            set_at(&mut data.0, default, &path, Value::String(text));
            session.set_component(entity, &component, data, None);
        }
    }
}

/// Sets the field at `path` of `data` to `value`. A field on the way that `data` leaves out
/// is taken from `default`, or else made as an object.
fn set_at(data: &mut Value, default: Option<&Value>, path: &[String], value: Value) {
    let Some((key, rest)) = path.split_first() else {
        *data = value;
        return;
    };
    let Value::Object(fields) = data else {
        return;
    };
    let default = default.and_then(|default| default.get(key));
    let field = fields.entry(key.clone()).or_insert_with(|| {
        default
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()))
    });
    set_at(field, default, rest, value);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_field_on_the_way_comes_from_the_default() {
        let mut data = json!({ "text": "Hi" });
        let default = json!({ "text": "", "look": { "font": null, "size": 16 } });
        let path = ["look".to_owned(), "font".to_owned()];
        set_at(&mut data, Some(&default), &path, json!("a.ttf"));
        let look = json!({ "font": "a.ttf", "size": 16 });
        assert_eq!(data, json!({ "text": "Hi", "look": look }));
    }
}
