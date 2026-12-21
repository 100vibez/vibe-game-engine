//! The field of one value of a component: by the kind that its type gives it, or else by
//! the value (REQ-EDITOR-014, REQ-EDITOR-074). A value in which the selected entities differ
//! is shown as mixed (REQ-EDITOR-124).

use std::collections::BTreeSet;

use serde_json::{Number, Value};
use vibe_scene::FieldKind;

use super::axes::{self, Letters};
use super::components::Component;
use super::drag::Rate;
use super::fields::{NumberSpec, MIXED};
use super::kinds::{self, Change};
use super::several::differences;
use super::{Fields, TextTarget};
use crate::shell::theme::check_box;
use crate::shell::theme::{self, tokens};

impl Component<'_> {
    /// The field of the value at `path`. Returns the new value and the drag it belongs to,
    /// if changed.
    pub(super) fn value(
        &self,
        fields: &mut Fields<'_>,
        ui: &mut egui::Ui,
        path: &[&str],
        value: &Value,
    ) -> Option<Change> {
        let name = self.field_name(path);
        let kind = self.kind.and_then(|kind| kind.kind_of(&path.join(".")));
        let numbers = kinds::as_numbers(value);
        let mixed = self.mixed(path);
        let elements = |count: usize| self.mixed_elements(path, count);
        match (kind, numbers) {
            (Some(FieldKind::Choice { choices }), _) => {
                kinds::choice(ui, &name, value, choices, mixed)
            }
            (Some(FieldKind::Entity), _) => kinds::entity(fields, ui, &name, value, mixed),
            (Some(FieldKind::Asset { extensions }), _) => {
                kinds::asset(fields, ui, &name, value, extensions, mixed)
            }
            (Some(FieldKind::Vector), Some(items)) => {
                let mut spec = NumberSpec::new(self.rate(path, false));
                spec.has_unit = self.kind.and_then(|k| k.unit_of(&path.join("."))).is_some();
                vector(fields, ui, &name, &items, &spec, &elements(items.len()))
            }
            (Some(FieldKind::Colour), Some(items)) => {
                let edit = axes::colour(
                    fields,
                    ui,
                    &name,
                    &items,
                    &elements(items.len()),
                    self.outside_bytes(path),
                )?;
                self.set_colour(fields, path, edit);
                None
            }
            (Some(FieldKind::Numbers), Some(items)) => {
                let whole = kinds::is_whole(value);
                let mixed = elements(items.len());
                let rate = self.rate(path, whole);
                let change = kinds::numbers(fields, ui, &name, &items, (&mixed, whole, rate))?;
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
        let mixed = self.mixed(path);
        match value {
            Value::Bool(flag) => {
                let mut flag = *flag;
                let response = check_box(ui, &mut flag, name, mixed);
                response.changed().then_some((Value::Bool(flag), None))
            }
            Value::Number(number) => {
                let whole = number.is_i64() || number.is_u64();
                let spec = NumberSpec::new(self.rate(path, whole)).mixed(mixed);
                let (number, drag) = number_field(fields, ui, number, name, &spec)?;
                Some((Value::Number(number), drag))
            }
            Value::String(text) => {
                self.text(fields, ui, path, name, if mixed { "" } else { text }, mixed);
                None
            }
            Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_number) => {
                let numbers: Vec<f64> = items.iter().filter_map(Value::as_f64).collect();
                let whole = items.iter().all(|item| item.is_i64() || item.is_u64());
                let mut spec = NumberSpec::new(self.rate(path, whole));
                spec.has_unit = self.kind.and_then(|k| k.unit_of(&path.join("."))).is_some();
                if whole {
                    spec.decimals = Some(0);
                }
                let elements = self.mixed_elements(path, numbers.len());
                let change = vector(fields, ui, name, &numbers, &spec, &elements)?;
                Some(kinds::keep_whole(value, change))
            }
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
        mixed: bool,
    ) {
        let id = ui.make_persistent_id(("text", path));
        let target = TextTarget::Component {
            entities: fields.targets.clone(),
            component: self.name.to_string(),
            path: path.iter().map(|key| (*key).to_owned()).collect(),
        };
        let hint = mixed.then_some(MIXED);
        fields
            .text_field_with(ui, id, text, target, hint)
            .accessible_name(name);
    }
}

/// A row of number fields with letters at their left: X, Y, Z and W for a list of two to
/// four, else numbers from 1.
pub(super) fn vector(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
    spec: &NumberSpec,
    mixed: &[bool],
) -> Option<Change> {
    let letters = if (2..=4).contains(&items.len()) {
        Letters::Axes
    } else {
        Letters::Numbers
    };
    let mut values = items.to_vec();
    let (_, change) = axes::vector(fields, ui, name, &mut values, spec, letters, mixed)?;
    Some((numbers_value(values), change.drag))
}

/// Space for built-in unit labels up to cd/m², in points.
const UNIT_WIDTH: f32 = 38.0;

/// The field of a value whose row has a unit: the field, then the unit in the colour of
/// labels at the end of the row.
pub(super) fn with_unit<R>(
    ui: &mut egui::Ui,
    unit: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    // Independent of the visible rows, even while filtering or scrolling.
    let width = ui.available_width() - UNIT_WIDTH - tokens::SPACE_6;
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let size = egui::vec2(width.max(0.0), tokens::ROW_HEIGHT);
    let inner = ui.allocate_ui_with_layout(size, layout, add).inner;
    if !unit.is_empty() {
        ui.add_space(tokens::SPACE_6 - ui.spacing().item_spacing.x);
        let text = egui::RichText::new(unit)
            .size(theme::BODY_SIZE)
            .color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(text).truncate());
    }
    inner
}

/// The change of a number by a drag on the name of its row, at `rate`. A whole number stays
/// whole.
pub(super) fn drag_number(
    fields: &mut Fields<'_>,
    ui: &egui::Ui,
    label: &egui::Response,
    value: &Value,
    (rate, mixed): (Rate, bool),
) -> Option<Change> {
    let whole = value.is_i64() || value.is_u64();
    let mut number = if mixed { 0.0 } else { value.as_f64()? };
    let change = fields.drag_by(ui, label, &mut number, &NumberSpec::new(rate))?;
    #[allow(clippy::cast_possible_truncation)]
    let new = if whole {
        Value::from(number.round() as i64)
    } else {
        Value::from(number)
    };
    Some((new, change.drag))
}

/// Whether two values are the same, numbers by their value: `1` is `1.0`.
pub(super) fn same(a: &Value, b: &Value) -> bool {
    let mut found = BTreeSet::new();
    differences(a, b, &mut Vec::new(), &mut found);
    found.is_empty()
}

fn numbers_value(items: impl IntoIterator<Item = f64>) -> Value {
    Value::Array(items.into_iter().map(Value::from).collect())
}

/// A field for a number of a component, as `spec` says. A whole number stays a whole number.
fn number_field(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    number: &Number,
    name: &str,
    spec: &NumberSpec,
) -> Option<(Number, Option<uuid::Uuid>)> {
    if let Some(mut whole) = number.as_i64() {
        let change = fields.number_with(ui, &mut whole, spec, name)?;
        return Some((Number::from(whole), change.drag));
    }
    if let Some(mut whole) = number.as_u64() {
        let change = fields.number_with(ui, &mut whole, spec, name)?;
        return Some((Number::from(whole), change.drag));
    }
    let mut real = number.as_f64().unwrap_or_default();
    let change = fields.number_with(ui, &mut real, spec, name)?;
    Some((Number::from_f64(real)?, change.drag))
}
