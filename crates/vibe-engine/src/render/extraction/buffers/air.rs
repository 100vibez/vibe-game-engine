//! What the fog and the looks of surfaces in effect say about a frame (REQ-RND-159,
//! REQ-RND-160).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use vibe_renderer::fog::FogUniform;
use vibe_renderer::{any_row_says_something, rows_in_effect, rows_left_out, LookRows, MAX_LOOKS};

/// The bits of all rows that a material can name.
pub(super) const EVERY_ROW: u32 = (1 << (MAX_LOOKS + 1)) - 2;

/// What follows from the air of a frame, both from one view of it: the fog as it is drawn
/// (`fog`, lit) and what that fog reads of the table of the looks ([`rows_in_effect`]).
///
/// First a number that is another one when one of the two changes: a picture of the scene
/// that is kept, as that of a reflection probe, was drawn with them. Of the fog, what is in
/// effect counts ([`FogUniform::in_effect`]): not its light, which follows the lights and the
/// exposure, and not a number that its mode does not read. Fog that is not drawn is all the
/// same, and so is air of a look that the fog does not read. Then the rows that the G-buffer
/// leaves out, as bits ([`rows_left_out`]), of the rows `plain` that have no bands; `None` in
/// a frame that is drawn without looks, because none says anything.
pub(super) fn air_of(fog: &FogUniform, looks: Option<&LookRows>, plain: u32) -> (u64, Option<u32>) {
    let mut hasher = DefaultHasher::new();
    if let Some(read) = fog.in_effect() {
        bytemuck::bytes_of(&read).hash(&mut hasher);
    }
    let read = looks.map(|rows| rows_in_effect(rows, fog));
    let read = read.filter(any_row_says_something);
    read.as_ref().map(bytemuck::bytes_of).hash(&mut hasher);
    let left_out = read.map(|rows| rows_left_out(&rows, plain));
    (hasher.finish(), left_out)
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use vibe_renderer::fog::{FogAway, FogCurve, FogKnot, FogMode, FogSettings};
    use vibe_renderer::{LookAir, LookNames, SurfaceLook, SurfaceLooks};

    use super::*;

    fn curve(depth: f32) -> FogSettings {
        let knots = vec![FogKnot::new(10.0, [depth; 3])];
        FogSettings {
            enabled: true,
            mode: FogMode::Curve,
            curve: FogCurve { knots, away: None },
            ..FogSettings::default()
        }
    }

    /// The table of a look with the air `depth` and, away from the sun, `away`.
    fn rows_of(depth: f32, away: f32) -> LookRows {
        let air = LookAir {
            depth: [depth; 3],
            away: Some([away; 3]),
        };
        let look = SurfaceLook {
            air: Some(air),
            ..SurfaceLook::named("deep")
        };
        LookNames::default().rows(&SurfaceLooks {
            looks: vec![look],
            default_look: None,
        })
    }

    fn rows(depth: f32) -> LookRows {
        rows_of(depth, depth)
    }

    fn air_version(fog: &FogUniform, looks: Option<&LookRows>) -> u64 {
        air_of(fog, looks, 0).0
    }

    // What a kept picture of the scene is drawn again for (REQ-RND-159, REQ-RND-160).
    #[test]
    fn req_rnd_159_the_version_of_the_air_follows_the_fog_and_the_looks_and_not_their_light() {
        let version =
            |fog: &FogSettings, looks: f32| air_version(&FogUniform::from(fog), Some(&rows(looks)));
        let before = version(&curve(0.1), 0.2);
        assert_eq!(before, version(&curve(0.1), 0.2), "the same air");
        assert_ne!(before, version(&curve(0.2), 0.2), "a depth of the curve");
        assert_ne!(before, version(&curve(0.1), 0.3), "the air of a look");
        let fog = FogUniform::from(&curve(0.1));
        assert_ne!(before, air_version(&fog, None), "no looks");
        // The light of the fog follows the exposure, which can change in every frame.
        let lit = fog.lit_by(Some((Vec3::X, Vec3::ONE)), Vec3::splat(0.5));
        assert_eq!(before, air_version(&lit, Some(&rows(0.2))));
        let off = |density| FogSettings {
            enabled: false,
            density,
            ..curve(0.1)
        };
        assert_eq!(version(&off(0.1), 0.2), version(&off(0.9), 0.2), "no fog");
    }

    // REQ-RND-160, criteria 3 and 5: air of a look that the fog does not read draws no probe.
    #[test]
    fn req_rnd_160_the_version_of_the_air_leaves_out_air_of_a_look_that_the_fog_does_not_read() {
        let version =
            |fog: &FogUniform, air: [f32; 2]| air_version(fog, Some(&rows_of(air[0], air[1])));
        let same = |fog: &FogUniform, air| version(fog, [0.2, 0.2]) == version(fog, air);
        let mut settings = curve(0.1);
        let one = FogUniform::from(&settings);
        assert!(same(&one, [0.2, 0.4]), "air away from the sun, one colour");
        assert!(!same(&one, [0.3, 0.2]), "air towards the sun");
        settings.curve.away = Some(FogAway::default());
        let two = FogUniform::from(&settings);
        assert!(same(&two.lit_by(None, Vec3::ZERO), [0.2, 0.4]), "no sun");
        let lit = two.lit_by(Some((Vec3::X, Vec3::ONE)), Vec3::ZERO);
        assert!(!same(&lit, [0.2, 0.4]), "two colours under a sun");
        settings.enabled = false;
        assert!(same(&FogUniform::from(&settings), [0.3, 0.4]), "no fog");
    }

    // Numbers that the mode of the fog does not read change no picture (REQ-RND-159,
    // criterion 3), so a kept picture is not drawn again for them.
    #[test]
    fn req_rnd_159_the_version_of_the_air_leaves_out_what_the_mode_of_the_fog_ignores() {
        let version = |fog: &FogSettings| air_version(&FogUniform::from(fog), None);
        let other = FogSettings {
            density: 0.25,
            start: 3.0,
            end: 9.0,
            height_falloff: 0.4,
            base_height: 1.0,
            clear_distance: 2.0,
            ..curve(0.1)
        };
        assert_eq!(version(&curve(0.1)), version(&other), "under a curve");
        let exponential = |density| FogSettings {
            mode: FogMode::Exponential,
            density,
            ..curve(0.1)
        };
        let thicker = version(&exponential(0.25));
        assert_ne!(
            version(&exponential(0.01)),
            thicker,
            "a density that is read"
        );
    }
}
