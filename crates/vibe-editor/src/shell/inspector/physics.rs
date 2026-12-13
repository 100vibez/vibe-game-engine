//! The fields of the physics components: the kind of a `RigidBody`, and the shape and the
//! surface of a `Collider` (REQ-EDITOR-072).
//!
//! The values that a game reads are those of `vibe-physics`, so the choices and the defaults
//! come from its types. A value that those types cannot read is shown as it is in the scene,
//! and stays until the user chooses another.

use std::ops::RangeInclusive;

use serde::Serialize;
use serde_json::{json, Map, Value};
use uuid::Uuid;
use vibe_physics::{Collider, ColliderShape, ModelShape, RigidBodyType};

use super::components::Component;
use super::Fields;

/// The name of the component with the kind of a body in a scene.
pub(super) const RIGID_BODY: &str = "RigidBody";
/// The name of the component with the shape of a body in a scene.
pub(super) const COLLIDER: &str = "Collider";

/// How much a size, the friction or the restitution changes per point of drag.
const FINE_SPEED: f64 = 0.01;
/// How much the density changes per point of drag.
const DENSITY_SPEED: f64 = 0.1;
/// The sizes that can be set. A shape with no size touches nothing.
const SIZES: RangeInclusive<f64> = 0.001..=f64::MAX;

/// The fields of a collider that are numbers: the name, the speed of a drag and the values
/// that can be set.
const SURFACE: [(&str, f64, RangeInclusive<f64>); 3] = [
    ("friction", FINE_SPEED, 0.0..=f64::MAX),
    ("restitution", FINE_SPEED, 0.0..=1.0),
    ("density", DENSITY_SPEED, 0.0..=f64::MAX),
];

/// A new value, and the drag that it belongs to.
type Change = (Value, Option<Uuid>);

/// The kind of body, as a list to choose from.
pub(super) fn rigid_body(component: &Component<'_>, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
    let kinds = [
        RigidBodyType::Dynamic,
        RigidBodyType::Static,
        RigidBodyType::KinematicPositionBased,
        RigidBodyType::KinematicVelocityBased,
    ];
    let kinds: Vec<String> = kinds
        .iter()
        .filter_map(|kind| name_of(&data(kind)))
        .collect();
    let current = component.data.as_json();
    let shown = name_of(current).unwrap_or_else(|| current.to_string());
    rows("rigid_body").show(ui, |ui| {
        ui.label("type");
        let chosen = choice(ui, "RigidBody type", &shown, &kinds);
        ui.end_row();
        if let Some(kind) = chosen {
            component.replace(fields, Value::from(kinds[kind].as_str()), None);
        }
    });
}

/// The shape of a collider with its sizes, its switch for a sensor and its surface. A field
/// that the scene leaves out shows its default, which is what a game takes.
pub(super) fn collider(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    values: &Map<String, Value>,
) {
    let defaults = data(&Collider::default());
    let value_of = |key: &str| values.get(key).unwrap_or(&defaults[key]);
    rows("collider").show(ui, |ui| {
        if let Some((shape, drag)) = shape_rows(fields, ui, value_of("shape")) {
            component.set(fields, "shape", shape, drag);
        }
        component.row(fields, ui, "sensor", value_of("sensor"));
        ui.end_row();
        for (key, speed, range) in SURFACE {
            surface_row(component, fields, ui, (key, value_of(key)), speed, range);
            ui.end_row();
        }
        // What the type does not have is shown like the values of any other component.
        for (key, value) in values.iter().filter(|(key, _)| defaults.get(key).is_none()) {
            component.row(fields, ui, key, value);
            ui.end_row();
        }
    });
}

/// The name of a number of the surface and its field. Something else than a number is shown
/// like the value of any other component.
fn surface_row(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    (key, value): (&str, &Value),
    speed: f64,
    range: RangeInclusive<f64>,
) {
    if !value.is_number() {
        component.row(fields, ui, key, value);
        return;
    }
    ui.label(key);
    let name = format!("Collider {key}");
    if let Some((number, drag)) = real(fields, ui, value, speed, range, &name) {
        component.set(fields, key, number, drag);
    }
}

/// The rows of a shape: its name, as a list to choose from, and its sizes.
fn shape_rows(fields: &mut Fields<'_>, ui: &mut egui::Ui, shape: &Value) -> Option<Change> {
    let known = serde_json::from_value::<ColliderShape>(shape.clone()).ok();
    let parts = shape.as_object().and_then(|shape| shape.iter().next());
    let parts = parts.filter(|_| known.is_some());
    let shown = parts.map_or("Unknown", |(name, _)| name.as_str());

    let shapes = new_shapes();
    let names: Vec<String> = shapes.iter().map(|(name, _)| name.clone()).collect();
    ui.label("shape");
    let chosen = choice(ui, "Collider shape", shown, &names);
    ui.end_row();
    let mut change = chosen.map(|index| {
        let (name, sizes) = &shapes[index];
        let sizes = keep_sizes(sizes, parts.map(|(_, sizes)| sizes));
        (json!({ name: sizes }), None)
    });

    match (&known, parts) {
        (Some(ColliderShape::ConvexHull { points }), _) => {
            summary(ui, &format!("{} points", points.len()));
        }
        (Some(ColliderShape::TriMesh { vertices, indices }), _) => {
            let (vertices, triangles) = (vertices.len(), indices.len());
            summary(ui, &format!("{vertices} vertices, {triangles} triangles"));
        }
        (Some(ColliderShape::ModelTriMesh(model) | ColliderShape::ModelConvexHull(model)), _) => {
            summary(ui, &model_summary(model));
        }
        (Some(_), Some((name, sizes))) => {
            if let Some((sizes, drag)) = size_rows(fields, ui, sizes) {
                change = Some((json!({ name: sizes }), drag));
            }
        }
        _ => summary(ui, &shape.to_string()),
    }
    change
}

