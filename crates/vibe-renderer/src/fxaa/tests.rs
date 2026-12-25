use super::*;

#[test]
fn test_fxaa_quality_iterations() {
    assert_eq!(FxaaQuality::Low.iterations(), 3);
    assert_eq!(FxaaQuality::Medium.iterations(), 5);
    assert_eq!(FxaaQuality::High.iterations(), 8);
    assert_eq!(FxaaQuality::Ultra.iterations(), 12);
}

#[test]
fn test_fxaa_quality_conversion() {
    assert_eq!(FxaaQuality::Low.as_u32(), 0);
    assert_eq!(FxaaQuality::Medium.as_u32(), 1);
    assert_eq!(FxaaQuality::High.as_u32(), 2);
    assert_eq!(FxaaQuality::Ultra.as_u32(), 3);

    assert_eq!(FxaaQuality::from_u32(0), FxaaQuality::Low);
    assert_eq!(FxaaQuality::from_u32(1), FxaaQuality::Medium);
    assert_eq!(FxaaQuality::from_u32(2), FxaaQuality::High);
    assert_eq!(FxaaQuality::from_u32(3), FxaaQuality::Ultra);
    assert_eq!(FxaaQuality::from_u32(255), FxaaQuality::Ultra); // Clamps
}

#[test]
fn test_fxaa_settings_default() {
    let settings = FxaaSettings::default();
    assert_eq!(settings.quality, FxaaQuality::Medium);
    assert!((settings.edge_threshold - 0.166).abs() < 0.001);
    assert!((settings.edge_threshold_min - 0.0833).abs() < 0.001);
    assert!((settings.subpixel_quality - 0.75).abs() < 0.001);
}

#[test]
fn test_fxaa_settings_with_quality() {
    let settings = FxaaSettings::with_quality(FxaaQuality::Ultra);
    assert_eq!(settings.quality, FxaaQuality::Ultra);
}

#[test]
fn test_fxaa_settings_performance() {
    let settings = FxaaSettings::performance();
    assert_eq!(settings.quality, FxaaQuality::Low);
    assert!(settings.edge_threshold > 0.166); // More relaxed
    assert!(settings.subpixel_quality < 0.75); // Less blurring
}

#[test]
fn test_fxaa_settings_quality() {
    let settings = FxaaSettings::quality();
    assert_eq!(settings.quality, FxaaQuality::Ultra);
    assert!(settings.edge_threshold < 0.166); // Tighter
    assert!(settings.subpixel_quality > 0.75); // More blurring
}

#[test]
fn test_fxaa_settings_clamping() {
    let settings = FxaaSettings::default()
        .set_edge_threshold(0.0) // Too low
        .set_edge_threshold_min(1.0) // Too high
        .set_subpixel_quality(2.0); // Too high

    assert!((settings.edge_threshold - 0.063).abs() < 0.001); // Clamped to min
    assert!((settings.edge_threshold_min - 0.0833).abs() < 0.001); // Clamped to max
    assert!((settings.subpixel_quality - 1.0).abs() < 0.001); // Clamped to max
}

#[test]
fn test_fxaa_params_size() {
    // 2 floats (8) + 3 floats (12) + 1 u32 (4) + 2 floats padding (8) = 32 bytes
    assert_eq!(std::mem::size_of::<FxaaParams>(), 32);
}

#[test]
fn test_fxaa_params_new() {
    let settings = FxaaSettings::with_quality(FxaaQuality::High);
    let params = FxaaParams::new(&settings, 1920, 1080);

    assert!((params.texel_size[0] - 1.0 / 1920.0).abs() < 0.00001);
    assert!((params.texel_size[1] - 1.0 / 1080.0).abs() < 0.00001);
    assert_eq!(params.quality_preset, 2); // High
}

#[test]
fn test_fxaa_params_update_resolution() {
    let mut params = FxaaParams::default();
    params.update_resolution(3840, 2160);

    assert!((params.texel_size[0] - 1.0 / 3840.0).abs() < 0.00001);
    assert!((params.texel_size[1] - 1.0 / 2160.0).abs() < 0.00001);
}

#[test]
fn test_fxaa_params_update_settings() {
    let mut params = FxaaParams::default();
    let settings = FxaaSettings::quality();
    params.update_settings(&settings);

    assert_eq!(params.quality_preset, FxaaQuality::Ultra.as_u32());
    assert!((params.edge_threshold - settings.edge_threshold).abs() < 0.001);
}

#[test]
fn test_fxaa_settings_serialization() {
    let settings = FxaaSettings::with_quality(FxaaQuality::High)
        .set_edge_threshold(0.150)
        .set_subpixel_quality(0.80);

    let json = serde_json::to_string(&settings).expect("Failed to serialize");
    let deserialized: FxaaSettings = serde_json::from_str(&json).expect("Failed to deserialize");

    assert_eq!(settings, deserialized);
}
