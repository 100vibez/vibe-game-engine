use super::*;

#[test]
fn test_bloom_settings_default() {
    let settings = BloomSettings::default();
    assert_eq!(settings.threshold, 1.0);
    assert_eq!(settings.intensity, 0.04);
    assert_eq!(settings.knee, 0.0);
    assert_eq!(settings.mip_levels, DEFAULT_BLOOM_MIP_LEVELS);
}

#[test]
fn test_bloom_settings_clone() {
    let settings = BloomSettings {
        threshold: 0.5,
        intensity: 2.0,
        knee: 0.2,
        mip_levels: 4,
    };
    let cloned = settings;
    assert_eq!(cloned.threshold, 0.5);
    assert_eq!(cloned.intensity, 2.0);
    assert_eq!(cloned.knee, 0.2);
    assert_eq!(cloned.mip_levels, 4);
}

#[test]
fn test_bloom_params_size() {
    // Verify BloomParams is 32 bytes (two vec4s)
    assert_eq!(std::mem::size_of::<BloomParams>(), 32);
}

#[test]
fn test_bloom_params_new() {
    let params = BloomParams::new(1.0, 0.1, [0.001, 0.002], 1.5, 2, true);
    assert_eq!(params.threshold_knee_texel[0], 1.0);
    assert_eq!(params.threshold_knee_texel[1], 0.1);
    assert_eq!(params.threshold_knee_texel[2], 0.001);
    assert_eq!(params.threshold_knee_texel[3], 0.002);
    assert_eq!(params.intensity_mip_first[0], 1.5);
    assert_eq!(params.intensity_mip_first[1], 2.0);
    assert_eq!(params.intensity_mip_first[2], 1.0); // is_first = true
}

#[test]
fn test_bloom_params_not_first() {
    let params = BloomParams::new(1.0, 0.1, [0.001, 0.002], 1.0, 0, false);
    assert_eq!(params.intensity_mip_first[2], 0.0); // is_first = false
}
