//! The rows of the colour grading, and of the film grain and the vignette: numbers with a slider under them, whose ends show what they do, and
//! the tints of the dark, the middle and the bright parts (REQ-RND-098, REQ-RND-101).

use std::ops::RangeInclusive;

use egui::Color32;
use serde_json::Value;

use super::super::components::Component;
use super::super::row::MARK_ROOM;
use super::super::values::{drag_number, with_unit};
use super::super::Fields;
use crate::shell::theme::tokens;

/// A number and the slider under it.
struct Slid {
    key: &'static str,
    label: &'static str,
    /// The values that the slider offers. The number can be typed beyond them.
    range: RangeInclusive<f64>,
    /// Whether equal steps on the slider are equal factors.
    logarithmic: bool,
    /// The colours that the picture goes towards at the ends.
    ends: Option<[Color32; 2]>,
}

const GRADE: [Slid; 4] = [
    Slid {
        key: "temperature",
        label: "Temperature",
        range: 2000.0..=15_000.0,
        logarithmic: true,
        ends: Some([tokens::GRADE_COOL, tokens::GRADE_WARM]),
    },
    Slid {
        key: "tint",
        label: "Tint",
        range: -100.0..=100.0,
        logarithmic: false,
        ends: Some([tokens::GRADE_GREEN, tokens::GRADE_MAGENTA]),
    },
    Slid {
        key: "contrast",
        label: "Contrast",
        range: 0.5..=1.5,
        logarithmic: false,
        ends: None,
    },
    Slid {
        key: "saturation",
        label: "Saturation",
        range: 0.0..=2.0,
        logarithmic: false,
        ends: None,
    },
];

const FILM: [Slid; 3] = [
    Slid {
        key: "grain",
        label: "Grain",
        range: 0.0..=1.0,
        logarithmic: false,
        ends: None,
    },
    Slid {
        key: "grain_size",
        label: "Grain Size",
        range: 0.5..=4.0,
        logarithmic: true,
        ends: None,
    },
    Slid {
        key: "vignette",
        label: "Vignette",
        range: 0.0..=1.0,
        logarithmic: false,
        ends: None,
    },
];

/// The sharpness of a scene that has its own.
const SHARPNESS: Slid = Slid {
    key: "sharpness",
    label: "Sharpness",
    range: 0.0..=1.0,
    logarithmic: false,
    ends: None,
};

/// The rows of the film grain and the vignette, and the dithering (REQ-RND-108) and the
/// sharpness (REQ-RND-135) that the scene chooses.
pub(super) fn film(component: &Component<'_>, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
    for slid in &FILM {
        row(component, fields, ui, slid);
    }
    component.row_named(fields, ui, "dithering", "Dithering");
    component.row_named(fields, ui, "sharpening", "Sharpening");
    // The number means nothing while the scene has the sharpness of the project.
    if component
        .data
        .get("sharpening")
        .and_then(|own| own.as_str())
        == Some("Own")
    {
        row(component, fields, ui, &SHARPNESS);
    }
}

/// The rows of the colour grading, and after them the tone curve that the scene chooses: the
/// curve is what the graded light goes through (REQ-RND-119).
pub(super) fn grade(component: &Component<'_>, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
    for slid in &GRADE {
        row(component, fields, ui, slid);
    }
    component.row_named(fields, ui, "shadows", "Shadows");
    component.row_named(fields, ui, "midtones", "Midtones");
    component.row_named(fields, ui, "highlights", "Highlights");
    component.row_named(fields, ui, "tone_curve", "Tone Curve");
}

/// The row of one number with its unit, and its slider under it.
fn row(component: &Component<'_>, fields: &mut Fields<'_>, ui: &mut egui::Ui, slid: &Slid) {
    let path = [slid.key];
    let own = component.data.get(slid.key);
    let Some(value) = own.or(component.default_of(slid.key)).cloned() else {
        return;
    };
    let unit = component.kind.and_then(|kind| kind.unit_of(slid.key));
    let changed = component.is_changed(slid.key);
    let shown = fields.row(ui, slid.label, changed, |fields, ui| {
        with_unit(ui, unit.unwrap_or_default(), |ui| {
            component.value(fields, ui, &path, &value)
        })
    });
    let Some((change, row)) = shown else {
        return;
    };
    if row.reset {
        component.reset(fields, slid.key);
    }
    let rate = (component.rate(&path, false), component.mixed(&path));
    let change = change.or_else(|| drag_number(fields, ui, &row.label, &value, rate));
    let change = slider(fields, ui, slid, &value).or(change);
    if let Some((value, drag)) = change {
        component.set(fields, slid.key, value, drag);
    }
}

/// The slider of `value`. Returns the new value and the drag it belongs to, if changed.
fn slider(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    slid: &Slid,
    value: &Value,
) -> Option<(Value, Option<uuid::Uuid>)> {
    let mut number = value.as_f64()?;
    let rail = ui.painter().add(egui::Shape::Noop);
    let response = ui
        .horizontal(|ui| {
            ui.add_space(MARK_ROOM);
            ui.spacing_mut().slider_width = (ui.available_width() - tokens::SPACE_4).max(0.0);
            if slid.ends.is_some() {
                ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
            }
            let slider = egui::Slider::new(&mut number, slid.range.clone())
                .logarithmic(slid.logarithmic)
                // A value of the file beyond the ends stays until the user moves the slider.
                .clamping(egui::SliderClamping::Edits)
                .show_value(false);
            ui.add(slider)
        })
        .inner
        .accessible_name(format!("{} slider", slid.label));
    if let Some(ends) = slid.ends {
        let height = ui.spacing().slider_rail_height;
        let size = egui::vec2(response.rect.width(), height);
        let rect = egui::Rect::from_center_size(response.rect.center(), size);
        ui.painter().set(rail, blend(rect, ends));
    }
    let change = fields.number_change(&response)?;
    Some((Value::from(number), change.drag))
}

/// A rail that goes from one colour through a neutral one to the other.
fn blend(rect: egui::Rect, [left, right]: [Color32; 2]) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    let stops = [
        (rect.left(), left),
        (rect.center().x, tokens::TEXT_SECONDARY),
        (rect.right(), right),
    ];
    for (x, colour) in stops {
        mesh.colored_vertex(egui::pos2(x, rect.top()), colour);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), colour);
    }
    for corner in [0, 2] {
        mesh.add_triangle(corner, corner + 1, corner + 2);
        mesh.add_triangle(corner + 1, corner + 2, corner + 3);
    }
    egui::Shape::mesh(mesh)
}
