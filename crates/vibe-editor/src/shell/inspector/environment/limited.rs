//! Rows of numbers that the game takes only within limits: the bounced light (REQ-RND-105).

use std::ops::RangeInclusive;

use serde_json::Value;

use super::super::components::Component;
use super::super::fields::NumberSpec;
use super::super::values::with_unit;
use super::super::Fields;

/// The rows of the bounced light. A step of 255 is from black to white, and after 400 rounds the
/// probes rest in every scene.
pub(super) fn bounced_light(component: &Component<'_>, fields: &mut Fields<'_>, ui: &mut egui::Ui) {
    let step = ("largest_step", "Largest Step", false);
    row(component, fields, ui, step, 0.0..=255.0);
    let rounds = ("rounds_before_picture", "Rounds Before Picture", true);
    row(component, fields, ui, rounds, 0.0..=400.0);
}

/// The row of one number, a whole one or not, that is dragged and typed within `range`.
fn row(
    component: &Component<'_>,
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    (key, label, whole): (&'static str, &str, bool),
    range: RangeInclusive<f64>,
) {
    let own = component.data.get(key);
    let Some(value) = own.or(component.default_of(key)) else {
        return;
    };
    let rate = component.rate(&[key], whole);
    let mut spec = NumberSpec::new(rate)
        .range(range)
        .mixed(component.mixed(&[key]));
    spec.decimals = whole.then_some(0);
    let name = format!("Scene Bounced Light {label}");
    let unit = component.kind.and_then(|kind| kind.unit_of(key));
    let mut number = value.as_f64().unwrap_or_default();
    let shown = fields.row(ui, label, component.is_changed(key), |fields, ui| {
        with_unit(ui, unit.unwrap_or_default(), |ui| {
            fields.number_with(ui, &mut number, &spec, &name)
        })
    });
    let Some((typed, row)) = shown else {
        return;
    };
    if row.reset {
        component.reset(fields, key);
    }
    let change = typed.or_else(|| fields.drag_by(ui, &row.label, &mut number, &spec));
    if let Some(change) = change {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let value = if whole {
            Value::from(number.round() as u32)
        } else {
            Value::from(number)
        };
        component.set(fields, key, value, change.drag);
    }
}
