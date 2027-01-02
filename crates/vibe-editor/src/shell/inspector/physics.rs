//! The fields of the physics components: the kind of a `RigidBody`, and the shape, the
//! surface and the impacts of a `Collider` (REQ-EDITOR-072, REQ-PHYS-032).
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
use super::drag::Rate;
use super::fields::{NumberSpec, MIXED};
use super::kinds::list as choice;
use super::values::{same, vector, with_unit};
use super::words::choice_words;
use super::Fields;

/// The name of the component with the kind of a body in a scene.
pub(super) const RIGID_BODY: &str = "RigidBody";
/// The name of the component with the shape of a body in a scene.
pub(super) const COLLIDER: &str = "Collider";

/// The sizes that can be set. A shape with no size touches nothing.
const SIZES: RangeInclusive<f64> = 0.001..=f64::MAX;

/// The fields of a collider that are numbers: the name and the values that can be set. A
/// drag changes each by its size, the restitution by a hundredth of its range
/// (REQ-EDITOR-272).
const SURFACE: [(&str, RangeInclusive<f64>); 3] = [
    ("friction", 0.0..=f64::MAX),
    ("restitution", 0.0..=1.0),
    ("density", 0.0..=f64::MAX),
];
/// The impulse above which a contact of a collider that asks for impacts starts with force.
const IMPACT_THRESHOLD: (&str, RangeInclusive<f64>) = ("impact_threshold", 0.0..=f64::MAX);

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
    let shown = if component.mixed(&[]) {
        MIXED.to_owned()
    } else {
        name_of(current).map_or_else(|| current.to_string(), |name| choice_words(&name))
    };
    let changed = !same(current, &data(&RigidBodyType::default()));
    let shown_kinds: Vec<String> = kinds.iter().map(|kind| choice_words(kind)).collect();
    let row = fields.row(ui, "Type", changed, |_, ui| {
        choice(ui, "Rigid Body Type", &shown, &shown_kinds)
    });
    let Some((chosen, row)) = row else {
        return;
    };
    if row.reset {
        component.replace(fields, data(&RigidBodyType::default()), None);
    }
    if let Some(kind) = chosen {
        component.replace(fields, Value::from(kinds[kind].as_str()), None);
    }
}

/// The shape of a collider with its sizes, its switch for a sensor, its surface and its
/// impacts. A field that the scene leaves out shows its default, which is what a game takes.
pub(super) fn collider(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    values: &Map<String, Value>,
) {
    let defaults = data(&Collider::default());
    let value_of = |key: &str| values.get(key).unwrap_or(&defaults[key]);
    if let Some((shape, drag)) = shape_rows(component, fields, ui, value_of("shape")) {
        component.set(fields, "shape", shape, drag);
    }
    component.row_with_label(
        fields,
        ui,
        &["local_position"],
        "Position",
        value_of("local_position"),
    );
    component.row_with_label(
        fields,
        ui,
        &["local_rotation_degrees"],
        "Rotation",
        value_of("local_rotation_degrees"),
    );
    geometry_status(fields, ui);
    component.row(fields, ui, "sensor", value_of("sensor"));
    for (key, range) in SURFACE {
        surface_row(component, fields, ui, (key, value_of(key)), range);
    }
    component.row(fields, ui, "impact_events", value_of("impact_events"));
    let (key, range) = IMPACT_THRESHOLD;
    surface_row(component, fields, ui, (key, value_of(key)), range);
    // What the type does not have is shown like the values of any other component.
    for (key, value) in values.iter().filter(|(key, _)| defaults.get(key).is_none()) {
        component.row(fields, ui, key, value);
    }
}

fn geometry_status(fields: &mut Fields<'_>, ui: &mut egui::Ui) {
    use crate::session::WireStatus;
    let message = |status: &WireStatus| match status {
        WireStatus::Waiting => Some("Waiting for collider model"),
        WireStatus::Failed => Some("Collider model failed"),
        WireStatus::Invalid => Some("Invalid collider geometry or pose"),
        WireStatus::Ready(_) => None,
    };
    if let Some(text) = fields
        .session
        .collider_previews()
        .iter()
        .filter(|preview| fields.targets.contains(&preview.id))
        .find_map(|preview| message(&preview.status))
    {
        summary(fields, ui, text);
    }
}

/// The row of a number of the surface, with its unit when the type gives one. Something else
/// than a number is shown like the value of any other component.
fn surface_row(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    (key, value): (&str, &Value),
    range: RangeInclusive<f64>,
) {
    if !value.is_number() {
        component.row(fields, ui, key, value);
        return;
    }
    let label = super::words::words(key);
    let name = format!("Collider {label}");
    // A range with an end is dragged across; one without by the size of the value.
    let rate = if *range.end() < f64::MAX {
        Rate::across(&range)
    } else {
        component.rate(&[key], false)
    };
    let spec = NumberSpec::new(rate)
        .range(range)
        .mixed(component.mixed(&[key]));
    let changed = component.is_changed(key);
    let mut number = value.as_f64().unwrap_or_default();
    let unit = component.kind.and_then(|kind| kind.unit_of(key));
    let row = fields.row(ui, &label, changed, |fields, ui| {
        with_unit(ui, unit.unwrap_or_default(), |ui| {
            fields.number_with(ui, &mut number, &spec, &name)
        })
    });
    let Some((typed, row)) = row else {
        return;
    };
    if row.reset {
        component.reset(fields, key);
    }
    let change = typed.or_else(|| fields.drag_by(ui, &row.label, &mut number, &spec));
    if let Some(change) = change {
        component.set(fields, key, Value::from(number), change.drag);
    }
}

