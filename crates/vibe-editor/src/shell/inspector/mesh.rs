//! The field of the source of a `Mesh` (REQ-EDITOR-215): a drop-down of the shapes that the
//! engine makes and of a model, then the sizes of the shape or the field of the model.
//!
//! The values are those that `vibe-renderer` reads ([`MeshSource`]). A source that it cannot
//! read is shown as it is in the scene, and stays until the user chooses another.

use serde_json::{json, Map, Value};
use vibe_renderer::{MeshSource, PrimitiveType};

use super::components::Component;
use super::drag::Rate;
use super::fields::{NumberSpec, MIXED};
use super::kinds::{self, list};
use super::Fields;

/// The name of the component of a mesh in a scene.
pub(super) const MESH: &str = "Mesh";

/// The shapes that can be chosen, in the order of the list.
const SHAPES: [&str; 6] = ["Cube", "Plane", "Sphere", "Capsule", "Cylinder", "Model"];
/// The files of models that a mesh draws.
const MODEL_ENDINGS: [&str; 2] = ["gltf", "glb"];
/// The sizes that can be set: a shape with no size draws nothing.
const SMALLEST_SIZE: f64 = 0.001;
/// The subdivisions of a new sphere.
const SUBDIVISIONS: i64 = 16;
/// The fewest and the most subdivisions that can be set.
const SUBDIVISION_RANGE: (i64, i64) = (4, 256);

/// The rows of the source of a mesh.
pub(super) fn show(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    values: &Map<String, Value>,
) {
    let default = json!({ "Primitive": "Cube" });
    let source = values.get("source").unwrap_or(&default);
    let known = serde_json::from_value::<MeshSource>(source.clone()).ok();
    let shape = known.as_ref().map(shape_of);
    let mixed_kind = component
        .each("source")
        .map(shape_name)
        .any(|other| other != shape);
    let shown = match shape {
        _ if mixed_kind => MIXED,
        Some(shape) => shape,
        None => "Unknown",
    };
    let names: Vec<String> = SHAPES.iter().map(|shape| (*shape).to_owned()).collect();
    let changed = component.is_changed("source");
    let row = fields.row(ui, "Shape", changed, |_, ui| {
        list(ui, "Mesh Shape", shown, &names)
    });
    if let Some((chosen, row)) = row {
        if row.reset {
            component.reset(fields, "source");
        }
        if let Some(index) = chosen {
            let new = new_source(SHAPES[index], source);
            component.set(fields, "source", new, None);
            return;
        }
    }
    if mixed_kind {
        return;
    }
    let change = match &known {
        Some(MeshSource::Asset(path)) => model_row(component, fields, ui, path),
        Some(MeshSource::Primitive(primitive)) => size_rows(component, fields, ui, primitive),
        None => {
            fields.row(ui, "", false, |_, ui| ui.monospace(source.to_string()));
            None
        }
    };
    if let Some((new, drag)) = change {
        component.set(fields, "source", new, drag);
    }
}

/// The name of the shape of a source, as the list shows it.
fn shape_of(source: &MeshSource) -> &'static str {
    match source {
        MeshSource::Asset(_) => "Model",
        MeshSource::Primitive(PrimitiveType::Cube) => "Cube",
        MeshSource::Primitive(PrimitiveType::Plane) => "Plane",
        MeshSource::Primitive(PrimitiveType::Sphere { .. }) => "Sphere",
        MeshSource::Primitive(PrimitiveType::Capsule { .. }) => "Capsule",
        MeshSource::Primitive(PrimitiveType::Cylinder { .. }) => "Cylinder",
    }
}

/// The name of the shape of a source in the data of a scene, if the engine reads it.
fn shape_name(source: Option<&Value>) -> Option<&'static str> {
    let source = source
        .cloned()
        .unwrap_or_else(|| json!({ "Primitive": "Cube" }));
    let known = serde_json::from_value::<MeshSource>(source).ok();
    known.as_ref().map(shape_of)
}

