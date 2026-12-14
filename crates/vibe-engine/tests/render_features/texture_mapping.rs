//! Textures placed at their size in metres on the faces of scaled boxes (REQ-RND-043).
//!
//! The pictures of these tests change across only: a texture coordinate across tells which
//! half, or which part, of the picture a pixel shows. Points are taken a quarter of a repeat
//! from each edge between two parts, so that filtering does not reach them.

use std::path::PathBuf;

use crate::common::*;
use vibe_engine::math::{Vec2, Vec3};
use vibe_engine::renderer::{DirectionalLight, Material, RenderConfig, TextureMapping};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// The size of the box of the tests: each axis has a different scale.
const BOX: Vec3 = Vec3::new(4.0, 2.0, 3.0);

/// A material with the red and blue picture, placed as asked.
fn split(mapping: TextureMapping, uv_scale: Vec2) -> Material {
    let path = split_texture("mapping_split", RED, BLUE);
    Material {
        texture_mapping: mapping,
        uv_scale,
        ..matte(1.0, 1.0, 1.0).with_base_color_texture(path)
    }
}

/// A box of the size `scale` at `position`, seen from the front, the right and above, with a
/// sun that lights the three faces.
fn shoot_box(name: &str, position: Vec3, scale: Vec3, material: Material) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(5.0, 5.0, 7.0), Vec3::new(0.3, 0.0, 0.0));
    let light = DirectionalLight::new(Vec3::new(-0.4, -0.6, -0.7).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(2.0));
    scene.cube(position, scale, material);
    scene.shoot(name, &RenderConfig::default(), 1)
}

/// Whether the pixel at `point` shows the red half of the picture, or else the blue half.
fn is_red(shot: &Shot, point: Vec3) -> bool {
    let color = shot.color(point);
    let red = color.x > color.z + 0.2;
    assert!(
        red || color.z > color.x + 0.2,
        "{point} is neither: {color}"
    );
    red
}

/// The halves that the points show, red as `true`.
fn halves(shot: &Shot, points: &[Vec3]) -> Vec<bool> {
    points.iter().map(|point| is_red(shot, *point)).collect()
}

/// Points on the front (+Z), the right (+X) and the top (+Y) of a box of the size [`BOX`] at
/// `at`, each a quarter of a metre from an edge between halves for a picture of one metre.
fn points_on_faces(at: Vec3) -> [Vec<Vec3>; 3] {
    let front = [-1.75, -1.25, 0.25, 0.75].map(|x| at + Vec3::new(x, 0.2, 1.5));
    let right = [0.75, 0.25, -0.25, -0.75].map(|z| at + Vec3::new(2.0, 0.2, z));
    let top = [-1.75, -1.25, 0.25, 0.75].map(|x| at + Vec3::new(x, 1.0, 0.4));
    [front.to_vec(), right.to_vec(), top.to_vec()]
}

// REQ-RND-043, criteria 1 and 2
#[test]
fn req_rnd_043_a_box_shows_its_textures_once_in_each_metre_of_each_face() {
    let material = split(TextureMapping::Box, Vec2::ONE);
    let shot = require_gpu!(shoot_box("mapping_box", Vec3::ZERO, BOX, material));
    // Across the front and the top is +X, across the right is -Z: a metre has a red
    // half and then a blue half, from -2 metres, and so from 0 metres too.
    let alternate = vec![true, false, true, false];
    for (face, points) in ["front", "right", "top"]
        .iter()
        .zip(points_on_faces(Vec3::ZERO))
    {
        assert_eq!(halves(&shot, &points), alternate, "the {face}");
    }
}

// REQ-RND-043, criterion 3
#[test]
fn req_rnd_043_the_scale_of_the_coordinates_sets_the_size_in_metres() {
    let material = split(TextureMapping::Box, Vec2::splat(0.5));
    let shot = require_gpu!(shoot_box("mapping_box_half", Vec3::ZERO, BOX, material));
    // The picture covers two metres: red from 0 to 1 metre, blue from 1 to 2.
    let points = [-1.75, -1.25, -0.75, 0.25, 1.25].map(|x| Vec3::new(x, 0.2, 1.5));
    assert_eq!(halves(&shot, &points), vec![true, true, false, true, false]);
}

// REQ-RND-043, criterion 4
#[test]
fn req_rnd_043_the_coordinates_of_the_mesh_repeat_by_the_scale() {
    let cube = Vec3::splat(2.0);
    let once = split(TextureMapping::Mesh, Vec2::ONE);
    let shot = require_gpu!(shoot_box("mapping_mesh_once", Vec3::ZERO, cube, once));
    let points = [-0.75, -0.25, 0.25, 0.75].map(|x| Vec3::new(x, 0.2, 1.0));
    // The coordinates of the mesh go once across the face, whatever its size.
    assert_eq!(halves(&shot, &points), vec![true, true, false, false]);
    let twice = split(TextureMapping::Mesh, Vec2::new(2.0, 1.0));
    let shot = require_gpu!(shoot_box("mapping_mesh_twice", Vec3::ZERO, cube, twice));
    assert_eq!(halves(&shot, &points), vec![true, false, true, false]);
}

