use super::*;

#[test]
fn test_hammersley_sequence() {
    // First point should be at (0, 0)
    let p0 = hammersley(0, 16);
    assert!((p0.x - 0.0).abs() < 0.01);
    assert!((p0.y - 0.0).abs() < 0.01);

    // Points should be in [0, 1]
    for i in 0..16 {
        let p = hammersley(i, 16);
        assert!(p.x >= 0.0 && p.x <= 1.0);
        assert!(p.y >= 0.0 && p.y <= 1.0);
    }
}

#[test]
fn test_radical_inverse_vdc() {
    // Check some known values
    assert!((radical_inverse_vdc(0) - 0.0).abs() < 0.0001);
    assert!((radical_inverse_vdc(1) - 0.5).abs() < 0.0001);
    assert!((radical_inverse_vdc(2) - 0.25).abs() < 0.0001);
    assert!((radical_inverse_vdc(3) - 0.75).abs() < 0.0001);
}

#[test]
fn test_importance_sample_ggx() {
    // With xi = (0, 0), should get the pole (0, 0, 1)
    let h = importance_sample_ggx(glam::Vec2::ZERO, 0.5);
    assert!((h.z - 1.0).abs() < 0.01, "H should be close to (0,0,1)");

    // All samples should be normalized
    for i in 0..16 {
        let xi = hammersley(i, 16);
        let h = importance_sample_ggx(xi, 0.5);
        let len = h.length();
        assert!(
            (len - 1.0).abs() < 0.01,
            "H should be normalized, got length {len}"
        );
    }
}

#[test]
fn test_geometry_smith() {
    // At grazing angles, G should approach 0
    let g_grazing = geometry_smith(0.01, 0.5, 0.5);
    assert!(g_grazing < 0.1, "G should be small at grazing angles");

    // At normal incidence with low roughness, G should be close to 1
    let g_normal = geometry_smith(1.0, 1.0, 0.01);
    assert!(
        g_normal > 0.9,
        "G should be close to 1 for smooth surfaces at normal incidence"
    );
}

#[test]
fn test_integrate_brdf_returns_valid_range() {
    // Test various configurations
    let test_cases = [
        (0.1, 0.1), // Low angle, smooth
        (0.5, 0.5), // Medium
        (0.9, 0.9), // High angle, rough
        (0.1, 0.9), // Low angle, rough
        (0.9, 0.1), // High angle, smooth
    ];

    for (n_dot_v, roughness) in test_cases {
        let (scale, bias) = integrate_brdf(n_dot_v, roughness, 256);

        // Scale and bias should be non-negative
        assert!(
            scale >= 0.0,
            "Scale should be >= 0 for NdotV={n_dot_v}, r={roughness}"
        );
        assert!(
            bias >= 0.0,
            "Bias should be >= 0 for NdotV={n_dot_v}, r={roughness}"
        );

        // Scale + bias should not exceed 1.0 significantly (energy conservation)
        // Allow some tolerance for numerical integration
        assert!(
            scale + bias <= 1.5,
            "Scale + bias should be reasonable for NdotV={}, r={}: got {} + {} = {}",
            n_dot_v,
            roughness,
            scale,
            bias,
            scale + bias
        );
    }
}

#[test]
fn test_f32_to_f16() {
    // Test zero
    assert_eq!(f32_to_f16(0.0), 0);

    // Test one
    let one = f32_to_f16(1.0);
    // f16 representation of 1.0 is 0x3C00
    assert_eq!(one, 0x3C00);

    // Test small positive value
    let small = f32_to_f16(0.5);
    // f16 representation of 0.5 is 0x3800
    assert_eq!(small, 0x3800);

    // Test negative
    let neg = f32_to_f16(-1.0);
    // Should have sign bit set
    assert_eq!(neg, 0xBC00);
}

#[test]
fn test_generate_brdf_lut_data() {
    // Generate a small LUT for testing
    let size = 4;
    let sample_count = 64;
    let data = generate_brdf_lut_data(size, sample_count);

    // Should have size * size * 2 values (RG format)
    assert_eq!(data.len(), (size * size * 2) as usize);

    // All values should be valid f16
    for &value in &data {
        // Check it's not NaN (0x7E00 is the smallest NaN)
        let is_nan = (value & 0x7C00) == 0x7C00 && (value & 0x03FF) != 0;
        assert!(!is_nan, "LUT should not contain NaN values");
    }
}
