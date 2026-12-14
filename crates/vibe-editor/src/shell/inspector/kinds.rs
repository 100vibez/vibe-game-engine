//! The fields of the kinds of values that a component type describes (REQ-EDITOR-074 to
//! REQ-EDITOR-076): choices, lists of numbers, entities and assets. Vectors and colours are
//! in [`super::axes`].
//!
//! Each function draws the field of one value and returns the new value and the drag that
//! it belongs to, when the user changed it.

use std::ops::RangeInclusive;
use std::path::Path;

use serde_json::Value;
use uuid::Uuid;

use super::fields::{NumberSpec, MIXED};
use super::Fields;
use crate::shell::assets::DraggedAsset;
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// A new value, and the drag that it belongs to.
pub(super) type Change = (Value, Option<Uuid>);

/// How much a number of a list changes per point of drag.
const NUMBER_SPEED: f64 = 0.1;
/// The widest number field of a list of numbers.
const LIST_NUMBER_WIDTH: f32 = 56.0;
/// The narrowest number field of a list of numbers.
const MIN_LIST_NUMBER: f32 = 28.0;
/// The size of the caret of a drop-down.
const CARET_SIZE: f32 = 12.0;
/// The room at the left of an asset field for the icon of the asset.
const ICON_ROOM: f32 = 22.0;
/// What a list shows for no entity and no asset.
const NONE: &str = "None";

/// A list of the texts `choices`, which shows the current one, or [`MIXED`].
pub(super) fn choice(
    ui: &mut egui::Ui,
    name: &str,
    current: &Value,
    choices: &[String],
    mixed: bool,
) -> Option<Change> {
    let shown = match current.as_str() {
        _ if mixed => MIXED.to_owned(),
        Some(text) => text.to_owned(),
        None => current.to_string(),
    };
    let chosen = list(ui, name, &shown, choices)?;
    Some((Value::from(choices[chosen].as_str()), None))
}

/// A drop-down to choose one of `items` from, which shows `current`, over the rest of the
/// row. Returns the place of the item that was clicked, unless it is the current one.
pub(super) fn list(
    ui: &mut egui::Ui,
    name: &str,
    current: &str,
    items: &[String],
) -> Option<usize> {
    let (chosen, _) = list_of(ui, name, (current, current), || items.to_vec());
    chosen.map(|(index, _)| index)
}

/// A [`list`] whose items are found only while it is open, which shows `shown` for the
/// item `current`. Returns the place and the text of the item that was clicked, and the
/// response of the drop-down.
fn list_of(
    ui: &mut egui::Ui,
    name: &str,
    (shown, current): (&str, &str),
    items: impl FnOnce() -> Vec<String>,
) -> (Option<(usize, String)>, egui::Response) {
    let list = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(ui.available_width())
        .wrap_mode(egui::TextWrapMode::Truncate)
        .height(tokens::ROW_HEIGHT * 12.0)
        .icon(caret)
        .show_ui(ui, |ui| {
            let items = items();
            let chosen = clicked(ui, current, &items)?;
            Some((chosen, items[chosen].clone()))
        });
    let response = list.response.accessible_name(name);
    let chosen = list.inner.flatten().filter(|(_, item)| item != current);
    (chosen, response)
}

/// The caret of a drop-down: the icon `caret-down`.
fn caret(ui: &egui::Ui, rect: egui::Rect, visuals: &egui::style::WidgetVisuals, _open: bool) {
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icons::COLLAPSE,
        theme::icon_font(CARET_SIZE, false),
        visuals.fg_stroke.color,
    );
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

/// A list of numbers of any length: buttons that add a number at the end and remove the
/// last one, and a field for each number in the rest of the row.
pub(super) fn numbers(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
    mixed: &[bool],
) -> Option<Change> {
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
    numbers_row(fields, ui, name, items, mixed).or(change)
}

