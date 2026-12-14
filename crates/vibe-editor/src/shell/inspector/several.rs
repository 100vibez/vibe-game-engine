//! What the pane shows for the selection: one entity, or several (REQ-EDITOR-124).
//!
//! For several entities the pane shows the components that they all have. Each field shows
//! the value of the first entity, and the places where the entities differ are mixed: their
//! fields show "—" until the user sets a value, which then goes to each entity (ADR-0066).

use std::collections::BTreeSet;

use serde_json::Value;
use uuid::Uuid;
use vibe_scene::{ComponentData, ComponentType, EntityData};

use super::transform::degrees_from_rotation;

/// The place of the Enabled flag among the [`Mixed`] places.
pub(super) const ENABLED: &str = "enabled";
/// The first part of the places of the transform: then `position`, `rotation` (in degrees)
/// or `scale`, and the axis.
pub(super) const TRANSFORM: &str = "transform";
/// The first part of the places of a component: then its name and the path of the field.
pub(super) const COMPONENT: &str = "component";

/// The selected entities and what the fields show for them.
pub(super) struct View {
    /// The selected entities, in the order of the selection.
    pub(super) entities: Vec<EntityData>,
    /// What the fields show: the entity, or for several the first with only the components
    /// that they all have, each with the fields that the type gives.
    pub(super) shown: EntityData,
    /// The places where the entities differ.
    pub(super) mixed: Mixed,
}

impl View {
    /// The view of `entities`, which is not empty. `kind_of` gives the type of a component,
    /// when the editor knows it.
    pub(super) fn of<'a>(
        entities: Vec<EntityData>,
        kind_of: impl Fn(&str) -> Option<&'a ComponentType>,
    ) -> Self {
        let mut shown = entities[0].clone();
        let mut mixed = Mixed::default();
        if entities.len() > 1 {
            let others = &entities[1..];
            shown.components.retain(|name, _| {
                others
                    .iter()
                    .all(|entity| entity.components.contains_key(name))
            });
            for (name, data) in &mut shown.components {
                let kind = kind_of(name);
                *data = ComponentData(with_defaults(data.as_json(), kind));
                mixed.add_component_differences(name, data, others, kind);
            }
            mixed.add_entity_differences(&entities);
        }
        Self {
            entities,
            shown,
            mixed,
        }
    }

    /// The ids of the selected entities.
    pub(super) fn ids(&self) -> Vec<Uuid> {
        self.entities.iter().map(|entity| entity.id).collect()
    }

    /// Whether several entities are selected.
    pub(super) fn is_several(&self) -> bool {
        self.entities.len() > 1
    }
}

/// The places where the selected entities differ, each a path of names.
#[derive(Default)]
pub(super) struct Mixed {
    places: BTreeSet<Vec<String>>,
}

impl Mixed {
    /// Whether the entities differ at `place` or anywhere inside it.
    pub(super) fn within(&self, place: &[&str]) -> bool {
        self.places.iter().any(|own| {
            own.len() >= place.len() && own.iter().zip(place).all(|(own, part)| own == part)
        })
    }

    /// Whether the entities differ in the field at `path` of the component `component`, or
    /// anywhere inside it.
    pub(super) fn component(&self, component: &str, path: &[&str]) -> bool {
        let place: Vec<&str> = [COMPONENT, component]
            .into_iter()
            .chain(path.iter().copied())
            .collect();
        self.within(&place)
    }

    /// Whether the entities differ in having the field at `path` of the component
    /// `component`: one has it and another does not.
    pub(super) fn exactly(&self, component: &str, path: &[&str]) -> bool {
        let place: Vec<String> = [COMPONENT, component]
            .into_iter()
            .chain(path.iter().copied())
            .map(str::to_owned)
            .collect();
        self.places.contains(&place)
    }

    /// For each of `count` numbers of a list at `path` of a component, whether the entities
    /// differ in it.
    pub(super) fn elements(&self, component: &str, path: &[&str], count: usize) -> Vec<bool> {
        (0..count)
            .map(|index| {
                let index = index.to_string();
                let inner: Vec<&str> = path.iter().copied().chain([index.as_str()]).collect();
                self.component(component, &inner)
            })
            .collect()
    }

    /// Whether the entities differ in an axis of a part of the transform.
    pub(super) fn transform(&self, part: &str, axis: usize) -> bool {
        self.within(&[TRANSFORM, part, &axis.to_string()])
    }

