//! The fields of the kinds of values that a component type describes (REQ-EDITOR-074 to
//! REQ-EDITOR-076): choices, vectors, colours, lists of numbers, entities and assets.
//!
//! Each function draws the field of one value and returns the new value and the drag that
//! it belongs to, when the user changed it.

use std::ops::RangeInclusive;

use serde_json::Value;
use uuid::Uuid;

use super::Fields;

/// A new value, and the drag that it belongs to.
pub(super) type Change = (Value, Option<Uuid>);

/// How much a number of a vector or a list changes per point of drag.
const NUMBER_SPEED: f64 = 0.1;
/// How much a part of a colour changes per point of drag.
const COLOUR_SPEED: f64 = 0.01;
/// The values that a part of a colour can be set to.
const COLOUR_RANGE: RangeInclusive<f64> = 0.0..=1.0;
/// The names of the numbers of a vector.
const AXES: [&str; 4] = ["X", "Y", "Z", "W"];
/// The names of the parts of a colour.
const PARTS: [&str; 4] = ["R", "G", "B", "A"];
/// What a list shows for no entity and no asset.
const NONE: &str = "None";

/// A list of the texts `choices`, which shows the current one.
pub(super) fn choice(
    ui: &mut egui::Ui,
    name: &str,
    current: &Value,
    choices: &[String],
) -> Option<Change> {
    let shown = current
        .as_str()
        .map_or_else(|| current.to_string(), str::to_owned);
    let chosen = list(ui, name, &shown, choices)?;
    Some((Value::from(choices[chosen].as_str()), None))
}

/// A list to choose one of `items` from, which shows `current`. Returns the place of the
/// item that was clicked, unless it is the current one.
pub(super) fn list(
    ui: &mut egui::Ui,
    name: &str,
    current: &str,
    items: &[String],
) -> Option<usize> {
    list_of(ui, name, current, || items.to_vec()).map(|(index, _)| index)
}

/// A [`list`] whose items are found only while it is open. Returns the place and the text
/// of the item that was clicked.
fn list_of(
    ui: &mut egui::Ui,
    name: &str,
    current: &str,
    items: impl FnOnce() -> Vec<String>,
) -> Option<(usize, String)> {
    let list = egui::ComboBox::from_id_salt(name)
        .selected_text(current)
        .show_ui(ui, |ui| {
            let items = items();
            let chosen = clicked(ui, current, &items)?;
            Some((chosen, items[chosen].clone()))
        });
    list.response.accessible_name(name);
    let (chosen, item) = list.inner.flatten()?;
    (item != current).then_some((chosen, item))
}

/// Draws the items of an open list and returns the place of the one that was clicked.
fn clicked(ui: &mut egui::Ui, current: &str, items: &[String]) -> Option<usize> {
    let mut chosen = None;
    for (index, item) in items.iter().enumerate() {
        if ui.selectable_label(item == current, item).clicked() {
            chosen = Some(index);
        }
    }
    chosen
}

/// A number field for each number of a vector, named X, Y, Z and W.
pub(super) fn vector(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
) -> Option<Change> {
    let names = |index: usize| {
        AXES.get(index)
            .map_or_else(|| (index + 1).to_string(), |axis| (*axis).to_owned())
    };
    let range = f64::NEG_INFINITY..=f64::INFINITY;
    wrapped(ui, |ui| {
        numbers_row(fields, ui, name, items, names, (NUMBER_SPEED, range))
    })
    .inner
}

/// A colour: a button that opens a picker, and a number field from 0 to 1 for each part.
pub(super) fn colour(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
) -> Option<Change> {
    wrapped(ui, |ui| {
        let mut change = swatch(fields, ui, name, items);
        let names = |index: usize| PARTS.get(index).copied().unwrap_or("?").to_owned();
        let typed = numbers_row(fields, ui, name, items, names, (COLOUR_SPEED, COLOUR_RANGE));
        change = typed.or(change);
        change
    })
    .inner
}

/// The button that shows a colour of three or four parts and opens a picker. Every change
/// made in one picker is one undo step.
fn swatch(fields: &mut Fields<'_>, ui: &mut egui::Ui, name: &str, items: &[f64]) -> Option<Change> {
    #[allow(clippy::cast_possible_truncation)]
    let part = |index: usize| items.get(index).copied().unwrap_or(1.0) as f32;
    let mut rgba = egui::Rgba::from_rgba_unmultiplied(part(0), part(1), part(2), part(3));
    let alpha = if items.len() > 3 {
        egui::color_picker::Alpha::OnlyBlend
    } else {
        egui::color_picker::Alpha::Opaque
    };
    let response = egui::color_picker::color_edit_button_rgba(ui, &mut rgba, alpha)
        .accessible_name(format!("{name} picker"));
    if response.clicked() {
        fields.state.picker = Some(Uuid::new_v4());
    }
    if !response.changed() {
        return None;
    }
    let parts = rgba.to_rgba_unmultiplied();
    let colour = parts
        .iter()
        .take(items.len())
        .map(|part| Value::from(f64::from(*part)));
    Some((Value::Array(colour.collect()), fields.state.picker))
}

