//! How large and how opaque a marker is drawn: by its distance from the camera, by how much of
//! it the scene hides, and near the centre of the gizmo (REQ-EDITOR-157).

/// The radius of the disc at full size and medium icons, in points (REQ-EDITOR-147).
pub(super) const RADIUS: f32 = 11.0;
/// The distance up to which a marker has its full size, in metres.
const FULL_SIZE_UP_TO: f32 = 5.0;
/// The distance from which a marker has its smallest size.
const SMALLEST_FROM: f32 = 45.0;
/// The smallest size, of the full one.
const SMALLEST: f32 = 0.55;
/// The smallest size in orthographic projection, where the size follows the zoom alone.
const SMALLEST_ORTHOGRAPHIC: f32 = 0.75;
/// The distance from which a marker fades, in perspective.
const FADE_FROM: f32 = 35.0;
/// The distance from which a marker is no longer drawn.
const GONE_FROM: f32 = 70.0;
/// How opaque a marker is where the scene hides it all.
pub(super) const HIDDEN_OPACITY: f32 = 0.35;
/// How opaque a marker is whose disc lies on the centre of the gizmo.
pub(super) const UNDER_GIZMO_OPACITY: f32 = 0.4;
/// The opacity under which a marker is neither drawn nor hit.
pub(super) const INVISIBLE: f32 = 0.05;

/// How a marker at a distance is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sized {
    /// Its size, of the full one.
    pub scale: f32,
    /// How opaque it is, from 0 to 1.
    pub opacity: f32,
}

/// The size and the opacity of a marker at `distance` metres from the camera, or in
/// orthographic projection at the distance of the focus point. In orthographic projection
/// nothing is farther than another, and markers do not fade.
pub(super) fn at_distance(distance: f32, orthographic: bool) -> Sized {
    let far = smoothstep(FULL_SIZE_UP_TO, SMALLEST_FROM, distance);
    let scale = 1.0 + (SMALLEST - 1.0) * far;
    if orthographic {
        return Sized {
            scale: scale.max(SMALLEST_ORTHOGRAPHIC),
            opacity: 1.0,
        };
    }
    Sized {
        scale,
        opacity: 1.0 - smoothstep(FADE_FROM, GONE_FROM, distance),
    }
}

/// The opacity of a marker of opacity `opacity` of which the scene hides the part `hidden`,
/// from 0 to 1: dimmed, never hidden.
pub(super) fn behind(opacity: f32, hidden: f32) -> f32 {
    opacity * (1.0 - (1.0 - HIDDEN_OPACITY) * hidden.clamp(0.0, 1.0))
}

/// 0 below `from`, 1 above `to`, and a smooth curve between.
fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_157_a_near_marker_has_its_full_size_and_a_far_one_is_smaller() {
        assert_eq!(at_distance(1.0, false).scale, 1.0);
        assert_eq!(at_distance(FULL_SIZE_UP_TO, false).scale, 1.0);
        let sizes = [8.0, 15.0, 25.0, 40.0].map(|distance| at_distance(distance, false).scale);
        assert!(sizes.windows(2).all(|pair| pair[1] < pair[0]), "{sizes:?}");
        assert_eq!(at_distance(SMALLEST_FROM, false).scale, SMALLEST);
        assert_eq!(at_distance(500.0, false).scale, SMALLEST);
    }

    #[test]
    fn req_editor_157_a_far_marker_fades() {
        assert_eq!(at_distance(FADE_FROM, false).opacity, 1.0);
        let half = at_distance(f32::midpoint(FADE_FROM, GONE_FROM), false).opacity;
        assert!((half - 0.5).abs() < 1e-4, "{half}");
        assert_eq!(at_distance(GONE_FROM, false).opacity, 0.0);
    }

    #[test]
    fn req_editor_157_in_orthographic_projection_markers_do_not_fade() {
        let far = at_distance(200.0, true);
        assert_eq!(far.opacity, 1.0);
        assert_eq!(far.scale, SMALLEST_ORTHOGRAPHIC);
        assert_eq!(at_distance(3.0, true).scale, 1.0);
    }

    #[test]
    fn req_editor_157_a_hidden_marker_is_dimmed_not_hidden() {
        assert_eq!(behind(1.0, 0.0), 1.0);
        assert!((behind(1.0, 1.0) - HIDDEN_OPACITY).abs() < 1e-6);
        let half = 0.5 * f32::midpoint(1.0, HIDDEN_OPACITY);
        assert!((behind(0.5, 0.5) - half).abs() < 1e-6);
        assert!(behind(1.0, 1.0) > INVISIBLE);
    }
}
