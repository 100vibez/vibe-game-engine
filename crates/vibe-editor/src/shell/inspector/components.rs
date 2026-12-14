//! The component sections of the Inspector: one per component, with a row per value.
//!
//! A component whose type the editor knows (REQ-EDITOR-073) shows every field of the type,
//! with the default for one that the scene leaves out, and the field that fits its kind
//! (REQ-EDITOR-074). The values of another component are shown by what they are.

use std::collections::BTreeSet;

use serde_json::{Map, Number, Value};
use uuid::Uuid;
use vibe_scene::{ComponentData, ComponentType, EntityData, FieldKind};

use super::kinds::{self, Change};
use super::{physics, Action, Addable, Fields, TextTarget};

/// How much a number field of a component changes per point of drag.
const NUMBER_SPEED: f64 = 0.1;
/// How much a whole-number field changes per point of drag.
const WHOLE_NUMBER_SPEED: f64 = 0.25;
/// The widest that the name of a field is drawn, in points.
const LABEL_WIDTH: f32 = 112.0;

/// Draws a section for each component of `entity`, in alphabetical order.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    let mut names: Vec<&String> = entity.components.keys().collect();
    names.sort();
    let session = fields.session;
    for name in names {
        let data = &entity.components[name];
        let (glyph, colour) = component_icon(name);
        let id = ui.make_persistent_id(("component", name));
        crate::shell::proto::section(ui, id, glyph, colour, name, |ui| {
            let component = Component {
                entity: entity.id,
                name,
                data,
                kind: session.component_type(name),
            };
            component.show(fields, ui);
            let _ = &component;
        });
    }
}

/// PROTOTYPE (#661): the icon of a component section.
fn component_icon(name: &str) -> (char, egui::Color32) {
    use crate::shell::theme::{self, ic};
    match name {
        "Mesh" => (ic::MESH, theme::hex_pub(0x7FB0FF)),
        "Material" => (ic::MATERIAL, theme::hex_pub(0xE88BC4)),
        "Collider" => (ic::COLLIDER, theme::OK),
        "RigidBody" => (ic::RIGID_BODY, theme::OK),
        "Camera" => (ic::CAMERA, theme::hex_pub(0xB48CF0)),
        "DirectionalLight" => (ic::DIRECTIONAL_LIGHT, theme::WARN),
        "Skybox" => (ic::SKY, theme::hex_pub(0x6CC4E8)),
        _ => (ic::SCRIPT, theme::TEXT_2),
    }
}

/// The Add Component menu: the built-in components that the entity lacks, then those that
/// the game describes. Disabled when there is none.
pub(super) fn add_menu(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    entity: Uuid,
    addable: &Addable,
) {
    ui.add_space(10.0);
    let mut chosen = None;
    let any = !addable.built_in.is_empty() || !addable.game.is_empty();
    ui.add_enabled_ui(any, |ui| {
        use crate::shell::theme;
        let text = theme::icon_text(
            theme::ic::ADD,
            "Add Component",
            12.5,
            theme::TEXT_2,
            theme::TEXT,
        );
        let button = egui::Button::new(text)
            .min_size(egui::vec2(ui.available_width() - 20.0, 28.0))
            .fill(crate::shell::theme::BG_RAISED);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
                chosen = clicked_item(ui, entity, addable);
            });
        });
    });
    fields.actions.extend(chosen);
}

/// Draws the items of the Add Component menu and returns the action of the one clicked.
fn clicked_item(ui: &mut egui::Ui, entity: Uuid, addable: &Addable) -> Option<Action> {
    let mut chosen = None;
    for component in &addable.built_in {
        if ui.button(component.name()).clicked() {
            chosen = Some(Action::AddComponent(entity, *component));
        }
    }
    if !addable.built_in.is_empty() && !addable.game.is_empty() {
        ui.separator();
    }
    for name in &addable.game {
        if ui.button(name).clicked() {
            chosen = Some(Action::AddGameComponent(entity, name.clone()));
        }
    }
    chosen
}

/// One component of the entity being shown.
pub(super) struct Component<'a> {
    entity: Uuid,
    name: &'a str,
    pub(super) data: &'a ComponentData,
    /// The type of the component, when the editor knows it.
    kind: Option<&'a ComponentType>,
}

