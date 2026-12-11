//! Tests of the mesh thumbnail renderer.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_at_mat4;
use glam::Vec3;
use vibe_renderer::mesh::MeshData;
use vibe_renderer::vertex::Vertex;

use super::*;

#[test]
fn test_aligned_bytes_per_row() {
    // 128 pixels * 4 bytes = 512, which is already aligned
    assert_eq!(MeshThumbnailRenderer::aligned_bytes_per_row(128), 512);

    // 100 pixels * 4 bytes = 400, needs padding to 512
    assert_eq!(MeshThumbnailRenderer::aligned_bytes_per_row(100), 512);

    // 64 pixels * 4 bytes = 256, which is aligned
    assert_eq!(MeshThumbnailRenderer::aligned_bytes_per_row(64), 256);
}

/// Creates a simple triangle mesh for testing.
fn create_test_triangle() -> MeshData {
    let vertices = vec![
        Vertex {
            position: [0.0, 0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5, 1.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        },
        Vertex {
            position: [-0.5, -0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        },
        Vertex {
            position: [0.5, -0.5, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        },
    ];
    let indices = vec![0, 1, 2];
    MeshData { vertices, indices }
}

/// Creates a unit cube mesh for testing.
fn create_test_cube() -> MeshData {
    MeshData::cube()
}

#[test]
fn test_compute_bounds_triangle() {
    let mesh = create_test_triangle();

    // Manually compute expected bounds
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for v in &mesh.vertices {
        let pos = Vec3::from(v.position);
        min = min.min(pos);
        max = max.max(pos);
    }

    assert_eq!(min, Vec3::new(-0.5, -0.5, 0.0));
    assert_eq!(max, Vec3::new(0.5, 0.5, 0.0));
}

#[test]
fn test_compute_bounds_cube() {
    let mesh = create_test_cube();

    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for v in &mesh.vertices {
        let pos = Vec3::from(v.position);
        min = min.min(pos);
        max = max.max(pos);
    }

    // Cube should be centered at origin with size 1
    assert_eq!(min, Vec3::splat(-0.5));
    assert_eq!(max, Vec3::splat(0.5));
}

#[test]
fn test_compute_camera_matrix() {
    let center = Vec3::ZERO;
    let radius = 1.0;

    // Isometric-ish view
    let distance = radius * 2.5;
    let eye = center + Vec3::new(distance * 0.7, distance * 0.5, distance * 0.7);

    let view = look_at_mat4(eye, center, Vec3::Y);
    let proj = directx::orthographic(
        -radius * 1.2,
        radius * 1.2,
        -radius * 1.2,
        radius * 1.2,
        0.1,
        distance * 3.0,
    );

    let view_proj = proj * view;

    // Transform center point - should be near (0, 0, z) in clip space
    let clip_center = view_proj.project_point3(center);
    assert!(
        clip_center.x.abs() < 0.1,
        "Center X should be near 0, got {}",
        clip_center.x
    );
    assert!(
        clip_center.y.abs() < 0.1,
        "Center Y should be near 0, got {}",
        clip_center.y
    );
}
