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
