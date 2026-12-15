//! The Transform section: position, rotation in degrees and scale, each a vector field
//! (REQ-EDITOR-013, REQ-EDITOR-121).

use glam::{EulerRot, Quat, Vec3};
use vibe_core::Transform;

use super::fields::NumberSpec;
use super::section::{section, Choice, Header, Menu};
use super::several::View;
use super::{axes, Action, Fields, NumberChange, Part, ShownRotation};
use crate::shell::{icons, theme::tokens};

/// How much a transform field changes per point of drag: position, rotation in degrees, scale.
const POSITION_SPEED: f64 = 0.05;
const ROTATION_SPEED: f64 = 0.5;
const SCALE_SPEED: f64 = 0.01;
/// Rotation angles are shown rounded to this many degrees, so that 90 is not 89.99999.
const DEGREE_STEP: f32 = 0.001;
/// The rows of the section: the part, its name and the speed of a drag.
const ROWS: [(Part, &str, f64); 3] = [
    (Part::Position, "Position", POSITION_SPEED),
    (Part::Rotation, "Rotation", ROTATION_SPEED),
    (Part::Scale, "Scale", SCALE_SPEED),
];

/// Draws the Transform section of the selection.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, view: &View) {
    let names = ROWS.map(|(_, name, _)| name);
    if !fields.begin_section("Transform", &names) {
        return;
    }
    let header = Header {
        icon: icons::TRANSFORM,
        colour: tokens::TEXT_SECONDARY,
        title: "Transform",
        menu: Menu {
            reset: true,
            ..Menu::default()
        },
        link: None,
    };
    let choice = section(ui, &header, |ui| {
        for (part, name, speed) in ROWS {
            row(fields, ui, view, (part, name, speed));
        }
    });
    if choice == Some(Choice::Reset) {
        for (part, _, _) in ROWS {
            fields
                .actions
                .push(Action::ResetTransform(fields.targets.clone(), part));
        }
    }
}

/// The row of one part of the transform.
fn row(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    view: &View,
    (part, name, speed): (Part, &str, f64),
) {
    let entity = &view.shown;
    let current = entity.transform;
    let shown = match part {
        Part::Position => current.position.to_array(),
        Part::Rotation => shown_degrees(fields, entity.id, current.rotation),
        Part::Scale => current.scale.to_array(),
    };
    let key = part_key(part);
    let mixed = [0, 1, 2].map(|axis| fields.mixed.transform(key, axis));
    let changed = view
        .entities
        .iter()
        .any(|entity| !is_default(&entity.transform, part));
    let mut values = shown.map(f64::from);
    let spec = NumberSpec::new(speed);
    let Some((change, row)) = fields.row(ui, name, changed, |fields, ui| {
        axes::vector(
            fields,
            ui,
            name,
            &mut values,
            &spec,
            axes::Letters::Axes,
            &mixed,
        )
    }) else {
        return;
    };
    if row.reset {
        fields
            .actions
            .push(Action::ResetTransform(fields.targets.clone(), part));
    }
    let Some((axis, change)) = change else {
        return;
    };
    #[allow(clippy::cast_possible_truncation)]
    let values = values.map(|value| value as f32);
    match fields.one() {
        Some(_) => set_one(fields, view, part, values, change),
        None => fields.actions.push(Action::SetTransformAxis {
            entities: fields.targets.clone(),
            part,
            axis,
            value: values[axis],
            drag: change.drag,
        }),
    }
}

/// Sets a part of the transform of the one entity shown.
fn set_one(
    fields: &mut Fields<'_>,
    view: &View,
    part: Part,
    values: [f32; 3],
    change: NumberChange,
) {
    let entity = &view.shown;
    let mut transform = entity.transform;
    match part {
        Part::Position => transform.position = Vec3::from_array(values),
        Part::Scale => transform.scale = Vec3::from_array(values),
        Part::Rotation => {
            transform.rotation = rotation_from_degrees(values);
            fields.state.rotation = Some(ShownRotation {
                entity: entity.id,
                rotation: transform.rotation,
                degrees: values,
            });
        }
    }
    fields
        .actions
        .push(Action::SetTransform(entity.id, transform, change.drag));
}

/// The name of a part among the places of the transform.
fn part_key(part: Part) -> &'static str {
    match part {
        Part::Position => "position",
        Part::Rotation => "rotation",
        Part::Scale => "scale",
    }
}

/// Whether a part of `transform` has its default: no move, no turn, a scale of one.
fn is_default(transform: &Transform, part: Part) -> bool {
    let default = Transform::default();
    match part {
        Part::Position => transform.position == default.position,
        Part::Rotation => transform.rotation.angle_between(default.rotation) < 1e-6,
        Part::Scale => transform.scale == default.scale,
    }
}

/// The angles to show for `rotation`: those the user set it with, while it is unchanged.
fn shown_degrees(fields: &Fields<'_>, entity: uuid::Uuid, rotation: Quat) -> [f32; 3] {
    match &fields.state.rotation {
        Some(shown) if shown.entity == entity && shown.rotation == rotation => shown.degrees,
        _ => degrees_from_rotation(rotation),
    }
}

/// The Euler angles of `rotation` in degrees, in the order X, Y, Z.
pub(super) fn degrees_from_rotation(rotation: Quat) -> [f32; 3] {
    let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
    // Adding 0.0 turns -0.0 into 0.0, which is shown without a sign.
    [x, y, z].map(|angle| (angle.to_degrees() / DEGREE_STEP).round() * DEGREE_STEP + 0.0)
}

/// The rotation given by Euler angles in degrees, in the order X, Y, Z.
pub(super) fn rotation_from_degrees([x, y, z]: [f32; 3]) -> Quat {
    Quat::from_euler(
        EulerRot::XYZ,
        x.to_radians(),
        y.to_radians(),
        z.to_radians(),
    )
}
