//! REQ-RND-153: what the picture of the rays may not do (#1318). A pixel of one of its
//! smaller sizes is the mean of the rays that it covers, whatever they left from. A panel in
//! front of a floor does not take the reflection of the floor behind it, and one small
//! mirror alone in a large picture keeps the image that its own rays found. Two faces of a
//! box that meet at an edge do share light near it, within bounds.

use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, QualityTier, Reflections, RenderConfig, SsrSettings};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::gpu_driver;

/// The size of the pictures of the panels: odd both ways, so that the last column and the
/// last row have no neighbour in the smaller sizes.
const ODD: (u32, u32) = (481, 271);

/// A metal of `roughness`.
fn metal(roughness: f32) -> Material {
    Material {
        base_color: Vec3::splat(0.9).extend(1.0),
        metallic: 1.0,
        roughness,
        ..Default::default()
    }
}

/// The light of a scene before the tone curve, in a picture of `size`.
fn light(
    scene: &TestScene,
    settings: Option<SsrSettings>,
    size: (u32, u32),
) -> Option<Rgba32FImage> {
    let config = RenderConfig {
        reflections: settings.map_or(Reflections::SkyOnly, Reflections::ScreenSpace),
        ..Default::default()
    };
    let (doc, config) = (scene.doc.clone(), scene.with_light(&config));
    let mut renderer = gpu_driver::open(|| HeadlessRenderer::new(doc, config, size.0, size.1))?;
    Some(renderer.render_hdr(8).expect("frames should render"))
}

/// How bright a pixel is.
fn at(light: &Rgba32FImage, x: u32, y: u32) -> f32 {
    let p = light.get_pixel(x, y).0;
    luma(Vec3::new(p[0], p[1], p[2]))
}

/// Where the two panels stand: the middle of each. The second is cut by the right edge of
/// the picture.
const PANELS: [Vec3; 2] = [Vec3::new(-0.5, 0.7, 2.5), Vec3::new(1.45, 0.7, 2.5)];
/// How wide and how high a panel is, in metres: higher than the camera, and without a
/// thickness. A face of its own beside the one that is measured would send rays too, from
/// the same distance, which is another matter (the known limits of ADR-0224).
const PANEL: (f32, f32) = (0.6, 1.4);
/// A place on the floor between the panels that mirrors the wall.
const FLOOR: Vec3 = Vec3::new(0.3, 0.0, 1.0);

/// A rough metal floor that ends two metres before the camera, and behind it a wall that
/// glows with `glow`.
fn floor_and_wall(glow: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    scene.cube(
        Vec3::new(0.0, -0.5, -4.0),
        Vec3::new(20.0, 1.0, 12.0),
        metal(0.4),
    );
    scene.cube(
        Vec3::new(0.0, 2.0, -2.0),
        Vec3::new(20.0, 4.0, 0.1),
        glowing(Vec3::ONE, glow),
    );
    scene
}

/// The floor and the wall, and in front of the floor's end two rough metal panels that face
/// the camera. The mirror rays of a panel go down towards the camera, where nothing is.
fn panels(glow: f32) -> TestScene {
    let mut scene = floor_and_wall(glow);
    for panel in PANELS {
        let plate = scene.doc.spawn("Panel").position_vec(panel);
        let plate = plate
            .rotation_degrees(90.0, 0.0, 0.0)
            .scale(PANEL.0, 1.0, PANEL.1);
        plate.mesh_plane().material(metal(0.4)).build();
    }
    scene
}

/// The pixels of an upright face that are `inside` pixels or more inside its outline, the
/// sides measured along each row: the camera looks down, so the sides of the face lean.
/// The face has its middle at `middle` and is `size` wide and high. Where the picture cuts
/// the face, its pixels go up to the picture's edge.
fn face(scene: &TestScene, middle: Vec3, size: (f32, f32), inside: f32) -> Vec<(u32, u32)> {
    let corner = |right: f32, up: f32| {
        let place = middle + Vec3::new(right * size.0 / 2.0, up * size.1 / 2.0, 0.0);
        scene.on_screen(place, ODD.0, ODD.1)
    };
    let (top_left, top_right) = (corner(-1.0, 1.0), corner(1.0, 1.0));
    let (low_left, low_right) = (corner(-1.0, -1.0), corner(1.0, -1.0));
    // Where a side is in the row of a pixel: the nearer to the middle of its two ends there.
    let side = |top: (f32, f32), low: (f32, f32), y: f32| {
        let at = |y: f32| top.0 + (low.0 - top.0) * (y - top.1) / (low.1 - top.1);
        (at(y), at(y + 1.0))
    };
    let first = (top_left.1.max(top_right.1) + inside).ceil().max(0.0) as u32;
    let last = (low_left.1.min(low_right.1) - inside)
        .floor()
        .min(ODD.1 as f32) as u32;
    let row = |y: u32| {
        let (left, right) = (
            side(top_left, low_left, y as f32),
            side(top_right, low_right, y as f32),
        );
        let from = (left.0.max(left.1) + inside).ceil().max(0.0) as u32;
        let to = (right.0.min(right.1) - inside).floor().min(ODD.0 as f32) as u32;
        (from..to).map(move |x| (x, y))
    };
    (first..last).flat_map(row).collect()
}