/// A number field for each of `items`, named `name` and its place from 1, in equal widths.
fn numbers_row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    items: &[f64],
    mixed: &[bool],
) -> Option<Change> {
    let range: RangeInclusive<f64> = f64::NEG_INFINITY..=f64::INFINITY;
    let count = items.len().max(1) as f32;
    let gaps = ui.spacing().item_spacing.x * (count - 1.0);
    let width = ((ui.available_width() - gaps) / count).clamp(MIN_LIST_NUMBER, LIST_NUMBER_WIDTH);
    let mut change = None;
    for (index, item) in items.iter().enumerate() {
        let mut number = *item;
        let label = format!("{name} {}", index + 1);
        let is_mixed = mixed.get(index).copied().unwrap_or(false);
        let spec = NumberSpec::new(NUMBER_SPEED)
            .range(range.clone())
            .width(width)
            .mixed(is_mixed);
        if let Some(typed) = fields.number_with(ui, &mut number, &spec, &label) {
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
    mixed: bool,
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
        _ if mixed => MIXED.to_owned(),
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
/// `extensions`, or dropped on the field from the Assets pane. The field shows the icon of
/// the kind of asset and its path. The list is empty without a project.
pub(super) fn asset(
    fields: &Fields<'_>,
    ui: &mut egui::Ui,
    name: &str,
    current: &Value,
    extensions: &[String],
    mixed: bool,
) -> Option<Change> {
    let shown = match current {
        _ if mixed => MIXED.to_owned(),
        Value::Null => NONE.to_owned(),
        Value::String(path) => path.clone(),
        other => other.to_string(),
    };
    // The name of the file; the path is in the tooltip.
    let file = shown.rsplit('/').next().unwrap_or(&shown).to_owned();
    let session = fields.session;
    let (chosen, response) = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = ICON_ROOM;
            let items = || session.project_assets(extensions);
            list_of(ui, name, (&file, &shown), items)
        })
        .inner;
    paint_asset_icon(ui, &response, &shown);
    if let Some(path) = dropped_asset(fields, &response, extensions) {
        return Some((Value::from(path), None));
    }
    response.on_hover_text(&shown);
    let (_, path) = chosen?;
    Some((Value::from(path), None))
}

/// The icon of the kind of the asset at `path`, at the left of its field.
fn paint_asset_icon(ui: &egui::Ui, response: &egui::Response, path: &str) {
    let ending = Path::new(path)
        .extension()
        .and_then(|ending| ending.to_str())
        .map(str::to_lowercase);
    let (icon, colour) = match ending.as_deref() {
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga") => {
            (icons::TEXTURE, tokens::KIND_TEXTURE)
        }
        Some("glb" | "gltf") => (icons::MESH, tokens::KIND_MESH),
        Some("hdr") => (icons::SKY, tokens::KIND_SKY),
        Some("vscene") => (icons::SCENE, tokens::KIND_SCENE),
        Some(_) => (icons::FILE, tokens::KIND_OTHER),
        None => (icons::FILE, tokens::TEXT_DISABLED),
    };
    let at = egui::pos2(
        response.rect.left() + tokens::SPACE_6,
        response.rect.center().y,
    );
    ui.painter().text(
        at,
        egui::Align2::LEFT_CENTER,
        icon,
        theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        colour,
    );
}

/// The path, as the scene names it, of a model dropped on the field from the Assets pane,
/// when the field takes its ending. A drag over the field that it takes outlines it.
fn dropped_asset(
    fields: &Fields<'_>,
    response: &egui::Response,
    extensions: &[String],
) -> Option<String> {
    let takes = |asset: &DraggedAsset| match asset {
        DraggedAsset::Model(path) => has_ending(path, extensions),
        DraggedAsset::Scene(_) => false,
    };
    let hovered = response.dnd_hover_payload::<DraggedAsset>();
    if hovered.as_deref().is_some_and(takes) {
        let ring = egui::Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        let radius = tokens::RADIUS_FIELD;
        response.ctx.layer_painter(response.layer_id).rect_stroke(
            response.rect,
            radius,
            ring,
            egui::StrokeKind::Inside,
        );
    }
    let dropped = response.dnd_release_payload::<DraggedAsset>()?;
    let DraggedAsset::Model(path) = dropped.as_ref() else {
        return None;
    };
    if !has_ending(path, extensions) {
        return None;
    }
    let project = fields.session.project.as_ref()?;
    let inside = path.strip_prefix(&project.root).ok()?;
    let parts: Vec<String> = inside
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

/// Whether `path` ends in one of `extensions`, in any case.
fn has_ending(path: &Path, extensions: &[String]) -> bool {
    let ending = path.extension().and_then(|ending| ending.to_str());
    ending.is_some_and(|ending| {
        extensions
            .iter()
            .any(|wanted| wanted.eq_ignore_ascii_case(ending))
    })
}
