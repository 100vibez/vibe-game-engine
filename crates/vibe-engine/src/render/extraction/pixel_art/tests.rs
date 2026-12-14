//! The view that is drawn, and the places of sprites in it, without a GPU (REQ-RND-049).

use glam::{Quat, Vec3};
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::{Sprite, SpriteRow, TextInWorld};

use super::super::{collect_camera_data, extract_scene_data};
use super::*;

/// Pixels of the art in a unit of the world.
const UNIT: f32 = 16.0;

/// A camera whose view is `height` pixels of the art high.
fn flat(height: f32) -> Camera {
    Camera::orthographic(height / UNIT, 0.1, 100.0)
}

/// A world with a camera at a place in pixels of the art.
fn world_with(camera: Camera, art: PixelArtView, [x, y]: [f32; 2]) -> (World, Entity) {
    let mut world = World::new();
    let place = Transform::from_xyz(x / UNIT, y / UNIT, 10.0);
    let entity = world.spawn((place, camera, art));
    compute_global_transforms(&mut world);
    (world, entity)
}

fn view(camera: Camera, at: [f32; 2], size: (u32, u32)) -> DrawnView {
    let (world, entity) = world_with(camera, PixelArtView::new(UNIT), at);
    drawn_view(&world, entity, size).expect("a camera")
}

/// The drawn height, and the drawn place, in pixels of the art.
fn in_pixels(view: &DrawnView) -> (f32, Vec3) {
    let Projection::Orthographic { height, .. } = view.camera.projection else {
        panic!("{:?}", view.camera);
    };
    (height * UNIT, view.place.w_axis.truncate() * UNIT)
}

fn grid() -> ArtGrid {
    let view = view(flat(180.0), [0.0; 2], (1920, 1080));
    view.art_grid.expect("a grid")
}

// REQ-RND-049, criterion 2. The same sizes are in docs/rendering/sprites.md.
#[test]
fn req_rnd_049_the_view_shows_what_is_asked_for_with_the_largest_whole_pixels() {
    let sizes = [
        ((1280, 720), 4.0, 180.0),
        ((1280, 800), 4.0, 200.0),
        ((1366, 768), 4.0, 192.0),
        ((1600, 900), 5.0, 180.0),
        ((1920, 1080), 6.0, 180.0),
        ((1920, 1200), 6.0, 200.0),
        ((2560, 1440), 8.0, 180.0),
        ((3840, 2160), 12.0, 180.0),
        ((800, 600), 3.0, 200.0),
        ((640, 359), 1.0, 359.0),
        // Smaller than the art.
        ((300, 100), 1.0, 100.0),
    ];
    for (size, scale, height) in sizes {
        let (drawn, _) = in_pixels(&view(flat(180.0), [0.0; 2], size));
        assert!((drawn - height).abs() < 1e-3, "{size:?}: {drawn}");
        let found = size.1 as f32 / drawn;
        assert!((found - scale).abs() < 1e-4, "{size:?}: {found}");
    }
}

// REQ-RND-049, criterion 2: heights that have no exact number are not a little too high.
#[test]
fn req_rnd_049_a_height_that_fits_exactly_is_drawn_as_it_is() {
    for per_unit in [1.0, 7.0, 16.0, 24.0, 32.0, 48.0, 100.0] {
        let art = PixelArtView::new(per_unit);
        for pixels in [90.0, 135.0, 144.0, 180.0, 216.0, 270.0] {
            let camera = Camera::orthographic(pixels / per_unit, 0.1, 100.0);
            let (world, entity) = world_with(camera, art, [0.0; 2]);
            let view = drawn_view(&world, entity, (1920, pixels as u32 * 4));
            let Projection::Orthographic { height, .. } = view.expect("a camera").camera.projection
            else {
                panic!("the projection stays");
            };
            let off = (height * per_unit - pixels).abs();
            assert!(off < 1e-3, "{per_unit}, {pixels}: {height}");
        }
    }
}

// REQ-RND-049, criterion 3
#[test]
fn req_rnd_049_the_camera_is_drawn_at_whole_pixels_of_the_art() {
    let cases = [
        ([0.0, 0.0], [0.0, 0.0]),
        ([0.4, -0.4], [0.0, 0.0]),
        ([0.6, -0.6], [1.0, -1.0]),
        // Halves go the same way on both sides of zero.
        ([0.5, -0.5], [1.0, 0.0]),
        ([1001.3, -2000.7], [1001.0, -2001.0]),
    ];
    for (at, [x, y]) in cases {
        let (_, place) = in_pixels(&view(flat(180.0), at, (1920, 1080)));
        assert_eq!(place, Vec3::new(x, y, 160.0), "{at:?}");
    }
}