/// The reverse of criterion 3: a panel in front of the floor, whose own rays find nothing,
/// does not take what the rays of the floor behind it brought back. Its face is the same
/// whether the wall that the floor mirrors glows or not, up to the last column of a picture
/// of an odd size.
#[test]
fn req_rnd_153_a_panel_does_not_take_the_reflection_of_the_floor_behind_it() {
    let medium = Some(QualityTier::Medium.ssr_settings());
    let (lit_scene, dark_scene) = (panels(4.0), panels(0.0));
    let lit = require_gpu!(light(&lit_scene, medium, ODD));
    let dark = require_gpu!(light(&dark_scene, medium, ODD));
    let (x, y) = lit_scene.pixel(FLOOR, ODD.0, ODD.1);
    let mirrored = at(&lit, x, y) - at(&dark, x, y);
    assert!(
        mirrored.is_finite() && mirrored > 0.5,
        "the floor mirrors the wall with {mirrored}"
    );
    for (panel, name) in PANELS
        .into_iter()
        .zip(["in the picture", "at its right edge"])
    {
        let face = face(&lit_scene, panel, PANEL, 3.0);
        assert!(face.len() > 4000, "{name}: {} pixels", face.len());
        let taken = |(x, y): &(u32, u32)| (at(&lit, *x, *y) - at(&dark, *x, *y)).abs();
        let worst = face.iter().map(taken).fold(0.0, f32::max);
        let last = face.iter().map(|pixel| pixel.0).max();
        println!(
            "the panel {name}, {} pixels to column {last:?}: {:.4} of what the floor mirrors",
            face.len(),
            worst / mirrored
        );
        // The panel at the edge is measured up to the last column of the picture.
        let cut = name == "at its right edge";
        assert!(
            !cut || last == Some(ODD.0 - 1),
            "{name}: to column {last:?}"
        );
        assert!(face.iter().all(|pixel| taken(pixel).is_finite()));
        assert!(worst < 0.02 * mirrored, "{name}: {worst} of {mirrored}");
    }
}

/// Where the box stands and how wide, high and thick it is, in metres. It is lower than the
/// camera, which sees its top.
const BOX: (Vec3, Vec3) = (Vec3::new(-0.5, 0.4, 2.5), Vec3::new(0.6, 0.8, 0.04));

/// The floor and the wall, and in front of the floor's end a rough metal box. Its top
/// mirrors the wall, and its front, as a panel's, mirrors nothing.
fn a_box(glow: f32) -> TestScene {
    let mut scene = floor_and_wall(glow);
    scene.cube(BOX.0, BOX.1, metal(0.4));
    scene
}

/// The most that the front of the box changes with the wall, among its pixels `inside`
/// pixels or more inside its outline, as a part of `mirrored`.
fn shared(lit: &Rgba32FImage, dark: &Rgba32FImage, inside: f32, mirrored: f32) -> f32 {
    let front = BOX.0 + Vec3::Z * BOX.1.z / 2.0;
    let face = face(&a_box(0.0), front, (BOX.1.x, BOX.1.y), inside);
    assert!(face.len() > 1000, "{} pixels", face.len());
    let taken = |(x, y): &(u32, u32)| (at(lit, *x, *y) - at(dark, *x, *y)).abs();
    assert!(face.iter().all(|pixel| taken(pixel).is_finite()));
    face.iter().map(taken).fold(0.0, f32::max) / mirrored
}

