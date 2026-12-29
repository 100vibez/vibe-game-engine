use std::sync::Arc;

use super::*;
use crate::LightThrough;

#[test]
fn a_feature_that_stays_chosen_is_kept_and_one_that_is_not_is_dropped() {
    let mut config = RenderConfig::default();
    let mut adapting = crate::AutoExposure::default();
    config.exposure = Exposure::Adapting(adapting);
    config.indirect_light = IndirectLight::Probes;
    let mut features = FrameFeatures::default();
    features.update(&config);
    let probes = Arc::clone(&features.indirect_light.as_ref().expect("chosen").node());

    adapting.speed_to_dark = 2.0;
    config.exposure = Exposure::Adapting(adapting);
    config.bloom = Bloom::Glow(crate::BloomSettings::default());
    features.update(&config);
    let kept = features
        .indirect_light
        .as_ref()
        .expect("still chosen")
        .node();
    assert!(Arc::ptr_eq(&probes, &kept));
    let exposure = features.exposure.as_ref().expect("still chosen");
    assert_eq!(exposure.settings().speed_to_dark, 2.0);

    config.indirect_light = IndirectLight::SkyOnly;
    features.update(&config);
    assert!(features.indirect_light.is_none());
}

// ADR-0140: a missing pass of probes is not taken for rest.
// REQ-RND-154, criterion 7
#[test]
fn req_rnd_154_the_first_thin_material_changes_the_shader_only_where_light_passes() {
    let passing = RenderConfig::default();
    assert_eq!(passing.light_through, LightThrough::All);
    let mut none = RenderConfig::default();
    none.light_through = LightThrough::None;

    // No thin material yet: no version of the shader has the code.
    let mut features = FrameFeatures::default();
    assert_eq!(features.light_through(&passing), LightThrough::None);
    // The first one, in a frame that passes no light: nothing is made again.
    assert!(!features.draw_thin(&none));
    assert_eq!(features.light_through(&none), LightThrough::None);
    // The choice changes later: the shader that is made then has the code, without a
    // second word about the material.
    assert_eq!(features.light_through(&passing), LightThrough::All);
    assert!(!features.draw_thin(&passing), "it is said once");

    // The first one in a frame that passes light: the shader is made again, once.
    let mut features = FrameFeatures::default();
    assert!(features.draw_thin(&passing));
    assert!(!features.draw_thin(&passing));
}

#[test]
fn without_a_pass_of_probes_nothing_is_said_to_rest() {
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::SkyOnly;
    let mut features = FrameFeatures::default();
    features.update(&config);
    features.hold_probe_scenes(true);
    assert_eq!(features.probes_rest(), None);

    config.indirect_light = IndirectLight::Probes;
    features.update(&config);
    features.hold_probe_scenes(true);
    // Chosen, but its pass is made in the first frame.
    assert_eq!(features.probes_rest(), None);
    assert!(!features.measures_light());
}
