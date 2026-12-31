//! The choice of a level without a GPU.

use super::*;

const SIZES: [f32; 3] = [0.5, 0.25, 0.1];

/// The levels that the camera sees one frame after the other, for a thing of these sizes.
fn seen(sizes: &[f32], step: Option<f32>) -> Vec<Chosen> {
    let mut chosen = Chosen::default();
    let next = |size: &f32| {
        let level = level_at(*size, &SIZES, 1.0);
        chosen = chosen.next(level, level_at(*size, &SIZES, WAY_BACK), true, step);
        chosen
    };
    sizes.iter().map(next).collect()
}

fn levels(sizes: &[f32]) -> Vec<usize> {
    seen(sizes, None)
        .iter()
        .map(|chosen| chosen.level)
        .collect()
}

// REQ-RND-155, criterion 3
#[test]
fn req_rnd_155_a_level_follows_from_the_size() {
    assert_eq!(levels(&[0.9]), [0]);
    assert_eq!(levels(&[0.9, 0.49, 0.24, 0.09]), [0, 1, 2, 3]);
    // The first frame has no way back, and a jump of the eye none that it did not go.
    assert_eq!(levels(&[0.51]), [0]);
    assert_eq!(levels(&[0.09, 0.9]), [3, 0]);
    let ball = Bounds {
        radius: 2.0,
        ..Bounds::default()
    };
    // A ball of 4 m at 10 m, with a picture as high as it is far.
    assert_eq!(size_from(Vec3::Z * 10.0, 2.0, &ball), 0.4);
    assert_eq!(size_from(Vec3::Z, 2.0, &ball), f32::INFINITY);
}

// REQ-RND-155, criterion 4
#[test]
fn req_rnd_155_a_thing_at_the_border_does_not_flicker() {
    let around = [0.51, 0.49, 0.51, 0.49, 0.56, 0.49];
    assert_eq!(levels(&around), [0, 1, 1, 1, 1, 1]);
    // It comes back above 15 % more.
    assert_eq!(levels(&[0.49, 0.57, 0.58, 0.51]), [1, 1, 0, 0]);
    // Two borders on the way back, of which only one is far enough behind.
    assert_eq!(levels(&[0.2, 0.51]), [2, 1]);
}

