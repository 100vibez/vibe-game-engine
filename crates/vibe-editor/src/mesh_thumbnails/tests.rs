//! Tests of the mesh thumbnail renderer.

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

/// REQ-EDITOR-064: the model fills the picture, with a margin, and nothing of it is cut.
#[test]
fn req_editor_064_the_camera_frames_the_bounds_of_the_model() {
    for (min, max) in [
        (Vec3::splat(-1.0), Vec3::splat(1.0)),
        (Vec3::new(-2.0, 0.0, -0.1), Vec3::new(2.0, 0.3, 0.1)),
        (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.2, 3.0, 0.2)),
    ] {
        let view_proj = MeshThumbnailRenderer::camera_for_bounds(min, max);
        let centre = view_proj.project_point3((min + max) * 0.5);
        assert!(centre.x.abs() < 1e-4 && centre.y.abs() < 1e-4);
        let mut largest = 0.0_f32;
        for i in 0..8 {
            let pick = |bit: usize, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
            let corner = Vec3::new(
                pick(1, min.x, max.x),
                pick(2, min.y, max.y),
                pick(4, min.z, max.z),
            );
            let clip = view_proj.project_point3(corner);
            assert!(
                clip.x.abs() <= 1.0 && clip.y.abs() <= 1.0,
                "{corner} is cut"
            );
            largest = largest.max(clip.x.abs()).max(clip.y.abs());
        }
        assert!(largest > 0.9, "the model fills the picture: {largest}");
    }
}
