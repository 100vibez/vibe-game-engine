//! The component sections of the Inspector: one per component, with a row per value.
//!
//! A component whose type the editor knows (REQ-EDITOR-073) shows every field of the type,
//! with the default for one that the scene leaves out, and the field that fits its kind
//! (REQ-EDITOR-074). The values of another component are shown by what they are. Names are
//! written as words (REQ-EDITOR-120).

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use uuid::Uuid;
use vibe_scene::{ComponentData, ComponentType, FieldKind};

use super::drag::Rate;
use super::section::{section, Choice, Header, Menu};
use super::several::View;
use super::words::words;
use super::{mesh, physics, values, Action, Fields};
use crate::shell::icons;
use crate::shell::theme::tokens;

/// Draws a section for each component shown, in alphabetical order.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, view: &View) {
    let mut names: Vec<&String> = view.shown.components.keys().collect();
    names.sort();
    let session = fields.session;
    for name in names {
        let component = Component {
            entity: view.shown.id,
            name,
            data: &view.shown.components[name],
            kind: session.component_type(name),
            view,
        };
        component.section(fields, ui);
    }
}

/// The icon of a component and the colour of its kind (`docs/editor/design.md`, "Icons").
pub(super) fn component_icon(name: &str) -> (char, egui::Color32) {
    match name {
        "Mesh" => (icons::MESH, tokens::KIND_MESH),
        "Material" => (icons::MATERIAL, tokens::KIND_MATERIAL),
        "Collider" | "Collider2d" | "TileColliders" | "OneWay" => {
            (icons::COLLIDER, tokens::STATE_SUCCESS)
        }
        "RigidBody" | "RigidBody2d" | "PassOneWay" => (icons::RIGID_BODY, tokens::STATE_SUCCESS),
        "Camera" | "CameraLens" | "PixelArtView" => (icons::CAMERA, tokens::KIND_CAMERA),
        "CameraExposure" => (icons::EXPOSURE, tokens::KIND_CAMERA),
        "DirectionalLight" => (icons::DIRECTIONAL_LIGHT, tokens::KIND_LIGHT),
        "PointLight" | "GlowOfLamp" => (icons::POINT_LIGHT, tokens::KIND_LIGHT),
        "SpotLight" => (icons::SPOT_LIGHT, tokens::KIND_LIGHT),
        "Skybox" => (icons::SKY, tokens::KIND_SKY),
        "AmbientLight" => (icons::AMBIENT_LIGHT, tokens::KIND_LIGHT),
        "FogSettings" => (icons::FOG, tokens::KIND_SKY),
        "SceneBouncedLight" => (icons::POINT_LIGHT, tokens::KIND_LIGHT),
        "SceneBloom" => (icons::POINT_LIGHT, tokens::KIND_CAMERA),
        "SceneGrade" => (icons::MATERIAL, tokens::KIND_CAMERA),
        "SceneSmoothing" => (icons::CAMERA, tokens::KIND_CAMERA),
        "SceneFilm" => (icons::CAMERA, tokens::KIND_CAMERA),
        "AudioSource" | "AudioListener" => (icons::AUDIO_SOURCE, tokens::KIND_SOUND),
        "CharacterController" | "CharacterController2d" => {
            (icons::CHARACTER, tokens::KIND_CHARACTER)
        }
        "Sprite" | "SpriteAnimation" => (icons::TEXTURE, tokens::KIND_TEXTURE),
        "TileLayer" => (icons::TILE_LAYER, tokens::KIND_TEXTURE),
        _ => (icons::SCRIPT, tokens::TEXT_SECONDARY),
    }
}

/// One component of the entities shown.
pub(super) struct Component<'a> {
    entity: Uuid,
    pub(super) name: &'a str,
    pub(super) data: &'a ComponentData,
    /// The type of the component, when the editor knows it.
    pub(super) kind: Option<&'a ComponentType>,
    view: &'a View,
}

impl<'a> Component<'a> {
    /// The component `name` of the one entity of `view`, with its data and its type.
    pub(super) fn new(
        view: &'a View,
        name: &'a str,
        data: &'a ComponentData,
        kind: Option<&'a ComponentType>,
    ) -> Self {
        Self {
            entity: view.shown.id,
            name,
            data,
            kind,
            view,
        }
    }

    /// The row of the field `key` of the type, named `label` instead of the words of the
    /// key: the value of the data, or else the default of the type.
    pub(super) fn row_named(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        key: &str,
        label: &str,
    ) {
        let Some(values) = self.data.as_json().as_object() else {
            return;
        };
        let value = self.value_of(values, key);
        self.row_with_label(fields, ui, &[key], label, &value);
    }
}

