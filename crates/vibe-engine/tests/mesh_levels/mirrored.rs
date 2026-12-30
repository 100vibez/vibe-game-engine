//! The levels of detail in the mirror of level water (REQ-RND-155, REQ-RND-093).

use super::*;
use vibe_engine::renderer::{LevelWater, WaterReflection};

const MIRROR: WaterReflection = WaterReflection::MirroredView;
const COARSE: WaterReflection = WaterReflection::CoarseMirroredView;

/// A ball with levels of 32, 16 and 8 parts.
fn three_levels() -> Model {
    model(
        &[level(32, RED), level(16, RED), level(8, RED)],
        &[0.5, 0.25, 0.1],
    )
}

/// The triangles of a frame that has water under a ball at the origin, or far beside the picture.
/// The ball has the first of the `sizes` on the picture for
/// a frame, and then the second for another.
fn all_triangles(
    model: Model,
    water_reflection: WaterReflection,
    place: Vec3,
    sizes: [f32; 2],
    levels: MeshLevels,
) -> Option<u64> {
    let config = RenderConfig {
        water_reflection,
        ..config(levels)
    };
    let mut renderer = scene(model, &[place], &config)?;
    renderer.set_frame_seconds(0.1);
    renderer.world_mut().spawn((
        Transform::from_position(Vec3::Y * -1.2).with_scale(Vec3::new(60.0, 1.0, 60.0)),
        Mesh::plane(),
        Material::default(),
        LevelWater::default(),
    ));
    let counts = sizes.map(|size| {
        show_at(&mut renderer, size);
        frame(&mut renderer)
    });
    Some(counts[1].triangles)
}

/// The triangles of the ball in the mirror.
fn in_the_mirror(mirror: WaterReflection, sizes: [f32; 2], levels: MeshLevels) -> Option<u64> {
    in_the_mirror_of(&three_levels, mirror, sizes, levels)
}

fn in_the_mirror_of(
    ball: &dyn Fn() -> Model,
    mirror: WaterReflection,
    sizes: [f32; 2],
    levels: MeshLevels,
) -> Option<u64> {
    let of_mirror = |place: Vec3| {
        let with = all_triangles(ball(), mirror, place, sizes, levels)?;
        let without = all_triangles(ball(), WaterReflection::SkyAndProbes, place, sizes, levels)?;
        Some(with - without)
    };
    // Without the ball the question about the depth is left.
    Some(of_mirror(Vec3::ZERO)? - of_mirror(Vec3::X * 1000.0)?)
}

// REQ-RND-155, criterion 6, and REQ-RND-093, criterion 7
#[test]
fn req_rnd_093_the_mirror_of_water_has_coarser_levels_than_the_camera() {
    for (size, normal, coarse) in [(0.6, 16, 8), (0.4, 8, 8), (0.2, 8, 8)] {
        let drawn = |mirror| in_the_mirror(mirror, [size; 2], at_once(1.0));
        let Some(first) = drawn(MIRROR) else {
            return;
        };
        assert_eq!(first, triangles(normal), "at {size}");
        assert_eq!(drawn(COARSE), Some(triangles(coarse)), "at {size}");
    }
    // The camera does not have it any more.
    assert_eq!(in_the_mirror(MIRROR, [0.09; 2], at_once(1.0)), Some(0));
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_change_over_has_one_level_in_the_mirror() {
    let slowly = MeshLevels::BySize(MeshLevelSettings {
        nearer: 1.0,
        change_seconds: 0.5,
    });
    let Some(changing) = in_the_mirror(MIRROR, [0.55, 0.45], slowly) else {
        return;
    };
    assert_eq!(changing, triangles(8), "two levels in the mirror");
}

/// The ball, with a node for one level that has no mesh.
fn without_mesh_at(empty: usize) -> Model {
    let mut ball = model(
        &[level(32, RED), level(16, RED), level(8, RED), level(4, RED)],
        &[0.5, 0.25, 0.1, 0.05],
    );
    ball.nodes[empty].mesh = None;
    ball
}

// REQ-RND-155, criterion 6. Many trees end with a level without a mesh, and the mirror lost them
// while the camera still drew them.
#[test]
fn req_rnd_155_no_level_without_a_mesh_takes_a_thing_out_of_the_mirror() {
    // The empty level, the size on the picture, and the parts of the ball in either mirror.
    for (empty, size, normal, coarse) in [
        (3, 0.6, 16, 8),
        (3, 0.4, 8, 8),
        (3, 0.2, 8, 8),
        (2, 0.4, 16, 4),
        (1, 0.6, 32, 8),
    ] {
        let model = || without_mesh_at(empty);
        let drawn = |mirror| in_the_mirror_of(&model, mirror, [size; 2], at_once(1.0));
        let Some(first) = drawn(MIRROR) else {
            return;
        };
        assert_eq!(first, triangles(normal), "{empty} is empty, at {size}");
        assert_eq!(drawn(COARSE), Some(triangles(coarse)), "{empty}, {size}");
    }
    // Where the camera sees none itself, there is none in the mirror.
    for (empty, size) in [(3, 0.07), (0, 0.6), (1, 0.4)] {
        let model = || without_mesh_at(empty);
        for mirror in [MIRROR, COARSE] {
            let drawn = in_the_mirror_of(&model, mirror, [size; 2], at_once(1.0));
            assert_eq!(drawn, Some(0), "{empty} is empty, at {size}");
        }
    }
}

// REQ-RND-155, criterion 6. The size at which the camera drops the thing is the last of the two.
#[test]
fn req_rnd_155_a_thing_does_not_leave_the_mirror_for_an_empty_last_level() {
    for size in [0.6, 0.3] {
        let model = &super::empty::ends_empty;
        let Some(drawn) = in_the_mirror_of(model, MIRROR, [size; 2], at_once(1.0)) else {
            return;
        };
        assert_eq!(drawn, triangles(16), "at {size}");
    }
}
