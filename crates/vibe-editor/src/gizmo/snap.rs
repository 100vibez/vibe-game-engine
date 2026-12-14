//! Snapping of the transform tools to steps (REQ-EDITOR-141).

use glam::{Quat, Vec3};

use super::GizmoMode;

/// The steps of moving that can be chosen, in metres.
pub const MOVE_STEPS: [f32; 9] = [0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0];
/// The steps of rotating that can be chosen, in degrees.
pub const ROTATE_STEPS: [f32; 8] = [1.0, 5.0, 10.0, 15.0, 22.5, 30.0, 45.0, 90.0];
/// The steps of scaling that can be chosen.
pub const SCALE_STEPS: [f32; 6] = [0.01, 0.05, 0.1, 0.25, 0.5, 1.0];

/// Whether the transform tools snap, and their steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapping {
    /// Whether a drag snaps. Ctrl (Cmd on macOS) during a drag does the opposite.
    pub on: bool,
    /// The step of moving, in metres.
    pub move_step: f32,
    /// The step of rotating, in degrees.
    pub rotate_step: f32,
    /// The step of scaling.
    pub scale_step: f32,
}

impl Default for Snapping {
    fn default() -> Self {
        Self {
            on: false,
            move_step: 0.25,
            rotate_step: 15.0,
            scale_step: 0.1,
        }
    }
}

impl Snapping {
    /// The step of `tool` as it is shown beside the snapping button: "0.25 m", "15°", "0.1".
    #[must_use]
    pub fn label(&self, tool: GizmoMode) -> String {
        match tool {
            GizmoMode::Rotate => format!("{}°", number(self.rotate_step)),
            GizmoMode::Scale => number(self.scale_step),
            GizmoMode::Select | GizmoMode::Translate => format!("{} m", number(self.move_step)),
        }
    }
}

/// A step as it is written: no zeros after the point.
#[must_use]
pub fn number(step: f32) -> String {
    let text = format!("{step:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `value` rounded to the nearest whole multiple of `step`. A step that is not above zero
/// leaves it.
fn to_step(value: f32, step: f32) -> f32 {
    if step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

/// The position after a move along `axis` (of length 1) from `start` to `moved`, snapped.
///
/// Along an axis of the world (`on_grid`), the coordinate along the axis becomes a whole
/// multiple of the step; along an axis of the entity, the distance moved does.
#[must_use]
pub fn snap_move(start: Vec3, moved: Vec3, axis: Vec3, step: f32, on_grid: bool) -> Vec3 {
    if on_grid {
        let along = moved.dot(axis);
        return moved + axis * (to_step(along, step) - along);
    }
    let distance = (moved - start).dot(axis);
    start + axis * to_step(distance, step)
}

/// A turn around `axis` (of length 1), snapped to whole steps of `step_degrees`.
#[must_use]
pub fn snap_turn(turn: Quat, axis: Vec3, step_degrees: f32) -> Quat {
    let (turn_axis, angle) = turn.to_axis_angle();
    let signed = if turn_axis.dot(axis) < 0.0 {
        -angle
    } else {
        angle
    };
    let snapped = to_step(signed.to_degrees(), step_degrees).to_radians();
    Quat::from_axis_angle(axis, snapped)
}

/// A scale after a drag from `start` to `scaled`, with the change of each axis snapped to
/// whole steps, and no axis below one step.
#[must_use]
pub fn snap_scale(start: Vec3, scaled: Vec3, step: f32) -> Vec3 {
    let axis = |start: f32, scaled: f32| {
        if start == scaled {
            return scaled;
        }
        (start + to_step(scaled - start, step)).max(step)
    };
    Vec3::new(
        axis(start.x, scaled.x),
        axis(start.y, scaled.y),
        axis(start.z, scaled.z),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn req_editor_141_a_move_along_the_world_puts_the_coordinate_on_the_grid() {
        let start = Vec3::new(0.13, 0.4, 0.7);
        let moved = start + Vec3::X * 0.3;
        let snapped = snap_move(start, moved, Vec3::X, 0.25, true);
        assert!(close(snapped.x, 0.5), "{snapped}");
        assert_eq!((snapped.y, snapped.z), (start.y, start.z));
    }

    #[test]
    fn req_editor_141_a_move_along_the_entity_moves_by_whole_steps() {
        let axis = Vec3::new(1.0, 0.0, 1.0).normalize();
        let start = Vec3::new(0.13, 0.0, 0.0);
        let moved = start + axis * 0.6;
        let snapped = snap_move(start, moved, axis, 0.25, false);
        assert!(close((snapped - start).length(), 0.5), "{snapped}");
        assert!(close((snapped - start).normalize().dot(axis), 1.0));
    }

    #[test]
    fn req_editor_141_a_turn_is_whole_steps_of_degrees_either_way() {
        for (degrees, expected) in [(20.0_f32, 15.0_f32), (-38.0, -45.0), (7.0, 0.0)] {
            let turn = Quat::from_axis_angle(Vec3::Y, degrees.to_radians());
            let snapped = snap_turn(turn, Vec3::Y, 15.0);
            let wanted = Quat::from_axis_angle(Vec3::Y, expected.to_radians());
            assert!(snapped.abs_diff_eq(wanted, 1e-4), "{degrees}°: {snapped}");
        }
    }

    #[test]
    fn req_editor_141_a_scale_changes_by_whole_steps_and_stays_at_least_one() {
        let start = Vec3::new(1.03, 2.0, 1.0);
        let snapped = snap_scale(start, Vec3::new(1.27, 2.0, 1.0), 0.1);
        assert!(close(snapped.x, 1.23), "{snapped}");
        assert_eq!((snapped.y, snapped.z), (2.0, 1.0));
        let small = snap_scale(start, Vec3::new(0.12, 2.0, 1.0), 0.1);
        assert!(close(small.x, 0.13), "{small}");
        let smallest = snap_scale(Vec3::ONE, Vec3::new(0.01, 1.0, 1.0), 0.25);
        assert!(close(smallest.x, 0.25), "{smallest}");
    }

    #[test]
    fn req_editor_141_the_label_shows_the_step_of_the_tool() {
        let snapping = Snapping::default();
        assert_eq!(snapping.label(GizmoMode::Translate), "0.25 m");
        assert_eq!(snapping.label(GizmoMode::Rotate), "15°");
        assert_eq!(snapping.label(GizmoMode::Scale), "0.1");
        assert_eq!(number(22.5), "22.5");
        assert_eq!(number(10.0), "10");
    }
}
