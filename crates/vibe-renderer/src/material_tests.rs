//! Tests of materials and of the rows that they become.

use super::*;

#[test]
fn test_unlit_model_uniform_size() {
    // Verify the struct size matches the expected GPU layout: 80 bytes
    // 1 * mat4x4 (64) + 1 * vec4 (16) = 80 bytes
    assert_eq!(std::mem::size_of::<UnlitModelUniform>(), 80);
}

#[test]
fn test_material_default() {
    let mat = Material::default();
    assert_eq!(mat.base_color, Vec4::new(1.0, 1.0, 1.0, 1.0));
    assert_eq!(mat.metallic, 0.0);
    assert_eq!(mat.roughness, 0.5);
    assert_eq!(mat.emissive, Vec3::ZERO);
    assert_eq!(mat.emissive_intensity, 1.0);
    assert_eq!(mat.normal_scale, 1.0);
    assert_eq!(mat.ao_strength, 1.0);
    assert!(mat.alpha_cutoff.is_none());
}

#[test]
fn test_material_color_constructor() {
    let color = Vec4::new(1.0, 0.0, 0.0, 1.0);
    let mat = Material::color(color);
    assert_eq!(mat.base_color, color);
}

#[test]
fn test_material_metallic_constructor() {
    let mat = Material::metallic(Vec4::new(1.0, 0.84, 0.0, 1.0), 1.0, 0.3);
    assert_eq!(mat.base_color, Vec4::new(1.0, 0.84, 0.0, 1.0));
    assert_eq!(mat.metallic, 1.0);
    assert_eq!(mat.roughness, 0.3);
}

#[test]
fn test_material_emissive_constructor() {
    let mat = Material::emissive(Vec4::ONE, Vec3::new(0.0, 1.0, 0.5), 2.0);
    assert_eq!(mat.emissive, Vec3::new(0.0, 1.0, 0.5));
    assert_eq!(mat.emissive_intensity, 2.0);
    assert_eq!(mat.computed_emissive(), Vec3::new(0.0, 2.0, 1.0));
}

#[test]
fn test_material_with_textures() {
    let mat = Material::default()
        .with_base_color_texture("textures/albedo.png")
        .with_normal_texture("textures/normal.png");
    assert_eq!(
        mat.base_color_texture,
        Some("textures/albedo.png".to_string())
    );
    assert_eq!(mat.normal_texture, Some("textures/normal.png".to_string()));
}

#[test]
fn test_model_uniform_from_material() {
    let mat = Material::metallic(Vec4::new(1.0, 0.5, 0.0, 1.0), 0.8, 0.4);
    let uniform = ModelUniform::from_material(&mat);
    assert_eq!(uniform.base_color, [1.0, 0.5, 0.0, 1.0]);
    // metallic is in metallic_roughness.x
    assert_eq!(uniform.metallic_roughness[0], 0.8);
    // roughness is in metallic_roughness.y
    assert_eq!(uniform.metallic_roughness[1], 0.4);
    // No normal texture set, so HAS_NORMAL flag should not be set
    assert_eq!(uniform.texture_flags() & TextureFlags::HAS_NORMAL, 0);
}

#[test]
fn test_model_uniform_with_normal_map() {
    let mat = Material::default().with_normal_texture("textures/normal.png");
    let uniform = ModelUniform::from_material(&mat);
    // Normal texture is set, so HAS_NORMAL flag should be set
    assert!(uniform.texture_flags() & TextureFlags::HAS_NORMAL != 0);
}

#[test]
fn test_model_uniform_with_model_matrix() {
    let uniform = ModelUniform::new();
    let model_mat = glam::Mat4::from_scale(glam::Vec3::new(2.0, 2.0, 2.0));
    let updated = uniform.with_model(model_mat);
    // Verify model matrix is set
    assert_eq!(updated.model, model_mat.to_cols_array_2d());
    // Verify normal matrix is computed (inverse transpose)
    let expected_normal = model_mat.inverse().transpose();
    assert_eq!(updated.normal_matrix, expected_normal.to_cols_array_2d());
}

#[test]
fn test_model_uniform_size() {
    // Verify the struct size matches the expected GPU layout: 192 bytes
    // 2 * mat4x4 (128) + 4 * vec4 (64) = 192 bytes
    assert_eq!(std::mem::size_of::<ModelUniform>(), 192);
}

#[test]
fn test_material_serialization() {
    let mat = Material::metallic(Vec4::new(1.0, 0.0, 0.0, 1.0), 1.0, 0.5);
    let json = serde_json::to_string(&mat).expect("Failed to serialize");
    let deserialized: Material = serde_json::from_str(&json).expect("Failed to deserialize");
    assert_eq!(mat.base_color, deserialized.base_color);
    assert_eq!(mat.metallic, deserialized.metallic);
    assert_eq!(mat.roughness, deserialized.roughness);
}

#[test]
fn test_texture_flags() {
    assert_eq!(TextureFlags::NONE, 0);
    assert_eq!(TextureFlags::HAS_BASE_COLOR, 1);
    assert_eq!(TextureFlags::HAS_METALLIC_ROUGHNESS, 2);
    assert_eq!(TextureFlags::HAS_NORMAL, 4);
    assert_eq!(TextureFlags::HAS_EMISSIVE, 8);
    assert_eq!(TextureFlags::HAS_OCCLUSION, 16);

    // Test combining flags
    let combined = TextureFlags::HAS_BASE_COLOR | TextureFlags::HAS_NORMAL;
    assert_eq!(combined, 5);
}

#[test]
fn test_material_textures_flags() {
    let textures = MaterialTextures::default();
    assert_eq!(textures.texture_flags(), TextureFlags::NONE);
}
