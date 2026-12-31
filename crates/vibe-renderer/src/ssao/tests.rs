//! Tests of the settings of ambient occlusion.

use super::*;

// REQ-RND-017, criterion 6
#[test]
fn higher_levels_look_at_more_places() {
    let samples = |settings: SsaoSettings| settings.slices * settings.steps;
    let low = samples(SsaoSettings::low_quality());
    let medium = samples(SsaoSettings::medium_quality());
    let high = samples(SsaoSettings::high_quality());
    assert!(low < medium && medium < high);
}

#[test]
fn uniforms_have_a_size_that_shaders_accept() {
    assert_eq!(std::mem::size_of::<SsaoParams>() % 16, 0);
    assert_eq!(std::mem::size_of::<SsaoCameraUniform>() % 16, 0);
}

// REQ-RND-177, criterion 2
#[test]
fn only_a_part_greater_than_zero_limits_the_reach() {
    let limit = |largest_reach| {
        let settings = SsaoSettings {
            largest_reach,
            ..SsaoSettings::default()
        };
        settings.reach_limit()
    };
    assert_eq!(limit(Some(0.1)), 0.1);
    let without = [
        None,
        Some(0.0),
        Some(-0.1),
        Some(f32::NAN),
        Some(f32::INFINITY),
    ];
    assert_eq!(without.map(limit), [NO_LIMIT; 5]);
    for level in [
        SsaoSettings::low_quality(),
        SsaoSettings::medium_quality(),
        SsaoSettings::high_quality(),
    ] {
        assert_eq!(level.largest_reach, None);
    }
}
