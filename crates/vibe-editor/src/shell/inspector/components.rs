//! The component sections of the Inspector: one per component, with a row per value.

use serde_json::{Number, Value};
use uuid::Uuid;
use vibe_scene::{ComponentData, EntityData};

use crate::session::NewComponent;

use super::{physics, Action, Fields, TextTarget};

/// How much a number field of a component changes per point of drag.
const NUMBER_SPEED: f64 = 0.1;
/// How much a whole-number field changes per point of drag.
const WHOLE_NUMBER_SPEED: f64 = 0.25;

/// Draws a section for each component of `entity`, in alphabetical order.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: &EntityData) {
    let mut names: Vec<&String> = entity.components.keys().collect();
    names.sort();
    for name in names {
        let data = &entity.components[name];
        egui::CollapsingHeader::new(name.as_str())
            .id_salt(("component", name))
            .default_open(true)
            .show(ui, |ui| {
                let component = Component {
                    entity: entity.id,
                    name,
                    data,
                };
                component.show(fields, ui);
                component.remove_button(fields, ui);
            });
    }
}

/// The Add Component menu: one item for each component in `addable`. Disabled when the
/// entity has every component that can be added.
pub(super) fn add_menu(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    entity: Uuid,
    addable: &[NewComponent],
) {
    ui.separator();
    let mut chosen = None;
    ui.add_enabled_ui(!addable.is_empty(), |ui| {
        ui.menu_button("Add Component", |ui| chosen = clicked_item(ui, addable));
    });
    if let Some(component) = chosen {
        fields.actions.push(Action::AddComponent(entity, component));
    }
}

/// Draws the items of the Add Component menu and returns the one that was clicked.
fn clicked_item(ui: &mut egui::Ui, addable: &[NewComponent]) -> Option<NewComponent> {
    let clicked = |component: &&NewComponent| ui.button(component.name()).clicked();
    // Every item is drawn: `filter` runs for all of them before the last is taken.
    addable.iter().filter(clicked).last().copied()
}

/// One component of the entity being shown.
pub(super) struct Component<'a> {
    entity: Uuid,
    name: &'a str,
    pub(super) data: &'a ComponentData,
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
            .show(ui, |ui| {
                for (key, value) in values {
                    self.row(fields, ui, key, value);
                    ui.end_row();
                }
            });
    }

    /// The name of one value and its field. A change becomes an action.
    pub(super) fn row(&self, fields: &mut Fields<'_>, ui: &mut egui::Ui, key: &str, value: &Value) {
        ui.label(key);
        if let Some((new_value, drag)) = self.value(fields, ui, key, value) {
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

    /// The field of one value. Returns the new value and the drag it belongs to, if changed.
    fn value(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        key: &str,
        value: &Value,
    ) -> Option<(Value, Option<Uuid>)> {
        let name = format!("{} {key}", self.name);
        match value {
            Value::Bool(flag) => {
                let mut flag = *flag;
                let response = ui.checkbox(&mut flag, "").accessible_name(name);
                response.changed().then_some((Value::Bool(flag), None))
            }
            Value::Number(number) => {
                let (number, drag) = number_field(fields, ui, number, &name)?;
                Some((Value::Number(number), drag))
            }
            Value::String(text) => {
                let id = ui.make_persistent_id(("text", key));
                let target = TextTarget::Component {
                    entity: self.entity,
                    component: self.name.to_string(),
                    key: key.to_string(),
                };
                fields
                    .text_field(ui, id, text, target)
                    .accessible_name(name);
                None
            }
            Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_number) => {
                number_row(fields, ui, items, &name)
            }
            other => {
                ui.monospace(other.to_string());
                None
            }
        }
    }
}

/// A row of number fields, one per element of a list of numbers.
fn number_row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    items: &[Value],
    name: &str,
) -> Option<(Value, Option<Uuid>)> {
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
