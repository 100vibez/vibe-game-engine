//! The levels of detail in the mirror of level water (REQ-RND-155, REQ-RND-093).

use super::*;
use vibe_engine::renderer::{LevelWater, WaterReflection};

const MIRROR: WaterReflection = WaterReflection::MirroredView;
const COARSE: WaterReflection = WaterReflection::CoarseMirroredView;

/// The triangles of a frame that has water under a ball at the origin, or far beside the picture.
/// The ball has levels of 32, 16 and 8 parts. It has the first of the `sizes` on the picture for
/// a frame, and then the second for another.
fn all_triangles(
    water_reflection: WaterReflection,
    place: Vec3,
    sizes: [f32; 2],
    levels: MeshLevels,
) -> Option<u64> {
    let config = RenderConfig {
        water_reflection,
        ..config(levels)
    };
    let model = model(
        &[level(32, RED), level(16, RED), level(8, RED)],
        &[0.5, 0.25, 0.1],
    );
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
    let of_mirror = |place: Vec3| {
        let with = all_triangles(mirror, place, sizes, levels)?;
        let without = all_triangles(WaterReflection::SkyAndProbes, place, sizes, levels)?;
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