/// Criterion 11, the bounds of what is not kept apart: the top of a box and its front meet
/// at an edge, where both are at the same distance from the camera, and a pixel of a
/// smaller size across the edge holds the rays of both. The front takes some of what the
/// top mirrors, near the edge and no farther in. Without the picture of the rays it takes
/// nothing.
#[test]
fn req_rnd_153_faces_that_meet_share_light_only_near_their_edge() {
    let medium = QualityTier::Medium.ssr_settings();
    let sharp = SsrSettings {
        cone_borders: false,
        ..medium
    };
    let lit = require_gpu!(light(&a_box(4.0), Some(medium), ODD));
    let dark = require_gpu!(light(&a_box(0.0), Some(medium), ODD));
    let (x, y) = a_box(0.0).pixel(FLOOR, ODD.0, ODD.1);
    let mirrored = at(&lit, x, y) - at(&dark, x, y);
    assert!(
        mirrored.is_finite() && mirrored > 0.5,
        "the floor mirrors the wall with {mirrored}"
    );
    let (near, deep) = (
        shared(&lit, &dark, 3.0, mirrored),
        shared(&lit, &dark, 24.0, mirrored),
    );
    let lit = require_gpu!(light(&a_box(4.0), Some(sharp), ODD));
    let dark = require_gpu!(light(&a_box(0.0), Some(sharp), ODD));
    let without = shared(&lit, &dark, 3.0, mirrored);
    println!(
        "the front of the box takes {near:.4} of what the floor mirrors 3 pixels inside its \
         outline, {deep:.4} from 24 pixels inside, {without:.4} without the picture"
    );
    assert!(near < 0.25, "{near} near the edge");
    assert!(deep < 0.02, "{deep} deep inside");
    assert!(without < 0.02, "{without} without the picture");
}

/// The size of the pictures of the small mirror.
const LARGE: (u32, u32) = (1920, 1080);
/// How bright the block glows that the small mirror shows.
const BRIGHT: f32 = 2000.0;

/// A matte floor with one mirror on it of a few pixels, `right` of the middle, and behind
/// it a block that glows. Nothing else sends a ray.
fn small_mirror(right: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.0, 4.0), Vec3::new(0.0, 0.2, 0.0));
    scene.cube(
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(20.0, 1.0, 20.0),
        matte(0.02, 0.02, 0.02),
    );
    scene.cube(
        Vec3::new(right, 0.0, 1.0),
        Vec3::new(0.012, 0.004, 0.036),
        mirror(Vec3::ONE),
    );
    // The mirror ray of the camera leaves the mirror as far to the side again.
    let block = Vec3::new(2.0 * right, 1.0, -2.0);
    scene.cube(block, Vec3::new(1.0, 1.0, 0.1), glowing(Vec3::ONE, BRIGHT));
    scene
}

/// The brightest pixel of the small mirror.
fn brightest(scene: &TestScene, right: f32, settings: Option<SsrSettings>) -> Option<f32> {
    let light = light(scene, settings, LARGE)?;
    let (x, y) = scene.pixel(Vec3::new(right, 0.002, 1.0), LARGE.0, LARGE.1);
    let around = (y - 5..=y + 5).flat_map(|y| (x - 5..=x + 5).map(move |x| (x, y)));
    Some(around.map(|(x, y)| at(&light, x, y)).fold(0.0, f32::max))
}

/// A few rays of low confidence in a large picture are less than the smaller sizes of the
/// picture of the rays can hold. The mirror that sent them still shows what they found, as
/// it does without that picture, wherever it lies.
#[test]
fn req_rnd_153_one_small_mirror_keeps_what_its_rays_found() {
    let faint = SsrSettings {
        intensity: 0.004,
        ..QualityTier::High.ssr_settings()
    };
    let sharp = SsrSettings {
        cone_borders: false,
        ..faint
    };
    for right in [-0.9, 0.0, 0.613] {
        let scene = small_mirror(right);
        let sky = require_gpu!(brightest(&scene, right, None));
        let without = require_gpu!(brightest(&scene, right, Some(sharp)));
        let with = require_gpu!(brightest(&scene, right, Some(faint)));
        println!("the mirror at {right}: {with:.3} with the picture, {without:.3} without, {sky:.3} with the sky alone");
        let found = without - sky;
        assert!(found.is_finite() && found > 1.0, "the rays found {found}");
        assert!(
            (with - without).abs() < 0.1 * found,
            "{with} with the picture against {without}"
        );
    }
}