    /// Adds the places where the component `name` of `others` differs from `data`.
    fn add_component_differences(
        &mut self,
        name: &str,
        data: &ComponentData,
        others: &[EntityData],
        kind: Option<&ComponentType>,
    ) {
        for entity in others {
            let other = with_defaults(entity.components[name].as_json(), kind);
            let mut path = vec![COMPONENT.to_owned(), name.to_owned()];
            differences(data.as_json(), &other, &mut path, &mut self.places);
        }
    }

    /// Adds the places where the Enabled flag and the numbers of the transform differ.
    fn add_entity_differences(&mut self, entities: &[EntityData]) {
        let first = &entities[0];
        if entities
            .iter()
            .any(|entity| entity.enabled != first.enabled)
        {
            self.places.insert(vec![ENABLED.to_owned()]);
        }
        let parts = |entity: &EntityData| {
            let transform = entity.transform;
            [
                ("position", transform.position.to_array()),
                ("rotation", degrees_from_rotation(transform.rotation)),
                ("scale", transform.scale.to_array()),
            ]
        };
        let firsts = parts(first);
        for entity in &entities[1..] {
            for ((part, own), (_, theirs)) in firsts.iter().zip(parts(entity)) {
                self.add_axes(part, own, &theirs);
            }
        }
    }

    fn add_axes(&mut self, part: &str, own: &[f32; 3], theirs: &[f32; 3]) {
        for (axis, (a, b)) in own.iter().zip(theirs).enumerate() {
            if a != b {
                let place = [TRANSFORM, part, &axis.to_string()].map(str::to_owned);
                self.places.insert(place.to_vec());
            }
        }
    }
}

/// The data of a component with the fields that it leaves out taken from the default of its
/// type, so that two components that differ only in what they leave out are the same.
fn with_defaults(data: &Value, kind: Option<&ComponentType>) -> Value {
    let (Some(values), Some(default)) = (
        data.as_object(),
        kind.and_then(|kind| kind.default.as_object()),
    ) else {
        return data.clone();
    };
    let mut values = values.clone();
    for (key, value) in default {
        values.entry(key.clone()).or_insert_with(|| value.clone());
    }
    Value::Object(values)
}

/// Adds to `out` the paths, under `path`, where `a` and `b` differ: the leaves that differ,
/// and a field that one has and the other does not. Numbers are compared by their value.
pub(super) fn differences(
    a: &Value,
    b: &Value,
    path: &mut Vec<String>,
    out: &mut BTreeSet<Vec<String>>,
) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for key in keys {
                path.push(key.clone());
                match (a.get(key), b.get(key)) {
                    (Some(a), Some(b)) => differences(a, b, path, out),
                    _ => {
                        out.insert(path.clone());
                    }
                }
                path.pop();
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                path.push(index.to_string());
                differences(a, b, path, out);
                path.pop();
            }
        }
        (Value::Number(a), Value::Number(b)) if a.as_f64() == b.as_f64() => {}
        _ if a != b => {
            out.insert(path.clone());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn places(a: Value, b: Value) -> Vec<Vec<String>> {
        let mut out = BTreeSet::new();
        differences(&a, &b, &mut Vec::new(), &mut out);
        out.into_iter().collect()
    }

    #[test]
    fn req_editor_124_the_leaves_that_differ_are_mixed() {
        let a = json!({ "color": [1.0, 0.5, 0.25], "intensity": 2, "look": { "size": 16 } });
        let b = json!({ "color": [1.0, 0.7, 0.25], "intensity": 2.0, "look": { "size": 12 } });
        assert_eq!(
            places(a, b),
            [vec!["color", "1"], vec!["look", "size"]]
                .map(|path| path.into_iter().map(str::to_owned).collect::<Vec<_>>())
        );
    }

    #[test]
    fn req_editor_124_a_list_of_another_length_is_mixed_whole() {
        let mixed = places(json!({ "points": [1, 2] }), json!({ "points": [1, 2, 3] }));
        assert_eq!(mixed, [vec!["points".to_owned()]]);
        let mixed = places(json!({ "a": 1 }), json!({ "b": 1 }));
        assert_eq!(mixed, [vec!["a".to_owned()], vec!["b".to_owned()]]);
    }
}