// REQ-RND-049, criterion 1
#[test]
fn req_rnd_049_an_odd_side_moves_the_view_by_half_a_pixel_of_the_screen() {
    for (size, [x, y]) in [
        ((1921, 1080), [0.5, 0.0]),
        ((1920, 1081), [0.0, -0.5]),
        ((1921, 1081), [0.5, -0.5]),
    ] {
        let (height, place) = in_pixels(&view(flat(180.0), [0.0; 2], size));
        let on_screen = place.truncate() * (size.1 as f32 / height);
        assert!(on_screen.abs_diff_eq([x, y].into(), 1e-3), "{size:?}");
    }
}

// REQ-RND-049, criterion 3: the grid turns with the camera.
#[test]
fn req_rnd_049_a_turned_camera_moves_along_its_own_sides() {
    let turn = Quat::from_euler(glam::EulerRot::YXZ, 0.7, -0.4, 0.2);
    let mut world = World::new();
    let at = Vec3::new(3.21, -1.7, 5.3);
    let place = Transform::from_position(at).with_rotation(turn);
    let entity = world.spawn((place, flat(180.0), PixelArtView::new(UNIT)));
    compute_global_transforms(&mut world);
    let view = drawn_view(&world, entity, (1920, 1080)).expect("a camera");
    let drawn = view.place.w_axis.truncate();
    for (axis, name) in [(Vec3::X, "right"), (Vec3::Y, "up")] {
        let along = drawn.dot(turn * axis) * UNIT;
        assert!((along - along.round()).abs() < 1e-3, "{name}: {along}");
    }
    let ahead = turn * Vec3::Z;
    assert!((drawn - at).dot(ahead).abs() < 1e-5, "the depth stays");
    assert!(drawn.distance(at) * UNIT < 0.75, "{at} is drawn at {drawn}");
}

// REQ-RND-049, criteria 7 and 8
#[test]
fn req_rnd_049_a_camera_that_cannot_do_it_is_drawn_as_without_and_the_log_says_it_once() {
    let deep = Camera::perspective(60.0, 1.0, 0.1, 100.0);
    let good = PixelArtView::new(UNIT);
    let mut cases = vec![(deep, good)];
    for wrong in [0.0, -16.0, f32::NAN, f32::INFINITY, 1e-40] {
        cases.push((flat(180.0), PixelArtView::new(wrong)));
    }
    for (camera, art) in cases {
        let (mut world, entity) = world_with(camera.clone(), art, [0.3, 0.3]);
        let with = collect_camera_data(&mut world, (333, 222));
        assert!(with.art_grid.is_none());
        let is_known = !warn_if_unusable(&mut world, entity);
        assert!(is_known, "the frame wrote the warning");

        world.remove::<PixelArtView>(entity);
        let without = collect_camera_data(&mut world, (333, 222));
        assert_eq!(with.view, without.view, "{art:?}");
        assert_eq!(with.projection, without.projection, "{art:?}");

        // After a frame without it, it is worth a new warning.
        world.insert(entity, art);
        assert!(warn_if_unusable(&mut world, entity));
        assert!(!warn_if_unusable(&mut world, entity));
    }
    let (mut world, entity) = world_with(flat(180.0), good, [0.0; 2]);
    assert!(!warn_if_unusable(&mut world, entity));
}

// A height that cannot be used has its own warning, which tells the height that is drawn.
#[test]
fn req_rnd_049_a_height_that_cannot_be_used_is_drawn_as_the_fallback() {
    for height in [0.0, -1.0, f32::NAN] {
        let camera = Camera::orthographic(height, 0.1, 100.0);
        let view = view(camera.clone(), [0.3; 2], (1920, 1080));
        assert!(view.art_grid.is_none());
        let drawn = view.camera.projection_matrix(1.0);
        assert_eq!(drawn, camera.projection_matrix(1.0));
    }
}

/// Where the top left corner of a sprite is drawn, in pixels of the art.
fn corner(sprite: &Sprite, place: Transform, size: [u32; 2]) -> [f32; 2] {
    let row = SpriteRow::new(sprite, &place.to_matrix()).expect("a valid sprite");
    let drawn = grid().place(&row.place, row.anchor, size);
    assert_eq!((drawn.right, drawn.down), (row.place.right, row.place.down));
    let [x, y] = [0, 1].map(|axis| {
        let to_corner = drawn.right[axis] * row.anchor[0] * size[0] as f32
            + drawn.down[axis] * row.anchor[1] * size[1] as f32;
        (drawn.anchor[axis] - to_corner) * UNIT
    });
    [x, y]
}

