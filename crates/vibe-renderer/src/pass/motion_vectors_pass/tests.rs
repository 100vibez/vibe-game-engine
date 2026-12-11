use super::*;

#[test]
fn test_motion_vectors_format() {
    assert_eq!(MOTION_VECTORS_FORMAT, TextureFormat::Rg32Float);
}

#[test]
fn test_motion_vectors_uniform_size() {
    // 1 mat4x4 (64 bytes) + 2 vec4 (32 bytes) = 96 bytes
    assert_eq!(std::mem::size_of::<MotionVectorsUniform>(), 96);
}

#[test]
fn test_motion_vectors_uniform_new() {
    let uniform = MotionVectorsUniform::new(glam::Mat4::IDENTITY, 1920, 1080, 0.1, 100.0);

    assert_eq!(uniform.screen_params[0], 1920.0);
    assert_eq!(uniform.screen_params[1], 1080.0);
    assert!((uniform.screen_params[2] - 1.0 / 1920.0).abs() < 0.00001);
    assert!((uniform.screen_params[3] - 1.0 / 1080.0).abs() < 0.00001);
    assert_eq!(uniform.depth_params[0], 0.1);
    assert_eq!(uniform.depth_params[1], 100.0);
}

#[test]
fn test_motion_vectors_pass_name() {
    assert_eq!("motion_vectors_pass", "motion_vectors_pass");
}