// REQ-RND-155, criterion 5
#[test]
fn req_rnd_155_only_a_step_in_view_has_a_change_over() {
    let leaving = |sizes: &[f32], step| -> Vec<_> {
        let seen = seen(sizes, step).into_iter();
        seen.map(|chosen| (chosen.level, chosen.leaving)).collect()
    };
    let step = Some(0.4);
    assert_eq!(
        leaving(&[0.6, 0.4, 0.4, 0.4, 0.4], step),
        [
            (0, None),
            (1, Some((0, 0.0))),
            (1, Some((0, 0.4))),
            (1, Some((0, 0.8))),
            (1, None)
        ]
    );
    // The way back waits until the change is over, and no frame between the two has settled.
    let back = leaving(&[0.6, 0.4, 0.9, 0.9, 0.9], step);
    assert_eq!(back[3..], [(1, Some((0, 0.8))), (0, Some((1, 0.0)))]);
    // A jump ends a change that goes on.
    let jump = leaving(&[0.6, 0.4, 0.05], step);
    assert_eq!(jump[1..], [(1, Some((0, 0.0))), (3, None)]);
    // Without time for it, over two levels, and out of view it changes at once.
    assert_eq!(leaving(&[0.6, 0.4], None)[1], (1, None));
    assert_eq!(leaving(&[0.6, 0.2], step)[1], (2, None));
    let known = seen(&[0.6], step)[0];
    let unseen = known.next(1, 1, false, step);
    assert_eq!((unseen.level, unseen.leaving), (1, None));
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_the_eye_of_a_lamp_follows_from_its_matrix() {
    let eye = Vec3::new(3.0, 4.0, -2.0);
    let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, 1.0, 5.0), Vec3::Y);
    let projection =
        glam::camera::rh::proj::directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 30.0);
    let Viewer::Place { eye: found, focal } = Viewer::of_lamp(&(projection * view)) else {
        panic!("a lamp has a place");
    };
    assert!(found.distance(eye) < 1e-2, "{found}");
    assert!((focal - 1.0).abs() < 1e-4, "{focal}");
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_shadow_map_leaves_out_what_is_smaller_than_a_texel() {
    let thing = Leveled {
        entity: vibe_core::ecs::World::new().spawn(()),
        rows: 0..1,
        objects: 0..1,
        local: Bounds::default(),
        sizes: SIZES.into(),
        has_objects: [true; 3].into(),
    };
    let level = |radius| level_on_sun_map(radius, (100.0, 0.2), &thing, 1.0);
    assert_eq!(level(0.09), usize::MAX);
    // The last size, below which the picture does not draw the thing, is not for shadows.
    assert_eq!([0.11, 30.0, 60.0, 120.0].map(level), [2, 2, 1, 0]);
    // Nor is a last level without objects.
    let thing = Leveled {
        has_objects: [true, true, false].into(),
        ..thing
    };
    let level = |radius| level_on_sun_map(radius, (100.0, 0.2), &thing, 1.0);
    assert_eq!([0.11, 30.0, 60.0, 120.0].map(level), [1, 1, 1, 0]);
    // Before the first level with objects a map has that one.
    let thing = Leveled {
        has_objects: [false, true, true].into(),
        ..thing
    };
    let level = |radius| level_on_sun_map(radius, (100.0, 0.2), &thing, 1.0);
    assert_eq!(level(0.09), usize::MAX);
    assert_eq!([0.11, 30.0, 60.0, 120.0].map(level), [2, 2, 1, 1]);
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_coarser_view_stops_at_the_last_level_with_objects() {
    let levels = |steps| [0, 1, 2].map(|seen| coarser(seen, steps, &[true; 3]));
    assert_eq!(levels(0), [0, 1, 2], "not what the camera shows");
    assert_eq!(levels(1), [1, 2, 2]);
    assert_eq!(levels(2), [2, 2, 2]);
    assert_eq!(coarser(0, 2, &[true]), 0, "a thing with one level is gone");
    assert_eq!(levels(usize::MAX), [2, 2, 2]);
    // One without objects: the last, one between two others, and the first.
    let levels = |has: [bool; 3]| [0, 1, 2].map(|seen| coarser(seen, 1, &has));
    assert_eq!(levels([true, true, false]), [1, 1, 2]);
    assert_eq!(levels([true, false, true]), [0, 1, 2]);
    assert_eq!(
        levels([false, true, true]),
        [0, 2, 2],
        "an empty level shows something"
    );
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_thing_too_small_for_the_camera_is_in_no_coarser_view() {
    for steps in 0..=2 {
        assert_eq!(coarser(3, steps, &[true; 3]), 3);
    }
}

// REQ-RND-155, criterion 6
#[test]
fn req_rnd_155_a_coarser_view_has_one_level_while_two_change_over() {
    let changing = seen(&[0.6, 0.45], Some(0.25))[1];
    assert_eq!((changing.level, changing.leaving), (1, Some((0, 0.0))));
    let levels = Levels {
        chosen: vec![changing],
        settings: MeshLevels::of(crate::QualityTier::High),
        ..Levels::default()
    };
    let listed = |viewer, chosen: usize| {
        [0, 1, 2].map(|level| {
            let part = InLevels {
                thing: 0,
                levels: level..level + 1,
                is_finest: level == 0,
            };
            levels.lists(&part, viewer, &[chosen])
        })
    };
    assert_eq!(listed(Viewer::Camera, 1), [true, true, false]);
    for (steps, expected) in [
        (0, [false, true, false]),
        (1, [false, false, true]),
        (2, [false, false, true]),
    ] {
        let chosen = coarser(changing.level, steps, &[true; 3]);
        assert_eq!(listed(Viewer::Coarser { steps }, chosen), expected);
    }
}
