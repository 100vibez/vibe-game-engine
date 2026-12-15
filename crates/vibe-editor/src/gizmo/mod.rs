//! Transform gizmos for the 3D viewport.
//!
//! This module provides interactive gizmos for manipulating entity transforms:
//! - Translate gizmo: 3 arrows for moving along X/Y/Z axes
//! - Rotate gizmo: 3 circles for rotating around X/Y/Z axes
//! - Scale gizmo: 3 cubes for scaling along X/Y/Z axes
//!
//! Gizmos maintain constant screen size regardless of camera distance and provide
//! visual feedback when axes are hovered.

mod drag_state;
mod picking;
mod snap;

pub use drag_state::GizmoDragState;
pub(crate) use picking::pick_axis;
pub use snap::{number as step_text, Snapping, MOVE_STEPS, ROTATE_STEPS, SCALE_STEPS};
pub(crate) use snap::{snap_move, snap_scale, snap_turn};

use glam::Vec3;

/// The current gizmo manipulation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoMode {
    /// Select mode: no gizmo, just selection (Q shortcut).
    Select,
    /// Translate mode: move entities along axes (W shortcut).
    #[default]
    Translate,
    /// Rotate mode: rotate entities around axes (E shortcut).
    Rotate,
    /// Scale mode: scale entities along axes (R shortcut).
    Scale,
}

impl GizmoMode {
    /// Returns the short display name for this mode.
    pub fn short_name(&self) -> &'static str {
        match self {
            GizmoMode::Select => "Sel",
            GizmoMode::Translate => "Move",
            GizmoMode::Rotate => "Rot",
            GizmoMode::Scale => "Scl",
        }
    }

    /// Returns the full display name for this mode.
    pub fn display_name(&self) -> &'static str {
        match self {
            GizmoMode::Select => "Select",
            GizmoMode::Translate => "Move",
            GizmoMode::Rotate => "Rotate",
            GizmoMode::Scale => "Scale",
        }
    }

    /// Returns the keyboard shortcut for this mode.
    pub fn shortcut(&self) -> &'static str {
        match self {
            GizmoMode::Select => "Q",
            GizmoMode::Translate => "W",
            GizmoMode::Rotate => "E",
            GizmoMode::Scale => "R",
        }
    }
}

/// Which axes the handles of the gizmo point along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoSpace {
    /// The axes of the world.
    #[default]
    World,
    /// The axes of the entity the gizmo is on, turned by its rotation.
    Local,
}

/// The axis being hovered or manipulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoAxis {
    /// No axis selected.
    #[default]
    None,
    /// X axis (red).
    X,
    /// Y axis (green).
    Y,
    /// Z axis (blue).
    Z,
    /// X and Y at once: the handle in the middle of the gizmo of the 2D mode, which moves in
    /// the plane or scales both (REQ-EDITOR-148).
    Plane,
}

impl GizmoAxis {
    /// Returns the unit vector for this axis; none for [`GizmoAxis::Plane`].
    pub fn direction(&self) -> Vec3 {
        match self {
            GizmoAxis::None | GizmoAxis::Plane => Vec3::ZERO,
            GizmoAxis::X => Vec3::X,
            GizmoAxis::Y => Vec3::Y,
            GizmoAxis::Z => Vec3::Z,
        }
    }

    /// Returns the color for this axis.
    pub fn color(&self, highlighted: bool) -> [f32; 4] {
        let intensity = if highlighted { 1.0 } else { 0.8 };
        match self {
            GizmoAxis::None => [0.5, 0.5, 0.5, 1.0],
            GizmoAxis::Plane => [intensity, intensity, 0.2 * intensity, 1.0],
            GizmoAxis::X => [intensity, 0.2 * intensity, 0.2 * intensity, 1.0],
            GizmoAxis::Y => [0.2 * intensity, intensity, 0.2 * intensity, 1.0],
            GizmoAxis::Z => [0.2 * intensity, 0.2 * intensity, intensity, 1.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // GizmoAxis tests
    // =========================================================================

    #[test]
    fn test_gizmo_axis_direction() {
        assert_eq!(GizmoAxis::X.direction(), Vec3::X);
        assert_eq!(GizmoAxis::Y.direction(), Vec3::Y);
        assert_eq!(GizmoAxis::Z.direction(), Vec3::Z);
        assert_eq!(GizmoAxis::None.direction(), Vec3::ZERO);
    }

    #[test]
    fn test_gizmo_axis_color_normal() {
        // X axis is red
        let x_color = GizmoAxis::X.color(false);
        assert!(x_color[0] > x_color[1]); // Red > Green
        assert!(x_color[0] > x_color[2]); // Red > Blue

        // Y axis is green
        let y_color = GizmoAxis::Y.color(false);
        assert!(y_color[1] > y_color[0]); // Green > Red
        assert!(y_color[1] > y_color[2]); // Green > Blue

        // Z axis is blue
        let z_color = GizmoAxis::Z.color(false);
        assert!(z_color[2] > z_color[0]); // Blue > Red
        assert!(z_color[2] > z_color[1]); // Blue > Green

        // None is gray
        let none_color = GizmoAxis::None.color(false);
        assert_eq!(none_color[0], none_color[1]);
        assert_eq!(none_color[1], none_color[2]);
    }

    #[test]
    fn test_gizmo_axis_color_highlighted() {
        // Highlighted colors should be brighter
        let normal = GizmoAxis::X.color(false);
        let highlighted = GizmoAxis::X.color(true);
        assert!(highlighted[0] >= normal[0]);
    }

    #[test]
    fn test_gizmo_axis_equality() {
        assert_eq!(GizmoAxis::X, GizmoAxis::X);
        assert_ne!(GizmoAxis::X, GizmoAxis::Y);
        assert_eq!(GizmoAxis::None, GizmoAxis::default());
    }

    // =========================================================================
    // GizmoMode tests
    // =========================================================================

    #[test]
    fn test_gizmo_mode_default() {
        assert_eq!(GizmoMode::default(), GizmoMode::Translate);
    }

    #[test]
    fn test_gizmo_mode_equality() {
        assert_eq!(GizmoMode::Translate, GizmoMode::Translate);
        assert_ne!(GizmoMode::Translate, GizmoMode::Rotate);
        assert_ne!(GizmoMode::Rotate, GizmoMode::Scale);
        assert_ne!(GizmoMode::Select, GizmoMode::Translate);
    }

    #[test]
    fn test_gizmo_mode_short_name() {
        assert_eq!(GizmoMode::Select.short_name(), "Sel");
        assert_eq!(GizmoMode::Translate.short_name(), "Move");
        assert_eq!(GizmoMode::Rotate.short_name(), "Rot");
        assert_eq!(GizmoMode::Scale.short_name(), "Scl");
    }

    #[test]
    fn test_gizmo_mode_display_name() {
        assert_eq!(GizmoMode::Select.display_name(), "Select");
        assert_eq!(GizmoMode::Translate.display_name(), "Move");
        assert_eq!(GizmoMode::Rotate.display_name(), "Rotate");
        assert_eq!(GizmoMode::Scale.display_name(), "Scale");
    }

    #[test]
    fn test_gizmo_mode_shortcut() {
        assert_eq!(GizmoMode::Select.shortcut(), "Q");
        assert_eq!(GizmoMode::Translate.shortcut(), "W");
        assert_eq!(GizmoMode::Rotate.shortcut(), "E");
        assert_eq!(GizmoMode::Scale.shortcut(), "R");
    }
}
