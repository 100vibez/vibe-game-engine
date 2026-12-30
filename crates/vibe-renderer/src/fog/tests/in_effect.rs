//! What of the fog a picture depends on: the numbers that its mode reads (REQ-RND-159).
use super::*;

fn fog(mode: FogMode) -> FogSettings {
    FogSettings {
        enabled: true,
        mode,
        lit: false,
        curve: FogCurve {
            knots: vec![FogKnot::new(10.0, [0.1; 3]).with_away([0.2; 3])],
            away: None,
        },
        ..FogSettings::default()
    }
}

/// The bytes of what is in effect of a fog, lit by a sun or by none.
fn read(fog: &FogSettings, sun: bool) -> Option<Vec<u8>> {
    let sun = sun.then_some((Vec3::X, Vec3::ONE));
    let uniform = FogUniform::from(fog).lit_by(sun, Vec3::splat(0.5));
    uniform
        .in_effect()
        .map(|read| bytemuck::bytes_of(&read).to_vec())
}

/// Whether a picture depends on a change of the fog `before`.
fn counts(before: &FogSettings, change: impl FnOnce(&mut FogSettings)) -> bool {
    let mut after = before.clone();
    change(&mut after);
    read(before, true) != read(&after, true)
}

#[test]
fn req_rnd_159_fog_that_is_not_drawn_has_nothing_in_effect() {
    let off = FogSettings {
        enabled: false,
        ..fog(FogMode::Exponential)
    };
    assert_eq!(read(&off, true), None);
    let mut no_knot = fog(FogMode::Curve);
    no_knot.curve.knots.clear();
    assert_eq!(read(&no_knot, true), None, "a curve without a knot");
    assert!(read(&fog(FogMode::Curve), true).is_some());
}

// Criterion 3: the numbers of the other modes change no picture of a curve.
#[test]
fn req_rnd_159_a_curve_has_its_knots_in_effect_and_no_number_of_the_other_modes() {
    let curve = fog(FogMode::Curve);
    assert!(!counts(&curve, |fog| fog.density = 0.25));
    assert!(!counts(&curve, |fog| (fog.start, fog.end) = (3.0, 9.0)));
    assert!(!counts(&curve, |fog| fog.height_falloff = 0.4));
    assert!(!counts(&curve, |fog| fog.base_height = 1.0));
    assert!(!counts(&curve, |fog| fog.clear_distance = 2.0));
    assert!(!counts(&curve, |fog| fog.anisotropy = 0.1), "it is not lit");
    assert!(counts(&curve, |fog| fog.curve.knots[0].depth = [0.3; 3]));
    assert!(counts(&curve, |fog| fog.curve.knots[0].distance = 20.0));
    assert!(counts(&curve, |fog| fog.color = [0.5; 3]));
    assert!(counts(&curve, |fog| fog.over_sky = false));
    assert!(counts(&curve, |fog| fog.lit = true));
}

// Criterion 5: the second depths count only with a second colour and a sun.
#[test]
fn req_rnd_159_the_second_depths_are_in_effect_with_a_second_colour_and_a_sun() {
    let away = |fog: &mut FogSettings| fog.curve.knots[0].away = Some([0.7; 3]);
    assert!(!counts(&fog(FogMode::Curve), away), "one colour");
    let mut two = fog(FogMode::Curve);
    two.curve.away = Some(FogAway::default());
    assert!(counts(&two, away));
    assert!(counts(&two, |fog| fog.curve.away = None));
    let mut other = two.clone();
    away(&mut other);
    assert_eq!(read(&two, false), read(&other, false), "without a sun");
}

#[test]
fn req_rnd_159_the_other_modes_have_in_effect_what_each_reads() {
    let linear = fog(FogMode::Linear);
    assert!(!counts(&linear, |fog| fog.density = 0.25));
    assert!(!counts(&linear, |fog| fog.clear_distance = 2.0));
    assert!(counts(&linear, |fog| fog.start = 3.0));
    assert!(counts(&linear, |fog| fog.end = 9.0));
    assert!(counts(&linear, |fog| fog.height_falloff = 0.4));
    for mode in [FogMode::Exponential, FogMode::ExponentialSquared] {
        let thick = fog(mode);
        assert!(!counts(&thick, |fog| (fog.start, fog.end) = (3.0, 9.0)));
        assert!(!counts(&thick, |fog| fog.curve.knots[0].depth = [0.3; 3]));
        assert!(counts(&thick, |fog| fog.density = 0.25));
        assert!(counts(&thick, |fog| fog.clear_distance = 2.0));
        assert!(counts(&thick, |fog| fog.base_height = 1.0));
        assert!(!counts(&thick, |fog| fog.anisotropy = 0.1), "it is not lit");
        let lit = FogSettings { lit: true, ..thick };
        assert!(counts(&lit, |fog| fog.anisotropy = 0.1));
    }
}

// The light on the fog follows the lights and the exposure, which a kept picture follows by
// other means.
#[test]
fn req_rnd_159_the_light_on_the_fog_is_not_in_effect() {
    let fog = FogSettings {
        lit: true,
        ..fog(FogMode::Exponential)
    };
    assert_eq!(read(&fog, true), read(&fog, false));
}
