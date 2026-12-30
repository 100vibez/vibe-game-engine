//! Two airs over each other: the fog of a curve by distance and the air of the sky model
//! (REQ-RND-159, criterion 9).
//!
//! A curve is fitted to say all of the air of a scene. The air of the built-in sky comes on
//! top of it and is of the size of a whole curve for open air, so a scene with both shows
//! more air than its curve says, and nothing in the picture tells why.

use vibe_renderer::fog::{FogMode, FogSettings};

/// Remembers whether the message was given for the two airs as they lie now.
#[derive(Debug, Default)]
pub(super) struct TwoAirs {
    said: bool,
}

impl TwoAirs {
    /// Notes the airs of a frame. True when the message is due: once, in the frame in which
    /// the two begin to lie over each other.
    pub fn note(&mut self, fog: &FogSettings, sky_air: bool) -> bool {
        let both = sky_air && draws_a_curve(fog);
        let due = both && !self.said;
        self.said = both;
        due
    }
}

/// Whether `fog` is drawn and follows a curve that has a knot away from the camera.
fn draws_a_curve(fog: &FogSettings) -> bool {
    let away = |knot: &vibe_renderer::fog::FogKnot| knot.distance > 0.0;
    fog.enabled && fog.mode == FogMode::Curve && fog.curve.knots.iter().any(away)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_renderer::fog::{FogCurve, FogKnot};

    fn curve() -> FogSettings {
        FogSettings {
            enabled: true,
            mode: FogMode::Curve,
            curve: FogCurve {
                knots: vec![FogKnot::new(100.0, [0.1; 3])],
                away: None,
            },
            ..FogSettings::default()
        }
    }

    #[test]
    fn req_rnd_159_two_airs_over_each_other_are_said_once() {
        let mut airs = TwoAirs::default();
        assert!(!airs.note(&curve(), false), "a sky without air");
        assert!(airs.note(&curve(), true), "the frame in which both are on");
        assert!(!airs.note(&curve(), true), "not again while they stay");
        assert!(!airs.note(&curve(), false));
        assert!(airs.note(&curve(), true), "again when they come back");
    }

    #[test]
    fn req_rnd_159_other_fog_under_the_air_of_the_sky_is_not_two_airs() {
        let mut airs = TwoAirs::default();
        let exponential = FogSettings {
            mode: FogMode::Exponential,
            ..curve()
        };
        assert!(!airs.note(&exponential, true));
        let off = FogSettings {
            enabled: false,
            ..curve()
        };
        assert!(!airs.note(&off, true));
        let empty = FogSettings {
            curve: FogCurve::default(),
            ..curve()
        };
        assert!(!airs.note(&empty, true), "a curve without knots is no fog");
    }
}