// REQ-RND-043, criterion 5
#[test]
fn req_rnd_043_the_textures_move_with_the_box() {
    let material = split(TextureMapping::Box, Vec2::ONE);
    let at = Vec3::new(0.3, 0.0, -0.4);
    let shot = require_gpu!(shoot_box("mapping_box_moved", at, BOX, material));
    let alternate = vec![true, false, true, false];
    for (face, points) in ["front", "right", "top"].iter().zip(points_on_faces(at)) {
        assert_eq!(halves(&shot, &points), alternate, "the {face}");
    }
}

// REQ-RND-043, criterion 6
#[test]
fn req_rnd_043_a_normal_map_tilts_the_same_way_on_each_face() {
    // A picture that tilts every normal towards the side where its coordinates grow
    // across.
    let path = split_texture("mapping_tilt", [200, 128, 220, 255], [200, 128, 220, 255]);
    let tilted = |mapping| Material {
        texture_mapping: mapping,
        ..matte(0.8, 0.8, 0.8).with_normal_texture(path.clone())
    };
    let cube = Vec3::ONE;
    let mesh = require_gpu!(shoot_box(
        "mapping_tilt_mesh",
        Vec3::ZERO,
        cube,
        tilted(TextureMapping::Mesh)
    ));
    let mapped = require_gpu!(shoot_box(
        "mapping_tilt_box",
        Vec3::ZERO,
        cube,
        tilted(TextureMapping::Box)
    ));
    let plain = require_gpu!(shoot_box(
        "mapping_tilt_none",
        Vec3::ZERO,
        cube,
        matte(0.8, 0.8, 0.8)
    ));
    let faces = [
        Vec3::new(0.0, 0.0, 0.5),
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(0.0, 0.5, 0.0),
    ];
    for face in faces {
        let (with_mesh, with_box) = (mesh.luma(face), mapped.luma(face));
        assert!(
            (with_mesh - with_box).abs() < 0.02,
            "{face}: {with_mesh} and {with_box}"
        );
    }
    // The tilt shows, so that the faces compare something.
    let changed = faces
        .iter()
        .any(|face| (mesh.luma(*face) - plain.luma(*face)).abs() > 0.03);
    assert!(changed, "the normal map has no effect");
}

/// Writes a picture that is opaque in the middle half across and transparent at both ends.
/// It is the same when it is turned over across, as the back of a box shows it.
fn middle_texture() -> String {
    let image = image::RgbaImage::from_fn(64, 64, |x, _| {
        let alpha = if (16..48).contains(&x) { 255 } else { 0 };
        image::Rgba([255, 255, 255, alpha])
    });
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mapping_middle.png");
    image.save(&path).expect("save texture");
    path.to_string_lossy().into_owned()
}

/// A thin panel of 4 by 1 metres with holes, standing over a floor, and the sun behind it:
/// the floor in front of the panel, where its shadow lies, as a camera sees it.
fn shoot_shadow(name: &str, mapping: TextureMapping) -> Option<Shot> {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 5.0, -5.0), Vec3::new(0.0, 0.0, -1.0));
    let light = DirectionalLight::new(Vec3::new(0.0, -1.0, -1.0).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(2.0).with_shadows(true));
    let panel = Material {
        alpha_cutoff: Some(0.5),
        texture_mapping: mapping,
        ..matte(1.0, 1.0, 1.0).with_base_color_texture(middle_texture())
    };
    scene.cube(Vec3::new(0.0, 1.0, 0.0), Vec3::new(4.0, 1.0, 0.05), panel);
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    scene.shoot(name, &config, 1)
}

// REQ-RND-043, criterion 6
#[test]
fn req_rnd_043_a_shadow_has_the_holes_that_the_box_shows() {
    let mapped = require_gpu!(shoot_shadow("mapping_shadow_box", TextureMapping::Box));
    // The panel is opaque from a quarter to three quarters of each metre, so its shadow
    // falls on the floor at -1.5, -0.5 and 0.5 metres, and the sun reaches it at -1, 0 and 1.
    let floor = |x: f32| mapped.luma(Vec3::new(x, 0.0, -1.0));
    let (dark, lit) = ([-1.5, -0.5, 0.5].map(floor), [-1.0, 0.0, 1.0].map(floor));
    let darkest_lit = lit.iter().copied().fold(f32::MAX, f32::min);
    for shadow in dark {
        assert!(
            shadow < darkest_lit - 0.1,
            "shadow {dark:?} against light {lit:?}"
        );
    }
    // With the coordinates of the mesh the middle half of the panel is opaque.
    let mesh = require_gpu!(shoot_shadow("mapping_shadow_mesh", TextureMapping::Mesh));
    let middle = mesh.luma(Vec3::new(0.0, 0.0, -1.0));
    let end = mesh.luma(Vec3::new(-1.5, 0.0, -1.0));
    assert!(middle < end - 0.1, "{middle} against {end}");
}
