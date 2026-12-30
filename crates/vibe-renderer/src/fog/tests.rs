//! The settings of the fog and what the shader reads of them.
use super::*;
use glam::Vec3;

mod curve;
mod in_effect;

#[test]
fn test_fog_settings_default() {
    let fog = FogSettings::default();
    assert!(!fog.enabled);
    assert_eq!(fog.mode, FogMode::ExponentialSquared);
    assert_eq!(fog.color, [1.0, 1.0, 1.0]);
    assert_eq!(fog.density, 0.01);
    assert!(fog.lit);
    assert_eq!(fog.anisotropy, DEFAULT_ANISOTROPY);
}

#[test]
fn test_fog_settings_linear() {
    let fog = FogSettings::linear([0.5, 0.5, 0.5], 5.0, 50.0);
    assert!(fog.enabled);
    assert_eq!(fog.mode, FogMode::Linear);
    assert_eq!(fog.start, 5.0);
    assert_eq!(fog.end, 50.0);
}

#[test]
fn test_fog_settings_exponential() {
    let fog = FogSettings::exponential([0.6, 0.7, 0.8], 0.05);
    assert!(fog.enabled);
    assert_eq!(fog.mode, FogMode::Exponential);
    assert_eq!(fog.density, 0.05);
}

#[test]
fn test_fog_settings_exponential_squared() {
    let fog = FogSettings::exponential_squared([0.6, 0.7, 0.8], 0.03);
    assert!(fog.enabled);
    assert_eq!(fog.mode, FogMode::ExponentialSquared);
    assert_eq!(fog.density, 0.03);
}

#[test]
fn test_fog_settings_with_height_fog() {
    let fog = FogSettings::exponential_squared([0.5, 0.5, 0.5], 0.02).with_height_fog(-5.0, 0.2);
    assert_eq!(fog.base_height, -5.0);
    assert_eq!(fog.height_falloff, 0.2);
}

#[test]
fn test_fog_uniform_from_settings() {
    let settings = FogSettings {
        enabled: true,
        mode: FogMode::Linear,
        color: [0.5, 0.6, 0.7],
        density: 0.02,
        start: 10.0,
        end: 100.0,
        height_falloff: 0.1,
        base_height: -2.0,
        lit: false,
        anisotropy: 0.5,
        clear_distance: 0.0,
        ..FogSettings::default()
    };

    let uniform = FogUniform::from(&settings);

    // Check color and density
    assert_eq!(uniform.color_density[0], 0.5);
    assert_eq!(uniform.color_density[1], 0.6);
    assert_eq!(uniform.color_density[2], 0.7);
    assert_eq!(uniform.color_density[3], 0.02);

    // Check distance params
    assert_eq!(uniform.distance_params[0], 10.0);
    assert_eq!(uniform.distance_params[1], 100.0);
    assert_eq!(uniform.distance_params[2], 0.1);
    assert_eq!(uniform.distance_params[3], -2.0);

    // Check mode and enabled
    assert_eq!(uniform.mode_enabled[0], 0.0); // Linear = 0
    assert_eq!(uniform.mode_enabled[1], 1.0); // enabled = true
    assert_eq!(uniform.mode_enabled[2], 0.0); // not lit
    assert_eq!(uniform.mode_enabled[3], 0.5);
}

#[test]
fn req_rnd_077_the_uniform_carries_the_sun_and_the_ambient_light() {
    let uniform = FogUniform::from(&FogSettings::default()).lit_by(
        Some((Vec3::new(0.0, 2.0, 0.0), Vec3::new(3.0, 2.0, 1.0))),
        Vec3::splat(0.5),
    );
    assert_eq!(uniform.mode_enabled[2], 1.0);
    assert_eq!(uniform.sun_direction, [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(uniform.sun_light, [3.0, 2.0, 1.0, 0.0]);
    assert_eq!(uniform.ambient, [0.5, 0.5, 0.5, 0.0]);
    let unlit = FogUniform::from(&FogSettings::default()).lit_by(None, Vec3::ZERO);
    assert_eq!(unlit.sun_light, [0.0; 4]);
}

#[test]
fn req_rnd_077_a_scene_from_before_gets_lit_fog() {
    let old = r#"{"enabled": true, "mode": "Exponential", "color": [0.7, 0.8, 0.9]}"#;
    let fog: FogSettings = serde_json::from_str(old).expect("the old fields are read");
    assert!(fog.lit);
    assert_eq!(fog.anisotropy, DEFAULT_ANISOTROPY);
    assert_eq!(fog.color, [0.7, 0.8, 0.9]);
}

#[test]
fn test_fog_uniform_mode_values() {
    let linear = FogSettings {
        mode: FogMode::Linear,
        ..Default::default()
    };
    let exp = FogSettings {
        mode: FogMode::Exponential,
        ..Default::default()
    };
    let exp2 = FogSettings {
        mode: FogMode::ExponentialSquared,
        ..Default::default()
    };

    assert_eq!(FogUniform::from(&linear).mode_enabled[0], 0.0);
    assert_eq!(FogUniform::from(&exp).mode_enabled[0], 1.0);
    assert_eq!(FogUniform::from(&exp2).mode_enabled[0], 2.0);
}

#[test]
fn test_fog_uniform_size() {
    // 6 vec4, then two for each knot of the curve and two more: 56 x vec4 = 896 bytes
    assert_eq!(std::mem::size_of::<FogUniform>(), 896);
}

#[test]
fn test_fog_uniform_alignment() {
    // Should be 4-byte aligned (f32 alignment)
    assert_eq!(std::mem::align_of::<FogUniform>(), 4);
}

#[test]
fn the_clear_distance_reaches_the_shader_in_the_exponential_modes_only() {
    let fog = |mode, clear_distance| FogSettings {
        mode,
        clear_distance,
        ..FogSettings::default()
    };
    let sent = |mode, distance| FogUniform::from(&fog(mode, distance)).ambient[3];
    assert_eq!(FogUniform::new().ambient[3], 0.0);
    assert_eq!(sent(FogMode::Exponential, 80.0), 80.0);
    assert_eq!(sent(FogMode::ExponentialSquared, 80.0), 80.0);
    assert_eq!(sent(FogMode::Linear, 80.0), 0.0);
    assert_eq!(sent(FogMode::Exponential, -5.0), 0.0);
    let lit = FogUniform::from(&fog(FogMode::Exponential, 80.0)).lit_by(None, Vec3::ONE);
    assert_eq!(lit.ambient, [1.0, 1.0, 1.0, 80.0]);
}
