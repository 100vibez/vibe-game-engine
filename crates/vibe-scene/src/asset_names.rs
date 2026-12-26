//! The names of assets in a scene: which values they are, so that a tool can read and change
//! them and leaves every other text alone (REQ-EDITOR-299).

use serde_json::Value;

use crate::component_types::{ComponentType, ComponentTypes, FieldKind};
use crate::{ComponentData, InstanceData, SceneDocument};

/// A name of an asset in a scene.
pub struct NameInScene<'a> {
    /// The entity that has it, by its name in the scene.
    pub entity: &'a str,
    /// Where it is in the text of the scene: the names of the fields and the places in the
    /// lists, from the outside in, such as `entities`, `3`, `components`, `Sprite`, `picture`.
    pub place: &'a [String],
    /// The name: a path, or an identity. It is never empty.
    pub name: &'a mut String,
}

impl SceneDocument {
    /// Gives each name of an asset in the scene to `visit`, which can change it: the scenes of
    /// the instances, and the fields that `types` declares as assets ([`FieldKind::Asset`]), in
    /// the components and in the changes of the instances.
    ///
    /// A field that no type declares is not visited, whatever its text is.
    ///
    /// ```
    /// use vibe_scene::{ComponentRegistry, SceneBuilderExt, SceneDocument};
    ///
    /// let mut scene = SceneDocument::new("Room");
    /// scene.spawn("Crate").mesh_asset("models/crate.glb").build();
    /// let types = ComponentRegistry::with_builtins().component_types();
    /// scene.visit_asset_names(&types, &mut |found| {
    ///     assert_eq!(found.entity, "Crate");
    ///     *found.name = "models/box.glb".to_owned();
    /// });
    /// assert!(scene.to_json().expect("the text").contains("models/box.glb"));
    /// ```
    pub fn visit_asset_names(
        &mut self,
        types: &ComponentTypes,
        visit: &mut dyn FnMut(NameInScene<'_>),
    ) {
        for (index, entity) in self.entities.iter_mut().enumerate() {
            let mut walk = Walk {
                types,
                entity: &entity.name,
                place: vec!["entities".to_owned(), index.to_string()],
                visit,
            };
            walk.inside("components", |walk| walk.components(&mut entity.components));
            let Some(instance) = &mut entity.instance else {
                continue;
            };
            walk.inside("instance", |walk| walk.instance(instance));
        }
    }
}

/// A walk through one entity.
struct Walk<'a> {
    types: &'a ComponentTypes,
    entity: &'a str,
    place: Vec<String>,
    visit: &'a mut dyn FnMut(NameInScene<'_>),
}

impl Walk<'_> {
    fn inside(&mut self, field: &str, walk: impl FnOnce(&mut Self)) {
        self.place.push(field.to_owned());
        walk(self);
        self.place.pop();
    }

    fn instance(&mut self, instance: &mut InstanceData) {
        self.inside("scene", |walk| walk.name(&mut instance.scene));
        for (index, changes) in instance.overrides.iter_mut().enumerate() {
            let depth = self.place.len();
            self.place
                .extend(["overrides".to_owned(), index.to_string()]);
            self.inside("set", |walk| walk.components(&mut changes.set));
            self.inside("add", |walk| walk.components(&mut changes.add));
            self.place.truncate(depth);
        }
    }

    fn components<'c>(
        &mut self,
        components: impl IntoIterator<Item = (&'c String, &'c mut ComponentData)>,
    ) {
        for (name, data) in components {
            let types = self.types;
            if let Some(kind) = types.get(name) {
                self.inside(name, |walk| walk.fields(kind, data.as_json_mut()));
            }
        }
    }

    fn fields(&mut self, kind: &ComponentType, data: &mut Value) {
        for (path, field) in &kind.fields {
            if !matches!(field, FieldKind::Asset { .. }) {
                continue;
            }
            let found = path
                .split('.')
                .try_fold(&mut *data, |data, field| data.get_mut(field));
            let Some(Value::String(name)) = found else {
                continue;
            };
            let depth = self.place.len();
            self.place.extend(path.split('.').map(str::to_owned));
            self.name(name);
            self.place.truncate(depth);
        }
    }

    fn name(&mut self, name: &mut String) {
        if name.trim().is_empty() {
            return;
        }
        (self.visit)(NameInScene {
            entity: self.entity,
            place: &self.place,
            name,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;
    use uuid::Uuid;

    use super::*;
    use crate::{EntityData, OverrideData};

    fn types() -> ComponentTypes {
        let asset = |name: &str, path: &str| {
            ComponentType::new(name, json!({})).field(path, FieldKind::asset(&["any"]))
        };
        ComponentTypes::new([
            asset("Sprite", "picture"),
            asset("Mesh", "source.Asset"),
            asset("Shop", "sign"),
        ])
    }

    fn data(value: Value) -> ComponentData {
        ComponentData(value)
    }

    /// Criterion 1: each place that holds a name of an asset is visited, with its place in the
    /// text, and no other text is, also when it is a path of an asset.
    #[test]
    fn req_editor_299_the_names_of_assets_are_visited_and_no_other_text() {
        let mut thing = EntityData::with_id(Uuid::new_v4(), "a.png");
        let components = [
            ("Sprite", json!({ "picture": "a.png", "note": "a.png" })),
            ("Mesh", json!({ "source": { "Asset": "a.glb" } })),
            ("Shop", json!({ "sign": null })),
            ("Other", json!({ "picture": "a.png" })),
        ];
        for (name, value) in components {
            thing.components.insert(name.to_owned(), data(value));
        }
        let mut cube = EntityData::with_id(Uuid::new_v4(), "Cube");
        let primitive = json!({ "source": { "Primitive": "Cube" } });
        cube.components.insert("Mesh".to_owned(), data(primitive));
        let set = |name: &str, value| BTreeMap::from([(name.to_owned(), data(value))]);
        let mut place = EntityData::with_id(Uuid::new_v4(), "Place").with_instance("room.vscene");
        let changes = OverrideData {
            name: Some("a.png".to_owned()),
            set: set("Sprite", json!({ "picture": "b.png" })),
            add: set("Shop", json!({ "sign": "c.png" })),
            ..OverrideData::of(&[Uuid::new_v4()])
        };
        place.instance.as_mut().expect("one").overrides = vec![changes];
        let mut scene = SceneDocument::new("a.png");
        scene.entities = vec![thing, cube, place];

        let mut found = Vec::new();
        scene.visit_asset_names(&types(), &mut |name| {
            found.push((name.place.join("/"), name.entity.to_owned()));
            name.name.push('!');
        });

        let expected = [
            ("entities/0/components/Mesh/source/Asset", "a.png"),
            ("entities/0/components/Sprite/picture", "a.png"),
            ("entities/2/instance/overrides/0/add/Shop/sign", "Place"),
            (
                "entities/2/instance/overrides/0/set/Sprite/picture",
                "Place",
            ),
            ("entities/2/instance/scene", "Place"),
        ];
        let expected = expected.map(|(place, entity)| (place.to_owned(), entity.to_owned()));
        found.sort();
        assert_eq!(found, expected);
        let value = serde_json::to_value(&scene).expect("the scene");
        for (place, _) in &found {
            let name = value.pointer(&format!("/{place}")).and_then(Value::as_str);
            assert!(name.is_some_and(|name| name.ends_with('!')), "{place}");
        }
        assert_eq!(value.to_string().matches('!').count(), found.len());
    }
}