/// A list of numbers of any length: a field for each, and buttons that add a number at the
/// end and remove the last one.
pub(super) fn numbers(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
) -> Option<Change> {
    wrapped(ui, |ui| {
        let mut change = None;
        let add = ui
            .small_button("+")
            .accessible_name(format!("Add a number to {name}"));
        if add.clicked() {
            let last = items.last().copied().unwrap_or_default();
            change = Some((numbers_value(items.iter().copied().chain([last])), None));
        }
        let remove = ui.add_enabled(!items.is_empty(), egui::Button::new("-").small());
        let remove = remove.accessible_name(format!("Remove the last number of {name}"));
        if remove.clicked() {
            let shorter = items[..items.len() - 1].iter().copied();
            change = Some((numbers_value(shorter), None));
        }
        let names = |index: usize| (index + 1).to_string();
        let range = f64::NEG_INFINITY..=f64::INFINITY;
        numbers_row(fields, ui, name, items, names, (NUMBER_SPEED, range)).or(change)
    })
    .inner
}

/// Puts the fields of `add` side by side, and goes on in the next line where the pane ends:
/// a colour or a list does not reach out of the pane.
fn wrapped<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let width = ui.clip_rect().right() - ui.cursor().left();
    let width = width.max(ui.spacing().interact_size.x);
    ui.scope(|ui| {
        ui.set_max_width(width);
        ui.horizontal_wrapped(add).inner
    })
}

/// A number field for each of `items`, named `name` and the name of its place.
fn numbers_row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
    names: impl Fn(usize) -> String,
    (speed, range): (f64, RangeInclusive<f64>),
) -> Option<Change> {
    let mut change = None;
    for (index, item) in items.iter().enumerate() {
        let mut number = *item;
        let label = format!("{name} {}", names(index));
        if let Some(typed) = fields.number_in(ui, &mut number, speed, range.clone(), &label) {
            let mut items = items.to_vec();
            items[index] = number;
            change = Some((numbers_value(items), typed.drag));
        }
    }
    change
}

fn numbers_value(items: impl IntoIterator<Item = f64>) -> Value {
    Value::Array(items.into_iter().map(Value::from).collect())
}

/// A list of numbers that are all whole stays whole: a type with whole numbers reads it.
pub(super) fn keep_whole(before: &Value, (after, drag): Change) -> Change {
    let whole = before
        .as_array()
        .is_some_and(|items| items.iter().all(|item| item.is_i64() || item.is_u64()));
    let Value::Array(items) = after else {
        return (after, drag);
    };
    if !whole {
        return (Value::Array(items), drag);
    }
    #[allow(clippy::cast_possible_truncation)]
    let rounded = items
        .iter()
        .map(|item| Value::from(item.as_f64().unwrap_or_default().round() as i64));
    (Value::Array(rounded.collect()), drag)
}

/// The numbers of a list, when every item is a number.
pub(super) fn as_numbers(value: &Value) -> Option<Vec<f64>> {
    value.as_array()?.iter().map(Value::as_f64).collect()
}

/// Another entity of the scene, chosen by its name from a list, or none. The scene stores
/// its id, or `null` for none.
pub(super) fn entity(
    fields: &Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    current: &Value,
) -> Option<Change> {
    let entities: Vec<(Uuid, String)> = fields
        .session
        .active_document()
        .map(|document| {
            document
                .entities
                .iter()
                .map(|e| (e.id, e.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    let id = current.as_str().and_then(|text| Uuid::try_parse(text).ok());
    let shown = match (current, id) {
        (Value::Null, _) => NONE.to_owned(),
        (_, Some(id)) => entities
            .iter()
            .find(|(own, _)| *own == id)
            .map_or_else(|| format!("Missing {id}"), |(_, name)| name.clone()),
        _ => current.to_string(),
    };
    let names =
        std::iter::once(NONE.to_owned()).chain(entities.iter().map(|(_, name)| name.clone()));
    let chosen = list(ui, name, &shown, &names.collect::<Vec<_>>())?;
    let value = match chosen.checked_sub(1) {
        Some(index) => Value::from(entities[index].0.to_string()),
        None => Value::Null,
    };
    Some((value, None))
}

/// The path of an asset of the project, chosen from a list of its files with one of
/// `extensions`. The list is empty without a project.
pub(super) fn asset(
    fields: &Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    current: &Value,
    extensions: &[String],
) -> Option<Change> {
    let shown = match current {
        Value::Null => NONE.to_owned(),
        Value::String(path) => path.clone(),
        other => other.to_string(),
    };
    let session = fields.session;
    let (_, path) = list_of(ui, name, &shown, || session.project_assets(extensions))?;
    Some((Value::from(path), None))
}