/// The shapes that can be chosen, by name, with the sizes of a new one: one unit wide, like
/// the cube and the sphere that the editor creates. A shape made from a model is made from
/// the model that the entity draws.
fn new_shapes() -> Vec<(String, Value)> {
    let (half_height, radius) = (0.5, 0.5);
    let shapes = [
        ColliderShape::cuboid(0.5, 0.5, 0.5),
        ColliderShape::sphere(radius),
        ColliderShape::capsule(half_height, radius),
        ColliderShape::cylinder(half_height, radius),
        ColliderShape::Cone {
            half_height,
            radius,
        },
        ColliderShape::ModelTriMesh(ModelShape::new()),
        ColliderShape::ModelConvexHull(ModelShape::new()),
    ];
    shapes
        .iter()
        .filter_map(|shape| data(shape).as_object()?.clone().into_iter().next())
        .collect()
}

/// The model and the mesh of a shape made from a model (REQ-PHYS-025).
fn model_summary(shape: &ModelShape) -> String {
    let model = shape.model.as_deref().unwrap_or("the model of the Mesh");
    match &shape.mesh {
        Some(mesh) => format!("{model}, {mesh}"),
        None => model.to_owned(),
    }
}

/// The sizes `new` of another shape, with those that the shape had before under the same
/// name: a capsule that becomes a cylinder stays as wide and as high.
fn keep_sizes(new: &Value, before: Option<&Value>) -> Value {
    let mut sizes = new.clone();
    for (key, size) in sizes.as_object_mut().into_iter().flatten() {
        if let Some(before) = before.and_then(|before| before.get(key)) {
            *size = before.clone();
        }
    }
    sizes
}

/// A row for each size of a shape: a number, or a list of three. Returns all sizes when one
/// changed.
fn size_rows(fields: &mut Fields<'_>, ui: &mut egui::Ui, sizes: &Value) -> Option<Change> {
    let mut change = None;
    for (key, size) in sizes.as_object()? {
        ui.label(key);
        let name = format!("Collider {key}");
        let new = match size.as_array() {
            Some(items) => real_row(fields, ui, items, &name),
            None => real(fields, ui, size, FINE_SPEED, SIZES, &name),
        };
        ui.end_row();
        if let Some((size, drag)) = new {
            let mut sizes = sizes.clone();
            sizes[key] = size;
            change = Some((sizes, drag));
        }
    }
    change
}

/// A row of size fields, one per element of a list.
fn real_row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    items: &[Value],
    name: &str,
) -> Option<Change> {
    let mut change = None;
    ui.horizontal(|ui| {
        for (index, item) in items.iter().enumerate() {
            let element = format!("{name} {}", index + 1);
            if let Some((item, drag)) = real(fields, ui, item, FINE_SPEED, SIZES, &element) {
                let mut items = items.to_vec();
                items[index] = item;
                change = Some((Value::Array(items), drag));
            }
        }
    });
    change
}

/// A field for a real number, also when the scene has it without a fraction, such as `1`.
fn real(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    value: &Value,
    speed: f64,
    range: RangeInclusive<f64>,
    name: &str,
) -> Option<Change> {
    let mut number = value.as_f64()?;
    let change = fields.number_in(ui, &mut number, speed, range, name)?;
    Some((Value::from(number), change.drag))
}

/// A list to choose one of `items` from, which shows `current`. Returns the place of the
/// item that was clicked, unless it is the current one.
fn choice(ui: &mut egui::Ui, name: &str, current: &str, items: &[String]) -> Option<usize> {
    let list = egui::ComboBox::from_id_salt(name)
        .selected_text(current)
        .show_ui(ui, |ui| clicked(ui, current, items));
    list.response.accessible_name(name);
    let chosen = list.inner.flatten()?;
    (items[chosen] != current).then_some(chosen)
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

/// A row with a text and no field.
fn summary(ui: &mut egui::Ui, text: &str) {
    ui.label("");
    ui.monospace(text);
    ui.end_row();
}

fn rows(id: &str) -> egui::Grid {
    egui::Grid::new(("component_values", id)).num_columns(2)
}

/// The data of a value as a scene stores it.
fn data(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap_or_default()
}

fn name_of(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}