impl Component<'_> {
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
        egui::Grid::new(("component_values", self.name))
            .num_columns(2)
            .spacing([8.0, 4.0])
            .min_row_height(24.0)
            .show(ui, |ui| {
                for key in self.keys(values) {
                    let value = self.value_of(values, &key);
                    self.row(fields, ui, &key, &value);
                    ui.end_row();
                }
            });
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

    /// The name of one value and its field. A change becomes an action.
    pub(super) fn row(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui, key: &str, value: &Value) {
        label(ui, key);
        if let Some((new_value, drag)) = self.value(fields, ui, &[key], value) {
            self.set(fields, key, new_value, drag);
        }
    }

    /// Changes one value of the component and leaves the others as they are.
    pub(super) fn set(&self, fields: &mut Fields<'_>, key: &str, value: Value, drag: Option<Uuid>) {
        let mut data = self.data.clone();
        data.set(key, value);
        self.replace(fields, data.0, drag);
    }

    /// Changes the whole data of the component.
    pub(super) fn replace(&self, fields: &mut Fields<'_>, data: Value, drag: Option<Uuid>) {
        let name = self.name.to_string();
        let action = Action::SetComponent(self.entity, name, ComponentData(data), drag);
        fields.actions.push(action);
    }

    /// The button that removes the component, named after it for a screen reader.
    fn remove_button(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
        let button = ui.small_button("Remove");
        if button
            .accessible_name(format!("Remove {}", self.name))
            .clicked()
        {
            let action = Action::RemoveComponent(self.entity, self.name.to_string());
            fields.actions.push(action);
        }
    }

    /// The field of the value at `path`: by the kind that the type gives it, or else by the
    /// value. Returns the new value and the drag it belongs to, if changed.
    fn value(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        value: &Value,
    ) -> Option<Change> {
        let name = format!("{} {}", self.name, path.join(" "));
        let kind = self.kind.and_then(|kind| kind.kind_of(&path.join(".")));
        let numbers = kinds::as_numbers(value);
        match (kind, numbers) {
            (Some(FieldKind::Choice { choices }), _) => kinds::choice(ui, &name, value, choices),
            (Some(FieldKind::Entity), _) => kinds::entity(fields, ui, &name, value),
            (Some(FieldKind::Asset { extensions }), _) => {
                kinds::asset(fields, ui, &name, value, extensions)
            }
            (Some(FieldKind::Vector), Some(items)) => kinds::vector(fields, ui, &name, &items),
            (Some(FieldKind::Colour), Some(items)) => kinds::colour(fields, ui, &name, &items),
            (Some(FieldKind::Numbers), Some(items)) => {
                let change = kinds::numbers(fields, ui, &name, &items)?;
                Some(kinds::keep_whole(value, change))
            }
            _ => self.by_value(fields, ui, path, &name, value),
        }
    }

    /// The field of a value whose kind the type does not give.
    fn by_value(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        name: &str,
        value: &Value,
    ) -> Option<Change> {
        match value {
            Value::Bool(flag) => {
                let mut flag = *flag;
                let response = ui.checkbox(&mut flag, "").accessible_name(name);
                response.changed().then_some((Value::Bool(flag), None))
            }
            Value::Number(number) => {
                let (number, drag) = number_field(fields, ui, number, name)?;
                Some((Value::Number(number), drag))
            }
            Value::String(text) => {
                self.text(fields, ui, path, name, text);
                None
            }
            Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_number) => {
                number_row(fields, ui, items, name)
            }
            Value::Object(values) if self.kind.is_some() => self.nested(fields, ui, path, values),
            other => {
                ui.monospace(other.to_string());
                None
            }
        }
    }

    /// A text field, whose text is applied when it loses the focus.
    fn text(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        name: &str,
        text: &str,
    ) {
        let id = ui.make_persistent_id(("text", path));
        let target = TextTarget::Component {
            entity: self.entity,
            component: self.name.to_string(),
            path: path.iter().map(|key| (*key).to_owned()).collect(),
        };
        fields
            .text_field(ui, id, text, target)
            .accessible_name(name);
    }

    /// The fields of a value that has fields of its own, such as the look of a text. A
    /// change gives the whole value with that one field changed.
    fn nested(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        values: &Map<String, Value>,
    ) -> Option<Change> {
        let mut change = None;
        // Rows of their own and not a grid: a grid keeps the height of a row from the frame
        // before, and a colour that goes on in a second line would cover the next row.
        ui.vertical(|ui| {
            for key in values.keys() {
                let row = ui.horizontal(|ui| self.nested_row(fields, ui, path, key, values));
                change = row.inner.or(change.take());
            }
        });
        change
    }

    /// The name and the field of the field `key` of `values`. A change gives all of
    /// `values`, with that one changed.
    fn nested_row(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        key: &str,
        values: &Map<String, Value>,
    ) -> Option<Change> {
        label(ui, key);
        let inner: Vec<&str> = path.iter().copied().chain([key]).collect();
        let (value, drag) = self.value(fields, ui, &inner, &values[key])?;
        let mut values = values.clone();
        values.insert(key.to_owned(), value);
        Some((Value::Object(values), drag))
    }
}

/// The name of a field. A long name is cut short, so that the fields keep their room in a
/// narrow pane; the whole name is shown when the pointer is over it.
pub(super) fn label(ui: &mut egui::Ui, key: &str) {
    let mut words = String::new();
    for (i, word) in key.split('_').enumerate() {
        if i > 0 {
            words.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            words.extend(first.to_uppercase());
            words.push_str(chars.as_str());
        }
    }
    ui.scope(|ui| {
        ui.set_width(LABEL_WIDTH);
        let text = egui::RichText::new(words).color(crate::shell::theme::TEXT_2);
        ui.add(egui::Label::new(text).truncate());
    });
}

/// A row of number fields, one per element of a list of numbers.
fn number_row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    items: &[Value],
    name: &str,
) -> Option<Change> {
    let mut change = None;
    ui.horizontal(|ui| {
        for (index, item) in items.iter().enumerate() {
            let Value::Number(number) = item else {
                continue;
            };
            let element = format!("{name} {}", index + 1);
            if let Some((number, drag)) = number_field(fields, ui, number, &element) {
                let mut items = items.to_vec();
                items[index] = Value::Number(number);
                change = Some((Value::Array(items), drag));
            }
        }
    });
    change
}

/// A field for a number of a component. A whole number stays a whole number.
fn number_field(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    number: &Number,
    name: &str,
) -> Option<(Number, Option<Uuid>)> {
    if let Some(mut whole) = number.as_i64() {
        let change = fields.number(ui, &mut whole, WHOLE_NUMBER_SPEED, name)?;
        return Some((Number::from(whole), change.drag));
    }
    if let Some(mut whole) = number.as_u64() {
        let change = fields.number(ui, &mut whole, WHOLE_NUMBER_SPEED, name)?;
        return Some((Number::from(whole), change.drag));
    }
    let mut real = number.as_f64().unwrap_or_default();
    let change = fields.number(ui, &mut real, NUMBER_SPEED, name)?;
    Some((Number::from_f64(real)?, change.drag))
}
