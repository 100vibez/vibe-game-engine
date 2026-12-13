//! How loud a sound placed in the world is heard, and from which side (ADR-0027).
//!
//! These are pure functions of positions and settings, so that they are tested without a
//! sound device. The engine calls [`heard`] for every sound in every frame.

use glam::{Quat, Vec3};

use crate::components::{AudioSource, Rolloff};

/// The smallest distance of full loudness, in metres. A smaller `min_distance` counts as
/// this, so that the inverse rolloff never divides by zero.
pub const SMALLEST_MIN_DISTANCE: f32 = 0.01;

/// A horizontal distance below which a sound is heard in the middle, in metres. A sound
/// straight above or below the listener has no side.
const NO_SIDE: f32 = 1.0e-4;

/// How a sound placed in the world is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    /// The factor on the amplitude for the distance, from 0 to 1.
    pub gain: f32,
    /// The side, from -1 (all left) through 0 (the middle) to 1 (all right).
    pub pan: f32,
}

impl Heard {
    /// A sound at full loudness in the middle, as a sound that is not placed.
    pub const MIDDLE: Self = Self {
        gain: 1.0,
        pan: 0.0,
    };

    /// A sound that is not heard.
    pub const SILENT: Self = Self {
        gain: 0.0,
        pan: 0.0,
    };
}

/// The factor on the amplitude of a sound at `distance` metres from the listener.
///
/// It is 1 up to `min_distance` and 0 from `max_distance` on. In between it follows the
/// rolloff: `min_distance / distance` for [`Rolloff::Inverse`], a straight line for
/// [`Rolloff::Linear`]. A `min_distance` below [`SMALLEST_MIN_DISTANCE`] counts as that, and a
/// `max_distance` below `min_distance` counts as `min_distance`.
///
/// ```
/// use vibe_audio::{distance_gain, Rolloff};
///
/// assert_eq!(distance_gain(Rolloff::Inverse, 1.0, 500.0, 0.5), 1.0);
/// assert_eq!(distance_gain(Rolloff::Inverse, 1.0, 500.0, 4.0), 0.25);
/// assert_eq!(distance_gain(Rolloff::Linear, 2.0, 10.0, 6.0), 0.5);
/// assert_eq!(distance_gain(Rolloff::Inverse, 1.0, 500.0, 500.0), 0.0);
/// ```
#[must_use]
pub fn distance_gain(rolloff: Rolloff, min_distance: f32, max_distance: f32, distance: f32) -> f32 {
    let min = min_distance.max(SMALLEST_MIN_DISTANCE);
    let max = max_distance.max(min);
    if distance.is_nan() || distance >= max {
        return 0.0;
    }
    if distance <= min {
        return 1.0;
    }
    match rolloff {
        Rolloff::Inverse => min / distance,
        Rolloff::Linear => 1.0 - (distance - min) / (max - min),
    }
}

/// The side of a sound at `source` for a listener at `position` with `rotation`, from -1
/// (left) to 1 (right).
///
/// The listener looks along its -Z axis and has its right along +X, as a camera of the
/// engine. Only the horizontal direction counts, in the plane of the listener's X and Z
/// axes: a sound 45 degrees to the right is at 0.71, one straight to the right at 1. A
/// sound straight above, below or at the listener is in the middle.
#[must_use]
pub fn pan_of(position: Vec3, rotation: Quat, source: Vec3) -> f32 {
    let local = rotation.inverse() * (source - position);
    let across = local.x.hypot(local.z);
    if across.is_nan() || across < NO_SIDE {
        return 0.0;
    }
    (local.x / across).clamp(-1.0, 1.0)
}

/// How a source at `source_position` is heard by a listener at `listener_position` with
/// `listener_rotation`. A source that is not spatial is heard in the middle at full
/// loudness.
#[must_use]
pub fn heard(
    source: &AudioSource,
    source_position: Vec3,
    listener_position: Vec3,
    listener_rotation: Quat,
) -> Heard {
    if !source.spatial {
        return Heard::MIDDLE;
    }
    let distance = source_position.distance(listener_position);
    let gain = distance_gain(
        source.rolloff,
        source.min_distance,
        source.max_distance,
        distance,
    );
    if gain == 0.0 {
        return Heard::SILENT;
    }
    Heard {
        gain,
        pan: pan_of(listener_position, listener_rotation, source_position),
    }
}

/// The factors on the left and the right channel for a side `pan` (-1 to 1).
///
/// The pan law keeps the power: the squares of the two factors add up to 2 for every side.
/// In the middle both are 1, so a sound in front of the listener is as loud as one that is
/// not placed; all to one side, that side is 1.41 (3 dB more) and the other is 0.
///
/// ```
/// use vibe_audio::channel_gains;
///
/// assert_eq!(channel_gains(0.0), (1.0, 1.0));
/// let (left, right) = channel_gains(1.0);
/// assert_eq!(left, 0.0);
/// assert!((right - 2f32.sqrt()).abs() < 1e-6);
/// ```
#[must_use]
pub fn channel_gains(pan: f32) -> (f32, f32) {
    let pan = if pan.is_nan() {
        0.0
    } else {
        pan.clamp(-1.0, 1.0)
    };
    ((1.0 - pan).sqrt(), (1.0 + pan).sqrt())
}
