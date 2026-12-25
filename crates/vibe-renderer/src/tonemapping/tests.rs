use super::*;

#[test]
fn test_tonemapping_mode_default() {
    let mode = ToneMappingMode::default();
    assert!(matches!(mode, ToneMappingMode::ACES));
}

#[test]
fn test_tonemapping_mode_shader_indices() {
    assert_eq!(ToneMappingMode::Reinhard.shader_mode(), 0);
    assert_eq!(
        ToneMappingMode::ReinhardExtended { white_point: 4.0 }.shader_mode(),
        1
    );
    assert_eq!(ToneMappingMode::ACES.shader_mode(), 2);
    assert_eq!(ToneMappingMode::Uncharted2.shader_mode(), 3);
    assert_eq!(ToneMappingMode::Linear.shader_mode(), 4);
}

#[test]
fn test_tonemapping_mode_white_point() {
    assert_eq!(ToneMappingMode::Reinhard.white_point(), 4.0);
    assert_eq!(ToneMappingMode::ACES.white_point(), 4.0);
    assert_eq!(
        ToneMappingMode::ReinhardExtended { white_point: 8.0 }.white_point(),
        8.0
    );
}

#[test]
fn test_tonemapping_uniform_default() {
    let uniform = ToneMappingUniform::default();
    assert_eq!(uniform.mode, 2); // ACES
    assert_eq!(uniform.exposure, 1.0);
    assert_eq!(uniform.gamma, 2.2);
    assert_eq!(uniform.white_point, 4.0);
    assert_eq!(uniform.bloom_intensity, 1.0);
}

#[test]
fn test_tonemapping_uniform_new() {
    let uniform = ToneMappingUniform::new(ToneMappingMode::Reinhard);
    assert_eq!(uniform.mode, 0);
    assert_eq!(uniform.exposure, 1.0);
    assert_eq!(uniform.gamma, 2.2);
}

#[test]
fn test_tonemapping_uniform_builders() {
    let uniform = ToneMappingUniform::new(ToneMappingMode::ACES)
        .with_exposure(2.0)
        .with_gamma(2.4)
        .with_white_point(6.0);

    assert_eq!(uniform.mode, 2);
    assert_eq!(uniform.exposure, 2.0);
    assert_eq!(uniform.gamma, 2.4);
    assert_eq!(uniform.white_point, 6.0);
}

#[test]
fn test_tonemapping_uniform_setters() {
    let mut uniform = ToneMappingUniform::default();

    uniform.set_mode(ToneMappingMode::Uncharted2);
    assert_eq!(uniform.mode, 3);

    uniform.set_exposure(0.5);
    assert_eq!(uniform.exposure, 0.5);

    uniform.set_gamma(1.8);
    assert_eq!(uniform.gamma, 1.8);
}

#[test]
fn test_tonemapping_uniform_size() {
    // 8 x f32 = 32 bytes (mode, exposure, gamma, white_point, bloom, sRGB, padding),
    // six vectors for the grading and one for the vignette
    assert_eq!(std::mem::size_of::<ToneMappingUniform>(), 32 + 96 + 16);
}

#[test]
fn test_tonemapping_shader_embedded() {
    assert!(!TONEMAPPING_SHADER.is_empty());
    assert!(TONEMAPPING_SHADER.contains("vs_main"));
    assert!(TONEMAPPING_SHADER.contains("fs_main"));
    assert!(TONEMAPPING_SHADER.contains("ToneMappingUniform"));
}
