//! How fast the light that bounces may change in the picture (REQ-RND-105, ADR-0184).

use serde::{Deserialize, Serialize};

/// How much a tone curve can make a step in the dark larger.
const TONE_CURVE: f32 = 2.0;
/// Up to this many frames in a second each may take a whole step.
const WHOLE_STEPS: f32 = 60.0;
/// The least step above 0. With it, black to white takes more than a minute. Smaller ones would
/// keep the picture changing, and the editor drawing, for longer than anybody waits.
const LEAST_STEP: f32 = 0.1;
/// Whole steps of the default size in which a probe comes into use or falls out of it.
const FRAMES_OF_A_SHARE: f32 = 30.0;

/// How evenly the light that bounces changes: a setting that an entity of the scene carries,
/// as it carries the fog.
///
/// Light that bounces is measured over many frames, and what is measured can change at once:
/// when a lamp is switched, when a place comes into view or when objects arrive. The picture
/// goes towards it in small steps. Smaller steps are seen less, and the light arrives later.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneBouncedLight {
    /// The most that bounced light may change a part of the picture in one frame, in steps of
    /// the 255 between black and white. At more than 60 frames a second each frame takes a
    /// smaller part, so that the light arrives as fast as at 60. 0 shows at once what was
    /// measured. Steps above 0 and below 0.1 count as 0.1.
    ///
    /// Default: 2
    pub largest_step: f32,
    /// How often each probe measures the light before the scene is shown, for at most 2 seconds.
    /// Fewer show the scene sooner, and its light is less exact in the first pictures. 0 shows
    /// it at once. The probes rest after 140, and in scenes with white walls after up to 400.
    ///
    /// Default: 40
    pub rounds_before_picture: u32,
}
vibe_core::resource!(SceneBouncedLight);

impl Default for SceneBouncedLight {
    fn default() -> Self {
        Self {
            largest_step: 2.0,
            rounds_before_picture: 40,
        }
    }
}

/// The most that the probes may change in a frame, as surfaces read them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Steps {
    /// The light, in a picture whose values go from 0 to 1 and that has no tone curve.
    pub light: f32,
    /// How much a probe counts, from 0 to 1.
    pub share: f32,
}

impl SceneBouncedLight {
    /// The steps of a frame that took `seconds`, or `None` when light may change at once.
    /// Without a time, as while a game is paused, the frame takes a whole step.
    pub(crate) fn steps(self, seconds: f32) -> Option<Steps> {
        let part = if seconds > 0.0 {
            (seconds * WHOLE_STEPS).min(1.0)
        } else {
            1.0
        };
        let default = Self::default().largest_step;
        let step = self.largest_step.max(LEAST_STEP) * part;
        (self.largest_step > 0.0).then(|| Steps {
            light: step / 255.0 / TONE_CURVE,
            share: step / default / FRAMES_OF_A_SHARE,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_steps(seconds: f32) -> Steps {
        let light = SceneBouncedLight::default();
        light.steps(seconds).expect("light changes evenly")
    }

    #[test]
    fn req_rnd_105_no_frame_takes_more_than_the_largest_step() {
        let whole = default_steps(1.0 / 60.0);
        assert!((whole.light * 255.0 * TONE_CURVE - 2.0).abs() < 1e-4);
        assert_eq!(default_steps(1.0 / 30.0), default_steps(1.0));
        assert_eq!(default_steps(1.0 / 30.0), default_steps(0.0));
        assert!((default_steps(1.0 / 30.0).light - whole.light).abs() < 1e-6);
    }

    #[test]
    fn req_rnd_105_above_60_frames_a_second_light_takes_as_long_as_at_60() {
        let (at_60, at_120) = (default_steps(1.0 / 60.0), default_steps(1.0 / 120.0));
        assert!((2.0 * at_120.light - at_60.light).abs() < 1e-6);
        assert!((2.0 * at_120.share - at_60.share).abs() < 1e-6);
    }

    // With a step near 0 the picture would go on changing, and the editor drawing, for minutes.
    #[test]
    fn req_rnd_105_a_step_is_never_smaller_than_the_least() {
        let steps = |largest_step| {
            let light = SceneBouncedLight {
                largest_step,
                ..Default::default()
            };
            light.steps(1.0 / 60.0).expect("light changes evenly")
        };
        assert_eq!(steps(0.001), steps(0.1));
        assert!(steps(0.2).light > steps(0.1).light);
    }

    #[test]
    fn req_rnd_105_without_a_step_light_changes_at_once() {
        for largest_step in [0.0, -1.0, f32::NAN] {
            let light = SceneBouncedLight {
                largest_step,
                ..Default::default()
            };
            assert_eq!(light.steps(0.016), None);
        }
    }
}
