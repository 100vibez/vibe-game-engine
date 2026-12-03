//! Tests of the settings and samples of ambient occlusion.

use super::*;

#[test]
fn test_ssao_settings_default() {
    let settings = SsaoSettings::default();
    assert_eq!(settings.radius, DEFAULT_SSAO_RADIUS);
    assert_eq!(settings.bias, DEFAULT_SSAO_BIAS);
    assert_eq!(settings.intensity, DEFAULT_SSAO_INTENSITY);
    assert_eq!(settings.sample_count, DEFAULT_SSAO_SAMPLE_COUNT);
    assert_eq!(settings.blur_radius, DEFAULT_BLUR_RADIUS);
    assert!(settings.enabled);
}

// REQ-RND-017, criterion 6
#[test]
fn test_ssao_settings_presets() {
    let low = SsaoSettings::low_quality();
    let medium = SsaoSettings::medium_quality();
    let high = SsaoSettings::high_quality();

    assert!(low.sample_count < medium.sample_count);
    assert!(medium.sample_count < high.sample_count);
}

#[test]
fn test_generate_hemisphere_samples() {
    let samples = generate_hemisphere_samples(32);
    assert_eq!(samples.len(), 32);

    for sample in &samples {
        // All samples should be in the positive Z hemisphere
        assert!(sample[2] >= 0.0, "Sample Z should be positive");

        // Samples should be normalized (or scaled down from normalized)
        let len = (sample[0] * sample[0] + sample[1] * sample[1] + sample[2] * sample[2]).sqrt();
        assert!(len <= 1.0 + 0.001, "Sample length should be <= 1.0");
        assert!(len >= 0.1 - 0.001, "Sample length should be >= 0.1");
    }
}

#[test]
fn test_generate_hemisphere_samples_clamped() {
    let samples = generate_hemisphere_samples(100);
    assert_eq!(samples.len(), MAX_SSAO_SAMPLES);
}

#[test]
fn test_hammersley_sequence() {
    let p0 = hammersley(0, 16);
    assert!((p0.0 - 0.0).abs() < 0.01);
    assert!((p0.1 - 0.0).abs() < 0.01);

    for i in 0..16 {
        let p = hammersley(i, 16);
        assert!(p.0 >= 0.0 && p.0 <= 1.0);
        assert!(p.1 >= 0.0 && p.1 <= 1.0);
    }
}

#[test]
fn test_radical_inverse_vdc() {
    assert!((radical_inverse_vdc(0) - 0.0).abs() < 0.0001);
    assert!((radical_inverse_vdc(1) - 0.5).abs() < 0.0001);
    assert!((radical_inverse_vdc(2) - 0.25).abs() < 0.0001);
    assert!((radical_inverse_vdc(3) - 0.75).abs() < 0.0001);
}

#[test]
fn test_lerp() {
    assert!((lerp(0.0, 1.0, 0.0) - 0.0).abs() < 0.0001);
    assert!((lerp(0.0, 1.0, 0.5) - 0.5).abs() < 0.0001);
    assert!((lerp(0.0, 1.0, 1.0) - 1.0).abs() < 0.0001);
    assert!((lerp(10.0, 20.0, 0.25) - 12.5).abs() < 0.0001);
}

#[test]
fn test_ssao_params_size() {
    // Ensure the struct is properly aligned for GPU
    let size = std::mem::size_of::<SsaoParams>();
    assert_eq!(size % 16, 0, "SsaoParams should be 16-byte aligned");
}

#[test]
fn test_ssao_camera_uniform_size() {
    let size = std::mem::size_of::<SsaoCameraUniform>();
    assert_eq!(size % 16, 0, "SsaoCameraUniform should be 16-byte aligned");
}