/// The source of a new shape named `shape`. A capsule that becomes a cylinder keeps its
/// radius and its height; a model has no file until one is chosen.
fn new_source(shape: &str, before: &Value) -> Value {
    let sizes = |name: &str| {
        let kept = |key: &str, default: f64| {
            before
                .pointer(&format!("/Primitive/{name}/{key}"))
                .or_else(|| before.pointer(&format!("/Primitive/Capsule/{key}")))
                .or_else(|| before.pointer(&format!("/Primitive/Cylinder/{key}")))
                .cloned()
                .unwrap_or_else(|| Value::from(default))
        };
        json!({ "Primitive": { name: { "radius": kept("radius", 0.5), "height": kept("height", 1.0) } } })
    };
    match shape {
        "Model" => json!({ "Asset": "" }),
        "Sphere" => json!({ "Primitive": { "Sphere": { "subdivisions": SUBDIVISIONS } } }),
        "Capsule" | "Cylinder" => sizes(shape),
        other => json!({ "Primitive": other }),
    }
}

/// The field of the model, which a model dropped from the Assets pane also sets.
fn model_row(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    path: &str,
) -> Option<kinds::Change> {
    let current = if path.is_empty() {
        Value::Null
    } else {
        Value::from(path)
    };
    let endings: Vec<String> = MODEL_ENDINGS.iter().map(|e| (*e).to_owned()).collect();
    let mixed = component.mixed(&["source", "Asset"]);
    let row = fields.row(ui, "Model", false, |fields, ui| {
        kinds::asset(fields, ui, "Mesh Model", &current, &endings, mixed)
    });
    let (change, _) = row?;
    let (path, drag) = change?;
    let path = path.as_str().unwrap_or_default().to_owned();
    Some((json!({ "Asset": path }), drag))
}

/// The rows of the sizes of a shape: the subdivisions of a sphere, the radius and the
/// height of a capsule and of a cylinder.
fn size_rows(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    primitive: &PrimitiveType,
) -> Option<kinds::Change> {
    match *primitive {
        PrimitiveType::Sphere { subdivisions } => {
            let mut count = i64::from(subdivisions);
            let (least, most) = SUBDIVISION_RANGE;
            let spec = NumberSpec::new(Rate::Whole)
                .range(4.0..=256.0)
                .mixed(component.mixed(&["source", "Primitive", "Sphere", "subdivisions"]));
            let row = fields.row(ui, "Subdivisions", false, |fields, ui| {
                super::values::with_unit(ui, "", |ui| {
                    fields.number_with(ui, &mut count, &spec, "Mesh Subdivisions")
                })
            });
            let change = row?.0?;
            let count = count.clamp(least, most);
            Some((
                json!({ "Primitive": { "Sphere": { "subdivisions": count } } }),
                change.drag,
            ))
        }
        PrimitiveType::Capsule { radius, height } => {
            round_rows(component, fields, ui, "Capsule", [radius, height])
        }
        PrimitiveType::Cylinder { radius, height } => {
            round_rows(component, fields, ui, "Cylinder", [radius, height])
        }
        PrimitiveType::Cube | PrimitiveType::Plane => None,
    }
}

/// The radius and the height of a capsule or a cylinder, named `shape`.
fn round_rows(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    shape: &str,
    sizes: [f32; 2],
) -> Option<kinds::Change> {
    let mut values = sizes.map(f64::from);
    let mut change = None;
    for (index, key) in ["radius", "height"].into_iter().enumerate() {
        let label = super::words::words(key);
        let path = ["source", "Primitive", shape, key];
        let spec = NumberSpec::new(Rate::REAL)
            .range(SMALLEST_SIZE..=f64::MAX)
            .mixed(component.mixed(&path));
        let name = format!("Mesh {label}");
        let row = fields.row(ui, &label, false, |fields, ui| {
            super::values::with_unit(ui, "", |ui| {
                fields.number_with(ui, &mut values[index], &spec, &name)
            })
        });
        if let Some((Some(typed), _)) = row {
            change = Some(typed.drag);
        }
    }
    let drag = change?;
    let [radius, height] = values;
    Some((
        json!({ "Primitive": { shape: { "radius": radius, "height": height } } }),
        drag,
    ))
}
