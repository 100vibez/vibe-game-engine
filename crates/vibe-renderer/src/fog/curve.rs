//! The fog by a curve of optical depth by distance, for each colour, with a second colour for
//! what is seen away from the sun (REQ-RND-159, ADR-0229).

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The most knots that the shader reads of a [`FogCurve`].
pub const MAX_FOG_KNOTS: usize = 24;

/// How many knots the curve that was read last holds beyond [`MAX_FOG_KNOTS`]. The curve of a
/// scene is read in every frame, and the message about a curve that holds too many is for
/// the scene, not for each of its frames.
static LEFT_OUT: AtomicUsize = AtomicUsize::new(0);

/// Notes in `noted` that a curve was read of which `left_out` knots are not kept, and says
/// whether the message about them is due: when there are any and the curve read before did
/// not leave out as many. A curve that is read again and again is said once, one that grows
/// or shrinks is said again, and so is one that comes back after a curve that had room.
pub(super) fn left_out_is_news(left_out: usize, noted: &AtomicUsize) -> bool {
    noted.swap(left_out, Ordering::Relaxed) != left_out && left_out > 0
}

/// One knot of a [`FogCurve`]: how much fog lies between the camera and a distance.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FogKnot {
    /// The distance from the camera along its ray, in metres.
    pub distance: f32,
    /// The optical depth of the fog up to there for red, green and blue: of the light of a
    /// place at that distance, `exp(-depth)` comes through. Not below 0.
    pub depth: [f32; 3],
    /// The same on a ray that looks away from the sun, where the curve has an
    /// [`away`](FogCurve::away). `None`: as `depth`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away: Option<[f32; 3]>,
}

impl FogKnot {
    /// A knot with the same depth towards the sun and away from it.
    #[must_use]
    pub fn new(distance: f32, depth: [f32; 3]) -> Self {
        Self {
            distance,
            depth,
            away: None,
        }
    }

    /// The same knot with another depth on a ray that looks away from the sun.
    #[must_use]
    pub fn with_away(mut self, depth: [f32; 3]) -> Self {
        self.away = Some(depth);
        self
    }
}

/// What the fog of a [`FogCurve`] is where the camera looks away from the sun.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FogAway {
    /// The colour of the fog there, as [`FogSettings::color`](super::FogSettings::color) is
    /// its colour towards the sun.
    pub color: [f32; 3],
    /// The angle between a ray and the direction towards the sun, in degrees, up to which the
    /// fog is wholly that towards the sun.
    pub towards_until: f32,
    /// The angle from which it is wholly that away from the sun. Between the two the results
    /// are blended with a smooth step of the cosine.
    pub away_from: f32,
}

impl Default for FogAway {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0],
            towards_until: 30.0,
            away_from: 130.0,
        }
    }
}

/// The fog by distance, for [`FogMode::Curve`](super::FogMode::Curve): the optical depth for
/// each colour at knots, straight between them.
///
/// The depth is 0 at the camera and rises straight to the first knot. Beyond the last knot it
/// goes on with the last slope, so a curve of one knot is fog of one density for each colour.
/// A curve without a knot away from the camera is no fog. The shader reads the
/// [`MAX_FOG_KNOTS`] nearest knots, the one at the camera among them.
///
/// The height falloff, the density and the clear distance of the fog play no part in this
/// mode: the curve says all of it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FogCurve {
    /// The knots. They are read in the order of their distances. Of knots at the same
    /// distance the later one counts.
    pub knots: Vec<FogKnot>,
    /// A second colour, and the second depths of the knots, for what is seen away from the
    /// sun. `None`: one colour and one depth in every direction. Without a sun in the scene
    /// the fog is that towards the sun everywhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away: Option<FogAway>,
}

impl FogCurve {
    /// The knots as the shader reads them: the one at the camera, without depth, then those
    /// away from it by distance, at most [`MAX_FOG_KNOTS`] in all. Of knots at one distance
    /// the later one of the list is read. None where no knot is away from the camera.
    pub(super) fn read(&self) -> Vec<FogKnot> {
        let away_from_camera = |knot: &&FogKnot| knot.distance.is_finite() && knot.distance > 0.0;
        let mut knots: Vec<FogKnot> = self
            .knots
            .iter()
            .filter(away_from_camera)
            .copied()
            .collect();
        if knots.is_empty() {
            return knots;
        }
        knots.push(FogKnot::new(0.0, [0.0; 3]));
        knots.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        // Two depths at one distance have no slope between them. The sort keeps the order of
        // the list, and the later knot takes the place of the one before it.
        knots.dedup_by(|later, kept| {
            let same = later.distance == kept.distance;
            if same {
                *kept = *later;
            }
            same
        });
        let left_out = knots.len().saturating_sub(MAX_FOG_KNOTS);
        if left_out_is_news(left_out, &LEFT_OUT) {
            log::warn!("A fog curve holds at most {MAX_FOG_KNOTS} knots; {left_out} are left out");
        }
        knots.truncate(MAX_FOG_KNOTS);
        knots
    }
}
