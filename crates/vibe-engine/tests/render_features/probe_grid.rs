//! The grid of probes of a scene that is too large for one grid: it covers the ground that
//! the view shows, also from high above and from an orthographic camera far back
//! (REQ-RND-066).

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use image::Rgba32FImage;
use vibe_engine::advanced::math::camera::rh::proj::directx;
use vibe_engine::math::{Mat4, Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AerialPerspective, Camera, CameraExposure, IndirectLight, Material, Skybox,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;
use crate::daylight::{config, sun, SUNNY};
use crate::indirect_light::SETTLED;

/// The direction in which the sun of a new scene of the editor shines.
const SUN_DIRECTION: Vec3 = Vec3::new(-0.536, -0.742, 0.402);
/// The side of the square of floor whose light is measured, in metres, as in the test of
/// REQ-EDITOR-144: every view measures the same square, whatever the size of a pixel.
const PATCH: f32 = 1.0;
const FOV_DEGREES: f32 = 60.0;
/// The height of the picture of the orthographic camera: that of the perspective one 15 m
/// above, at the floor.
const ORTHOGRAPHIC_HEIGHT: f32 = 17.32;

/// The shadow of a place inside the pillar, 5 m up, beside the pillar and inside the edges of
/// its shadow; and a place in the sun on the same side of the pillar.
fn shade_and_sun() -> [Vec3; 2] {
    let shade = Vec3::new(-1.0, 5.0, 1.0) + SUN_DIRECTION * (5.0 / -SUN_DIRECTION.y);
    [shade, Vec3::new(shade.x, 0.0, -2.0)]
}

/// A view straight down at the middle between the two places.
#[derive(Debug, Clone, Copy)]
enum View {
    /// In perspective, from a height.
    Above(f32),
    /// Orthographic, from a height.
    Orthographic(f32),
}

impl View {
    fn eye(self) -> Vec3 {
        let [shade, sunny] = shade_and_sun();
        let middle = (shade + sunny) * 0.5;
        let height = match self {
            Self::Above(height) | Self::Orthographic(height) => height,
        };
        Vec3::new(middle.x, height, middle.z)
    }

    /// Looking down, with the top of the picture towards -z.
    fn rotation() -> Quat {
        Quat::from_rotation_x(-FRAC_PI_2)
    }

    fn camera(self) -> Camera {
        match self {
            Self::Above(_) => Camera::perspective(FOV_DEGREES, 16.0 / 9.0, 0.1, 1000.0),
            Self::Orthographic(_) => Camera::orthographic(ORTHOGRAPHIC_HEIGHT, 0.1, 1000.0),
        }
    }

    fn view_projection(self) -> Mat4 {
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let projection = match self {
            Self::Above(_) => directx::perspective(FOV_DEGREES.to_radians(), aspect, 0.1, 1000.0),
            Self::Orthographic(_) => {
                let (right, top) = (
                    ORTHOGRAPHIC_HEIGHT * aspect / 2.0,
                    ORTHOGRAPHIC_HEIGHT / 2.0,
                );
                directx::orthographic(-right, right, -top, top, 0.1, 1000.0)
            }
        };
        let view = Mat4::from_rotation_translation(Self::rotation(), self.eye()).inverse();
        projection * view
    }

    fn name(self) -> String {
        match self {
            Self::Above(height) => format!("above_{height}"),
            Self::Orthographic(height) => format!("orthographic_{height}"),
        }
    }
}

/// The floor of a new scene of the editor: a slab of 2000 × 0.1 × 2000 m with its top at 0
/// and an albedo of 0.3, in the sun and under the sky. A pillar of 4 × 6 × 4 m stands at the
/// origin. The view looks straight down.
fn floor_with_pillar(view: View) -> TestScene {
    let mut doc = SceneDocument::new("probe grid");
    doc.spawn("Camera")
        .position_vec(view.eye())
        .rotation(View::rotation())
        .camera(view.camera())
        .component("CameraExposure", &CameraExposure::new(SUNNY))
        .build();
    doc.spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    let (eye, target) = (view.eye(), Vec3::ZERO);
    let mut scene = TestScene { doc, eye, target };
    scene.sun(sun(-SUN_DIRECTION, Vec3::ONE));
    let matt = |albedo: f32| Material {
        roughness: 1.0,
        ..matte(albedo, albedo, albedo)
    };
    let floor = Vec3::new(2000.0, 0.1, 2000.0);
    scene.cube(Vec3::new(0.0, -0.05, 0.0), floor, matt(0.3));
    scene.cube(
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(4.0, 6.0, 4.0),
        matt(0.6),
    );
    scene
}

/// A renderer of the scene, with the light of the probes or only that of the sky, and
/// without the air between the camera and the floor, which differs between the views.
fn renderer(scene: &TestScene, probes: bool) -> Option<HeadlessRenderer> {
    let mut config = config();
    config.aerial_perspective = AerialPerspective::None;
    if probes {
        config.indirect_light = IndirectLight::Probes;
    }
    scene.renderer(&config)
}

/// The mean luminance, in linear light, of the square of floor of side [`PATCH`] around
/// `point`. Each pixel counts by the part of it that the square covers.
fn luminance_at(picture: &Rgba32FImage, view_projection: Mat4, point: Vec3) -> f64 {
    let [width, height] = [WIDTH as f32, HEIGHT as f32];
    let pixel_of = |corner: Vec3| {
        let ndc = view_projection.project_point3(point + corner * (PATCH / 2.0));
        [(ndc.x * 0.5 + 0.5) * width, (0.5 - ndc.y * 0.5) * height]
    };
    let [a, b] = [
        pixel_of(Vec3::new(-1.0, 0.0, -1.0)),
        pixel_of(Vec3::new(1.0, 0.0, 1.0)),
    ];
    let ([x0, y0], [x1, y1]) = (
        [a[0].min(b[0]), a[1].min(b[1])],
        [a[0].max(b[0]), a[1].max(b[1])],
    );
    assert!(x0 >= 0.0 && y0 >= 0.0 && x1 <= width && y1 <= height);
    // The part of the pixel from `start` to `start + 1` that lies between `low` and `high`.
    let covered = |start: u32, low: f32, high: f32| {
        f64::from((high.min(start as f32 + 1.0) - low.max(start as f32)).max(0.0))
    };
    let (mut sum, mut area) = (0.0, 0.0);
    for y in y0.floor() as u32..y1.ceil() as u32 {
        for x in x0.floor() as u32..x1.ceil() as u32 {
            let part = covered(x, x0, x1) * covered(y, y0, y1);
            let [r, g, b, _] = picture.get_pixel(x, y).0;
            sum += part * f64::from(luma(Vec3::new(r, g, b)));
            area += part;
        }
    }
    sum / area
}

/// The light of the floor in the shade of the pillar and in the sun, seen from `view`.
fn light(view: View, probes: bool) -> Option<[f64; 2]> {
    let scene = floor_with_pillar(view);
    let mut renderer = renderer(&scene, probes)?;
    renderer.run(SETTLED).expect("frames should render");
    let picture = renderer.render_hdr(1).expect("a frame should render");
    let name = format!("probe_grid_{}_{probes}", view.name());
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
    std::fs::create_dir_all(&dir).expect("create image directory");
    let shown = renderer.render(1).expect("a frame should render");
    shown
        .save(dir.join(format!("{name}.png")))
        .expect("save image");
    let view_projection = view.view_projection();
    Some(shade_and_sun().map(|point| luminance_at(&picture, view_projection, point)))
}

/// Whether the light of the probes differs from that of the sky alone by more than 10 %.
fn differs(probes: f64, sky: f64) -> bool {
    (probes / sky - 1.0).abs() > 0.1
}

// REQ-RND-066, criterion 5
#[test]
fn req_rnd_066_the_floor_below_a_high_view_has_the_light_of_the_probes() {
    // From 8 m, the floor lies inside a grid around the camera too.
    let near = require_gpu!(light(View::Above(8.0), true));
    let sky_near = light(View::Above(8.0), false).expect("there is a GPU");
    assert!(
        differs(near[0], sky_near[0]),
        "the probes do not change the shade: {near:?}, and {sky_near:?} with the sky alone"
    );
    for view in [
        View::Above(15.0),
        View::Above(60.0),
        View::Orthographic(150.0),
    ] {
        let [shade, sunny] = light(view, true).expect("there is a GPU");
        let [sky_shade, _] = light(view, false).expect("there is a GPU");
        let seen = format!(
            "{view:?}: {shade:.4} in the shade and {sunny:.4} in the sun, \
             {sky_shade:.4} in the shade with the sky alone; from 8 m {:.4} and {:.4}",
            near[0], near[1]
        );
        assert!(
            differs(shade, sky_shade),
            "only the sky lights the shade, {seen}"
        );
        assert!((shade / near[0] - 1.0).abs() < 0.05, "in the shade, {seen}");
        assert!((sunny / near[1] - 1.0).abs() < 0.02, "in the sun, {seen}");
    }
}
