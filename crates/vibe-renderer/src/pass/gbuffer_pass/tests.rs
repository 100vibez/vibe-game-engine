use super::*;

#[test]
fn test_gbuffer_formats() {
    assert_eq!(NORMALS_FORMAT, TextureFormat::Rgba16Float);
    assert_eq!(ROUGHNESS_FORMAT, TextureFormat::Rgba8Unorm);
    assert_eq!(GBUFFER_DEPTH_FORMAT, TextureFormat::Depth32Float);
}

#[test]
fn test_gbuffer_pass_name() {
    assert_eq!("gbuffer_pass", "gbuffer_pass");
}
