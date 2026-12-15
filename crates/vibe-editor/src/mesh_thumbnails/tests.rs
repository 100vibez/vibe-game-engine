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

/// The corners of the box from `min` to `max`.
fn corners(min: Vec3, max: Vec3) -> Vec<Vec3> {
    (0..8)
        .map(|i| {
            let pick = |bit: usize, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
            Vec3::new(
                pick(1, min.x, max.x),
                pick(2, min.y, max.y),
                pick(4, min.z, max.z),
            )
        })
        .collect()
}

/// REQ-EDITOR-064 and REQ-EDITOR-222, criterion 4: the model fills the picture, with a
/// margin, centred, and nothing of it is cut.
#[test]
fn req_editor_222_the_camera_frames_the_points_of_the_model() {
    for (min, max) in [
        (Vec3::splat(-1.0), Vec3::splat(1.0)),
        (Vec3::new(-2.0, 0.0, -0.1), Vec3::new(2.0, 0.3, 0.1)),
        (Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.2, 3.0, 0.2)),
    ] {
        let points = corners(min, max);
        let view_proj = MeshThumbnailRenderer::camera_for_points(&points).expect("a camera");
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for corner in &points {
            let clip = view_proj.project_point3(*corner);
            assert!(
                clip.x.abs() <= 1.0 && clip.y.abs() <= 1.0,
                "{corner} is cut"
            );
            (low, high) = (low.min(clip), high.max(clip));
        }
        let extent = (high - low).truncate().max_element() / 2.0;
        assert!(extent > 0.9, "the model fills the picture: {extent}");
        let middle = (low + high).truncate() / 2.0;
        assert!(middle.length() < 1e-4, "centred: {middle}");
    }
    assert!(MeshThumbnailRenderer::camera_for_points(&[]).is_none());
}

/// REQ-EDITOR-222, criterion 4: a round model fills the picture too, not the box around it.
#[test]
fn req_editor_222_a_ball_fills_the_picture() {
    let ball = MeshData::sphere(32, 16);
    let points: Vec<Vec3> = ball
        .vertices
        .iter()
        .map(|v| Vec3::from(v.position))
        .collect();
    let view_proj = MeshThumbnailRenderer::camera_for_points(&points).expect("a camera");
    let widest = points
        .iter()
        .map(|point| view_proj.project_point3(*point).x.abs())
        .fold(0.0_f32, f32::max);
    assert!(widest > 0.9, "the ball fills the picture: {widest}");
}

/// REQ-EDITOR-222, criterion 2: the key light is above, at the left of the camera, and the
/// strongest; the fill light at its right; the light from behind is behind the model.
#[test]
fn req_editor_222_the_studio_light_has_a_key_a_fill_and_a_light_from_behind() {
    let [key, fill, rim] = geometry::studio_lamps().map(glam::Vec4::from);
    let back = geometry::CAMERA_DIRECTION.normalize();
    let right = Vec3::Y.cross(back).normalize();
    assert!(key.w > fill.w && key.w > rim.w);
    assert!(key.truncate().dot(right) < 0.0 && key.y > 0.5, "key {key}");
    assert!(fill.truncate().dot(right) > 0.5, "fill {fill}");
    assert!(rim.truncate().dot(back) < -0.5 && rim.y > 0.0, "rim {rim}");
}