impl Component<'_> {
    /// The section of the component, when the search shows it, and what its menu does.
    fn section(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
        let title = words(self.name);
        let labels = self.labels();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        if !fields.begin_section(&title, &labels) {
            return;
        }
        let copied = fields.state.copied.as_ref();
        let (icon, colour) = component_icon(self.name);
        let header = Header {
            icon,
            colour,
            title: &title,
            menu: Menu {
                reset: self.kind.is_some(),
                copy: !self.view.is_several(),
                paste: copied.is_some_and(|(name, _)| name == self.name),
                remove: true,
            },
            link: None,
        };
        let choice = section(ui, &header, |ui| {
            self.show(fields, ui);
            if self.glows_here() {
                super::glow::note(ui, fields.session, self.entity);
            }
            if !self.view.is_several() && matches!(self.name, "Skybox" | "DirectionalLight") {
                super::alignment::buttons(fields, ui, self.name, self.entity);
            }
        });
        if let Some(choice) = choice {
            self.choose(fields, choice);
        }
    }

    /// Whether the section is the one that says whose light a glow is: that of the material,
    /// or of the mesh of an entity that has the materials of its file.
    fn glows_here(&self) -> bool {
        let has_material = self.view.shown.has_component("Material");
        let here = if has_material { "Material" } else { mesh::MESH };
        !self.view.is_several() && self.name == here
    }

    /// Does what was chosen from the menu of the section.
    fn choose(&self, fields: &mut Fields<'_>, choice: Choice) {
        let entities = fields.targets.clone();
        let name = self.name.to_owned();
        let action = match choice {
            Choice::Reset => {
                let Some(kind) = self.kind else { return };
                Action::ReplaceComponent(entities, name, ComponentData(kind.default.clone()))
            }
            Choice::Copy => {
                fields.state.copied = Some((name, self.data.clone()));
                return;
            }
            Choice::Paste => {
                let Some((_, data)) = fields.state.copied.clone() else {
                    return;
                };
                Action::ReplaceComponent(entities, name, data)
            }
            Choice::Remove => Action::RemoveComponent(entities, name),
            Choice::Select => return,
        };
        fields.actions.push(action);
    }

    /// The names of the rows of the component, as words, for the search.
    fn labels(&self) -> Vec<String> {
        let mut labels = BTreeSet::new();
        add_labels(self.data.as_json(), &mut labels);
        if let Some(kind) = self.kind {
            add_labels(&kind.default, &mut labels);
        }
        labels.into_iter().map(|key| words(&key)).collect()
    }

    fn show(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
        if self.name == physics::RIGID_BODY {
            physics::rigid_body(self, fields, ui);
            return;
        }
        let Some(values) = self.data.as_json().as_object() else {
            ui.monospace(self.data.as_json().to_string());
            return;
        };
        if self.name == physics::COLLIDER {
            physics::collider(self, fields, ui, values);
            return;
        }
        if self.name == mesh::MESH {
            mesh::show(self, fields, ui, values);
            return;
        }
        for key in self.keys(values) {
            let value = self.value_of(values, &key);
            self.row(fields, ui, &key, &value);
        }
    }

    /// The names of the fields to show: those of the data, and those of the type.
    fn keys(&self, values: &Map<String, Value>) -> BTreeSet<String> {
        let mut keys: BTreeSet<String> = values.keys().cloned().collect();
        let Some(kind) = self.kind else {
            return keys;
        };
        let described = kind.default.as_object().into_iter().flat_map(Map::keys);
        keys.extend(described.cloned());
        let paths = kind.fields.keys().filter(|path| !path.contains('.'));
        keys.extend(paths.cloned());
        keys
    }

    /// The value of the field `key`: that of the data, or else the default of the type.
    fn value_of(&self, values: &Map<String, Value>, key: &str) -> Value {
        let default = self.kind.and_then(|kind| kind.default.get(key));
        values.get(key).or(default).cloned().unwrap_or(Value::Null)
    }

    /// The default of the field `key`, when the type gives one.
    pub(super) fn default_of(&self, key: &str) -> Option<&Value> {
        self.kind.and_then(|kind| kind.default.get(key))
    }

    /// How a drag changes the number, or the numbers, at `path` (REQ-EDITOR-272): by the
    /// unit of the field and the size of its default, when the type gives them.
    pub(super) fn rate(&self, path: &[&str], whole: bool) -> Rate {
        let unit = self.kind.and_then(|kind| kind.unit_of(&path.join(".")));
        let default = self.kind.and_then(|kind| {
            let found = path
                .iter()
                .try_fold(&kind.default, |value, key| value.get(*key));
            found.and_then(size_of)
        });
        Rate::of_field(unit, default, whole)
    }

    /// Whether the field `key` of one of the entities differs from the default of the type.
    pub(super) fn is_changed(&self, key: &str) -> bool {
        let Some(default) = self.default_of(key) else {
            return false;
        };
        self.view.entities.iter().any(|entity| {
            let data = entity.components.get(self.name).map(ComponentData::as_json);
            let value = data.and_then(|data| data.get(key)).unwrap_or(default);
            !values::same(value, default)
        })
    }

    /// The row of one value, with the unit of the field after it when the type gives one
    /// (REQ-EDITOR-088). A change becomes an action; the menu of the name resets it.
    pub(super) fn row(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui, key: &str, value: &Value) {
        self.row_at(fields, ui, &[key], value);
    }

    /// The row of the value at `path`. A value with fields of its own, such as the look of a
    /// text, is a row with its name and then a row for each of its fields, indented.
    fn row_at(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui, path: &[&str], value: &Value) {
        let label = words(path.last().copied().unwrap_or_default());
        self.row_with_label(fields, ui, path, &label, value);
    }

    /// The row of the value at `path`, named `label`.
    pub(super) fn row_with_label(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        label: &str,
        value: &Value,
    ) {
        let joined = path.join(".");
        let kind = self.kind.and_then(|kind| kind.kind_of(&joined));
        if let (Value::Object(values), true, None) = (value, self.kind.is_some(), kind) {
            self.group(fields, ui, path, values);
            return;
        }
        let numeric = value.is_number()
            && !matches!(kind, Some(FieldKind::Choice { .. } | FieldKind::Entity));
        let unit = self.kind.and_then(|kind| kind.unit_of(&joined));
        // A unit that the name says already is not said twice: "EV100".
        let unit = unit
            .filter(|unit| *unit != label)
            .or_else(|| numeric.then_some(""));
        let top = path.len() == 1;
        let changed = top && self.is_changed(path[0]);
        let shown = fields.row(ui, label, changed, |fields, ui| match unit {
            Some(unit) => values::with_unit(ui, unit, |ui| self.value(fields, ui, path, value)),
            None => self.value(fields, ui, path, value),
        });
        let Some((mut change, row)) = shown else {
            return;
        };
        if row.reset && top {
            self.reset(fields, path[0]);
        }
        if change.is_none() && value.is_number() && kind.is_none() {
            let whole = value.is_i64() || value.is_u64();
            let rate = self.rate(path, whole);
            let mixed = self.mixed(path);
            change = values::drag_number(fields, ui, &row.label, value, (rate, mixed));
        }
        if let Some((new_value, drag)) = change {
            self.set_at(fields, path, new_value, drag);
        }
    }

    /// The row of the name of a value with fields of its own, then a row for each field.
    fn group(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        values: &Map<String, Value>,
    ) {
        let label = words(path.last().copied().unwrap_or_default());
        let changed = path.len() == 1 && self.is_changed(path[0]);
        if let Some(((), row)) = fields.row(ui, &label, changed, |_, _| ()) {
            if row.reset && path.len() == 1 {
                self.reset(fields, path[0]);
            }
        }
        fields.indent += 1;
        for (key, inner) in values {
            let inner_path: Vec<&str> = path.iter().copied().chain([key.as_str()]).collect();
            self.row_at(fields, ui, &inner_path, inner);
        }
        fields.indent -= 1;
    }

    /// Changes the value at `path` of the component and leaves the others as they are.
    fn set_at(&self, fields: &mut Fields<'_>, path: &[&str], value: Value, drag: Option<Uuid>) {
        let mut data = self.data.as_json().clone();
        let default = self.kind.map(|kind| &kind.default);
        let path: Vec<String> = path.iter().map(|key| (*key).to_owned()).collect();
        super::patch::set_at(&mut data, default, &path, value);
        self.replace(fields, data, drag);
    }

    /// A byte value cannot describe the selection if any entity is outside its range.
    pub(super) fn outside_bytes(&self, path: &[&str]) -> bool {
        self.view.entities.iter().any(|e| {
            let Some(data) = e.components.get(self.name) else {
                return false;
            };
            path.iter()
                .try_fold(data.as_json(), |data, k| data.get(*k))
                .and_then(Value::as_array)
                .is_some_and(|parts| {
                    parts
                        .iter()
                        .filter_map(Value::as_f64)
                        .any(|p| !(0.0..=1.0).contains(&p))
                })
        })
    }

    /// A mixed colour can be set to the first entity's colour. Use the submitted
    /// channels, not a diff against that entity, to patch every selected entity.
    pub(super) fn set_colour(
        &self,
        fields: &mut Fields<'_>,
        path: &[&str],
        edit: super::colour::Edit,
    ) {
        let drag = edit.drag;
        if fields.one().is_some() {
            self.set_at(fields, path, Value::from(edit.parts), drag);
            return;
        }
        let places = edit
            .parts
            .iter()
            .enumerate()
            .filter(|(i, _)| edit.changed[*i])
            .map(|(i, v)| {
                let mut keys: Vec<_> = path.iter().map(|k| k.to_string()).collect();
                keys.push(i.to_string());
                (keys, Value::from(*v))
            })
            .collect();
        fields.actions.push(Action::PatchComponent {
            entities: fields.targets.clone(),
            component: self.name.to_string(),
            places,
            drag,
        });
    }

    /// The field `key` of the component of each entity shown, or `None` where the data
    /// leaves it out.
    pub(super) fn each<'b>(&'b self, key: &'b str) -> impl Iterator<Item = Option<&'b Value>> {
        self.view.entities.iter().map(move |entity| {
            let data = entity.components.get(self.name).map(ComponentData::as_json);
            data.and_then(|data| data.get(key))
        })
    }

    /// Whether the selected entities differ in the field at `path`.
    pub(super) fn mixed(&self, path: &[&str]) -> bool {
        self.view.is_several() && self.view.mixed.component(self.name, path)
    }

    /// Whether the entities differ in having the field at `path`, not only inside it.
    pub(super) fn mixed_exactly(&self, path: &[&str]) -> bool {
        self.view.is_several() && self.view.mixed.exactly(self.name, path)
    }

    /// For each of `count` elements of the list at `path`, whether the entities differ in it.
    pub(super) fn mixed_elements(&self, path: &[&str], count: usize) -> Vec<bool> {
        self.view.mixed.elements(self.name, path, count)
    }

    /// Puts the field `key` of each entity back to the default of the type.
    pub(super) fn reset(&self, fields: &mut Fields<'_>, key: &str) {
        let Some(default) = self.default_of(key) else {
            return;
        };
        fields.actions.push(Action::SetField {
            entities: fields.targets.clone(),
            component: self.name.to_owned(),
            key: key.to_owned(),
            value: default.clone(),
        });
    }

    /// Changes one value of the component and leaves the others as they are.
    pub(super) fn set(&self, fields: &mut Fields<'_>, key: &str, value: Value, drag: Option<Uuid>) {
        let mut data = self.data.clone();
        data.set(key, value);
        self.replace(fields, data.0, drag);
    }

    /// Changes the data of the component: of the one entity, or what changed in it of each
    /// of several (ADR-0066).
    pub(super) fn replace(&self, fields: &mut Fields<'_>, data: Value, drag: Option<Uuid>) {
        let component = self.name.to_string();
        let action = match fields.one() {
            Some(_) => Action::SetComponent(self.entity, component, ComponentData(data), drag),
            None => Action::PatchComponent {
                entities: fields.targets.clone(),
                component,
                places: super::patch::changes(self.data.as_json(), &data),
                drag,
            },
        };
        fields.actions.push(action);
    }

    /// The name of the field at `path` for assistive technology: the component and the
    /// path, in words.
    pub(super) fn field_name(&self, path: &[&str]) -> String {
        let path: Vec<String> = path.iter().map(|key| words(key)).collect();
        format!("{} {}", words(self.name), path.join(" "))
    }
}

/// The size of a number, or of the largest of a list of numbers.
fn size_of(value: &Value) -> Option<f64> {
    match value {
        Value::Array(items) => items.iter().filter_map(size_of).reduce(f64::max),
        other => other.as_f64().map(f64::abs),
    }
}

/// Adds the names of the fields of `value`, and of the fields inside them.
fn add_labels(value: &Value, labels: &mut BTreeSet<String>) {
    let Some(values) = value.as_object() else {
        return;
    };
    for (key, inner) in values {
        labels.insert(key.clone());
        add_labels(inner, labels);
    }
}