/// The rows of a shape: its name, as a list to choose from, and its sizes.
fn shape_rows(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    shape: &Value,
) -> Option<Change> {
    let known = serde_json::from_value::<ColliderShape>(shape.clone()).ok();
    let parts = shape.as_object().and_then(|shape| shape.iter().next());
    let parts = parts.filter(|_| known.is_some());
    let mixed_kind = component.mixed(&["shape"]) && !same_kind(component, parts);
    let shown = match parts {
        _ if mixed_kind => MIXED.to_owned(),
        Some((name, _)) => choice_words(name),
        None => "Unknown".to_owned(),
    };

    let shapes = new_shapes();
    let names: Vec<String> = shapes.iter().map(|(name, _)| choice_words(name)).collect();
    let changed = component.is_changed("shape");
    let row = fields.row(ui, "Shape", changed, |_, ui| {
        choice(ui, "Collider Shape", &shown, &names)
    });
    let mut change = None;
    if let Some((chosen, row)) = row {
        if row.reset {
            component.reset(fields, "shape");
        }
        change = chosen.map(|index| {
            let (name, sizes) = &shapes[index];
            let sizes = keep_sizes(sizes, parts.map(|(_, sizes)| sizes));
            (json!({ name: sizes }), None)
        });
    }
    if mixed_kind {
        return change;
    }
    sizes_of(component, fields, ui, (&known, parts), shape).or(change)
}

/// Whether the entities shown all have a shape of the kind of `parts`: then their sizes are
/// shown, each mixed where they differ. A shape of another kind has another field.
fn same_kind(component: &Component<'_>, parts: Option<(&String, &Value)>) -> bool {
    let Some((name, _)) = parts else {
        return false;
    };
    !component.mixed_exactly(&["shape", name])
}

/// The rows under the name of a shape: its sizes, or what it is made of.
fn sizes_of(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    (known, parts): (&Option<ColliderShape>, Option<(&String, &Value)>),
    shape: &Value,
) -> Option<Change> {
    match (known, parts) {
        (Some(ColliderShape::ConvexHull { points }), _) => {
            summary(fields, ui, &format!("{} points", points.len()));
        }
        (Some(ColliderShape::TriMesh { vertices, indices }), _) => {
            let (vertices, triangles) = (vertices.len(), indices.len());
            summary(
                fields,
                ui,
                &format!("{vertices} vertices, {triangles} triangles"),
            );
        }
        (Some(ColliderShape::Heights(heights)), _) => {
            let text = match (heights.posts(), heights.spacing()) {
                (Some([x, z]), Some(spacing)) => format!("{x} by {z} posts, {spacing} m apart"),
                _ => "no heights".to_owned(),
            };
            summary(fields, ui, &text);
        }
        (Some(ColliderShape::ModelTriMesh(model) | ColliderShape::ModelConvexHull(model)), _) => {
            summary(fields, ui, &model_summary(model));
        }
        (Some(_), Some((name, sizes))) => {
            let (sizes, drag) = size_rows(component, fields, ui, name, sizes)?;
            return Some((json!({ name: sizes }), drag));
        }
        _ => summary(fields, ui, &shape.to_string()),
    }
    None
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

/// A row for each size of the shape `shape`: a number, or a vector of three. Returns all
/// sizes when one changed.
fn size_rows(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    shape: &str,
    sizes: &Value,
) -> Option<Change> {
    let mut change = None;
    for (key, size) in sizes.as_object()? {
        let label = super::words::words(key);
        let name = format!("Collider {label}");
        let path = ["shape", shape, key.as_str()];
        let spec = NumberSpec::new(Rate::REAL).range(SIZES);
        let new = fields.row(ui, &label, false, |fields, ui| match size.as_array() {
            Some(items) => {
                let numbers: Vec<f64> = items.iter().filter_map(Value::as_f64).collect();
                let mixed = component.mixed_elements(&path, numbers.len());
                vector(fields, ui, &name, &numbers, &spec, &mixed)
            }
            None => real(
                fields,
                ui,
                size,
                &spec.clone().mixed(component.mixed(&path)),
                &name,
            ),
        });
        if let Some((Some((size, drag)), _)) = new {
            let mut sizes = sizes.clone();
            sizes[key] = size;
            change = Some((sizes, drag));
        }
    }
    change
}

/// A field for a real number, also when the scene has it without a fraction, such as `1`.
fn real(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    value: &Value,
    spec: &NumberSpec,
    name: &str,
) -> Option<Change> {
    let mut number = value.as_f64()?;
    let change = with_unit(ui, "", |ui| fields.number_with(ui, &mut number, spec, name))?;
    Some((Value::from(number), change.drag))
}

/// A row with a text and no field.
fn summary(fields: &mut Fields<'_>, ui: &mut egui::Ui, text: &str) {
    fields.row(ui, "", false, |_, ui| ui.monospace(text));
}

/// The data of a value as a scene stores it.
fn data(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap_or_default()
}

fn name_of(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}