fn at(x: f32, y: f32) -> Transform {
    Transform::from_xyz(x / UNIT, y / UNIT, 0.0)
}

fn art() -> Sprite {
    Sprite::new("a.png").with_pixels_per_unit(UNIT)
}

fn is_whole([x, y]: [f32; 2]) -> bool {
    [x, y].iter().all(|at| (at - at.round()).abs() < 1e-3)
}

// REQ-RND-049, criterion 4
#[test]
fn req_rnd_049_the_edges_of_a_sprite_are_on_the_grid() {
    let anchors = [[0.5, 0.5], [0.5, 1.0], [0.0, 0.0], [0.3, 0.71]];
    let places = [0.0, 0.2, 0.5, 0.77, 100.3, -7.5];
    let quarter = std::f32::consts::FRAC_PI_2;
    for size in [[16, 24], [15, 15], [1, 2]] {
        for anchor in anchors {
            for place in places.map(|x| at(x, 3.0 - x)) {
                for (turns, scale) in [(0.0, 1.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)] {
                    for mirror_x in [false, true] {
                        let sprite = Sprite {
                            mirror_x,
                            ..art().with_anchor(anchor)
                        };
                        let place = place
                            .with_rotation(Quat::from_rotation_z(quarter * turns))
                            .with_scale(Vec3::splat(scale));
                        let corner = corner(&sprite, place, size);
                        assert!(is_whole(corner), "{size:?} {anchor:?}: {corner:?}");
                    }
                }
            }
        }
    }
}

// REQ-RND-049, criterion 4: a sprite that is mirrored in place covers the same pixels.
#[test]
fn req_rnd_049_a_mirrored_sprite_covers_the_same_pixels() {
    let mirrored = Sprite {
        mirror_x: true,
        ..art()
    };
    for x in [0.0, 0.3, 0.5, 0.8] {
        let [left, _] = corner(&art(), at(x, 0.0), [15, 15]);
        let [right, _] = corner(&mirrored, at(x, 0.0), [15, 15]);
        assert!((right - left - 15.0).abs() < 1e-3, "{left} to {right}");
    }
}

// REQ-RND-049, criterion 6
#[test]
fn req_rnd_049_a_sprite_that_turns_or_grows_is_exact_around_its_anchor() {
    let turned = Quat::from_rotation_z(0.3);
    let tilted = Quat::from_rotation_y(0.3);
    for place in [
        at(0.2, 0.7).with_rotation(turned),
        at(0.2, 0.7).with_rotation(tilted),
        at(0.2, 0.7).with_scale(Vec3::new(1.37, 0.9, 1.0)),
    ] {
        let row = SpriteRow::new(&art(), &place.to_matrix()).expect("a valid sprite");
        let drawn = grid().place(&row.place, row.anchor, [15, 15]);
        let [x, y, z] = drawn.anchor;
        // The anchor is at the nearest crossing, and the rest is as it was.
        assert_eq!([x * UNIT, y * UNIT, z], [0.0, 1.0, 0.0]);
        assert_eq!((drawn.right, drawn.down), (row.place.right, row.place.down));
    }
}

// REQ-RND-049, criterion 5
#[test]
fn req_rnd_049_a_text_is_put_on_the_grid_only_for_such_a_camera() {
    let drawn = |art: Option<PixelArtView>| {
        let (mut world, camera) = world_with(flat(180.0), PixelArtView::new(UNIT), [0.0; 2]);
        world.remove::<PixelArtView>(camera);
        if let Some(art) = art {
            world.insert(camera, art);
        }
        world.spawn((TextInWorld::new("Ada"), at(3.4, 5.6)));
        compute_global_transforms(&mut world);
        let scene = extract_scene_data(&mut world, (1920, 1080));
        scene.world_texts[0].transform.w_axis.truncate() * UNIT
    };
    let exact = drawn(None);
    assert!(exact.abs_diff_eq(Vec3::new(3.4, 5.6, 0.0), 1e-5), "{exact}");
    let on_grid = drawn(Some(PixelArtView::new(UNIT)));
    assert_eq!(on_grid, Vec3::new(3.0, 6.0, 0.0));
}
