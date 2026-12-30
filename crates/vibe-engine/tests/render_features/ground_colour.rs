//! REQ-RND-168: a scene states the colour of its ground, and where the sky lights the
//! surroundings a matt face receives, in the place of the lower half of the sky, that colour
//! times the light on level ground.
//!
//! Read as light before the display curve, at unit exposure, in the middle of one face of a
//! block that hangs in the open. The camera sees each face at the same angle, so that the
//! same share of the light enters each.

use std::f32::consts::PI;

use image::Rgba32FImage;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientGround, AmbientLight, DirectionalLight, Material, QualityTier, RenderConfig,
    SkyOpenness, Surface,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::open_sky::wait_for_cells;

mod thin;
mod water;

/// The colour of the ground. Each part is a step of the ten bits that carry it.
const GROUND: Vec3 = Vec3::new(1.0, 2.0 / 3.0, 1.0 / 3.0);
/// The middle of the block, which is 2 m wide.
const BLOCK: Vec3 = Vec3::new(0.0, 2.0, 0.0);
/// The part of a light that a test allows a measured light to be off.
const BOUND: f32 = 0.02;
const BOTH_WAYS: [Surface; 2] = [Surface::Deferred, Surface::Forward];

/// A face of the block, by the direction that it looks in.
#[derive(Clone, Copy, Debug)]
enum Face {
    Up,
    Down,
    Wall,
}

impl Face {
    fn normal(self) -> Vec3 {
        match self {
            Self::Up => Vec3::Y,
            Self::Down => Vec3::NEG_Y,
            Self::Wall => Vec3::X,
        }
    }

    /// The middle of the face.
    fn middle(self) -> Vec3 {
        BLOCK + self.normal()
    }

    /// A camera 4 m from the middle of the face, 30 degrees off its normal.
    fn eye(self) -> Vec3 {
        let (sine, cosine) = 30_f32.to_radians().sin_cos();
        self.middle() + 4.0 * (self.normal() * cosine + Vec3::Z * sine)
    }
}

/// The light of a scene.
#[derive(Clone, Copy)]
struct Light {
    /// The brightness of a sky that is the same in all directions, or `None` for the sky
    /// that every game has, which is brighter above than below.
    even_sky: Option<f32>,
    /// The illuminance of the sun on a face that looks at it, and its height in degrees.
    sun: f32,
    height: f32,
    /// The light from all sides.
    ambient: f32,
    ground: Option<Vec3>,
}

impl Light {
    /// No light at all, under a black sky.
    const NONE: Self = Self {
        even_sky: Some(0.0),
        sun: 0.0,
        height: 50.0,
        ambient: 0.0,
        ground: None,
    };
    /// A day: the sky of every game, a sun at 50 degrees, and some light from all sides.
    const DAY: Self = Self {
        even_sky: None,
        sun: 3.0,
        ambient: 0.2,
        ..Self::NONE
    };

    fn with_ground(self) -> Self {
        Self {
            ground: Some(GROUND),
            ..self
        }
    }

    /// Adds the sun, the sky and the settings of the scene.
    fn light(self, scene: &mut TestScene) {
        let (sine, cosine) = self.height.to_radians().sin_cos();
        let sun = DirectionalLight::new(Vec3::new(cosine, -sine, 0.0), Vec3::ONE);
        // Without a sun, the engine adds one of its own.
        scene.sun(sun.with_intensity(self.sun));
        if self.even_sky.is_none() {
            scene.sky();
        }
        let ambient = AmbientLight::new(Vec3::ONE, self.ambient);
        let mut settings = scene.doc.spawn("Environment");
        settings = settings.component("AmbientLight", &ambient);
        if let Some(color) = self.ground {
            settings = settings.component("AmbientGround", &AmbientGround::new(color));
        }
        settings.build();
    }

    fn config(self, surface: Surface) -> RenderConfig {
        let mut config = RenderConfig {
            surface,
            ..Default::default()
        };
        config.debug.uniform_sky = self.even_sky;
        config
    }
}

/// A rough material of one grey, whose light is almost all matt.
fn rough(grey: f32) -> Material {
    Material {
        roughness: 1.0,
        ..matte(grey, grey, grey)
    }
}

/// The block of a grey in a light, seen by the camera of a face.
fn block(face: Face, grey: f32, light: Light) -> TestScene {
    let mut scene = TestScene::new(face.eye(), face.middle());
    scene.cube(BLOCK, Vec3::splat(2.0), rough(grey));
    light.light(&mut scene);
    scene
}

/// The picture of a scene before the display curve.
fn picture(scene: &TestScene, config: &RenderConfig) -> Option<Rgba32FImage> {
    let mut renderer: HeadlessRenderer = scene.renderer(config)?;
    if let SkyOpenness::Cells(_) = config.sky_openness {
        renderer.render_hdr(1).expect("a picture");
        wait_for_cells(&mut renderer);
    }
    Some(renderer.render_hdr(4).expect("a picture"))
}

/// The light of a picture at a place of its scene.
fn at(picture: &Rgba32FImage, scene: &TestScene, place: Vec3) -> Vec3 {
    let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
    let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
    assert!(light.is_finite(), "a light of {light} at {place}");
    light
}

/// The light in the middle of a face of the white block.
fn seen(face: Face, light: Light, config: &RenderConfig) -> Option<Vec3> {
    let scene = block(face, 1.0, light);
    Some(at(&picture(&scene, config)?, &scene, face.middle()))
}

/// The matt light of a face of the white block: what it shows more than a black block, which
/// mirrors the same.
fn matt(face: Face, light: Light, surface: Surface) -> Option<Vec3> {
    let config = light.config(surface);
    let white = seen(face, light, &config)?;
    let black = block(face, 0.0, light);
    let black = at(&picture(&black, &config)?, &black, face.middle());
    Some(white - black)
}

/// What the colour of the ground adds to the light of a face.
fn gain(face: Face, light: Light, config: &RenderConfig) -> Option<Vec3> {
    let with = seen(face, light.with_ground(), config)?;
    Some(with - seen(face, light, config)?)
}

/// Asserts that a light is within [`BOUND`] of another one, which is there, for each colour.
/// A colour of which less than a tenth of the brightest is expected is held to that tenth.
fn assert_near(actual: Vec3, expected: Vec3, what: &str) {
    let brightest = expected.abs().max_element();
    assert!(brightest > 1e-3, "{what}: nothing to compare with");
    let held_to = expected.abs().max(Vec3::splat(0.1 * brightest));
    let off = ((actual - expected) / held_to).abs().max_element();
    println!("{what}: {actual}, expected {expected}, off by {off:.4}");
    assert!(off <= BOUND, "{what}: {actual}, expected {expected}");
}

/// The share of the light of the sky and of the sun that enters the faces, at the angle of
/// the cameras: measured with a sun alone on the face that looks up, which shows this share
/// of `sun × sin(height) / π`.
fn entered(surface: Surface) -> Option<f32> {
    let alone = Light {
        sun: 3.0,
        ..Light::NONE
    };
    let lit = matt(Face::Up, alone, surface)?;
    let arriving = alone.sun * alone.height.to_radians().sin() / PI;
    Some(lit.x / arriving)
}

// REQ-RND-168, criterion 2
#[test]
fn req_rnd_168_a_face_that_looks_down_shows_the_ground_under_the_light_of_the_day() {
    for surface in BOTH_WAYS {
        let day = Light::DAY;
        let share = require_gpu!(entered(surface));
        assert!((0.8..=1.0).contains(&share), "a share of {share}");
        let ambient = Light {
            ambient: day.ambient,
            ..Light::NONE
        };
        // The light from all sides, as a face shows it; and the face that looks up, which
        // shows it and what enters of the light on level ground: of the sky and of the sun.
        let ambient = matt(Face::Up, ambient, surface).expect("same GPU");
        let level = matt(Face::Up, day, surface).expect("same GPU");
        let without = matt(Face::Down, day, surface).expect("same GPU");
        let with = matt(Face::Down, day.with_ground(), surface).expect("same GPU");
        println!(
            "{surface:?}: share {share:.4}, ambient {ambient}, up {level}, \
             down without the ground {without}, with it {with}"
        );
        // In the light on level ground the ambient light counts as light that arrives.
        let expected = ambient + GROUND * (level - ambient + share * ambient);
        assert_near(with, expected, &format!("{surface:?}, down"));
        assert!(
            (with - without).abs().max_element() > 0.1,
            "{surface:?}: the ground changes too little to be seen: {without}, then {with}"
        );
    }
}

/// The pixels of two pictures that differ in a bit, and of them those within 20 pixels of a
/// place.
fn differing(a: &Rgba32FImage, b: &Rgba32FImage, (x, y): (u32, u32)) -> (usize, usize) {
    let near = |px: u32, py: u32| px.abs_diff(x) <= 20 && py.abs_diff(y) <= 20;
    let pixels = a.enumerate_pixels().zip(b.pixels());
    let differ = pixels.filter(|((_, _, a), b)| {
        let bits = |pixel: &image::Rgba<f32>| pixel.0.map(f32::to_bits);
        bits(a) != bits(b)
    });
    let places: Vec<(u32, u32)> = differ.map(|((px, py, _), _)| (px, py)).collect();
    let close = places.iter().filter(|(px, py)| near(*px, *py)).count();
    (places.len(), close)
}

// REQ-RND-168, criterion 2
#[test]
fn req_rnd_168_a_face_that_looks_up_keeps_its_light_to_the_last_bit() {
    for surface in BOTH_WAYS {
        let day = Light::DAY;
        let config = day.config(surface);
        let scene = block(Face::Up, 1.0, day);
        let without = require_gpu!(picture(&scene, &config));
        let scene = block(Face::Up, 1.0, day.with_ground());
        let with = picture(&scene, &config).expect("same GPU");
        let middle = scene.pixel(Face::Up.middle(), WIDTH, HEIGHT);
        let (all, on_top) = differing(&without, &with, middle);
        println!("{surface:?}: {all} pixels differ, {on_top} of them on the face that looks up");
        assert!(at(&with, &scene, Face::Up.middle()).min_element() > 0.1);
        assert_eq!(on_top, 0, "{surface:?}: the face that looks up changed");
        // The side of the block that this camera sees below it does change.
        assert!(all > 100, "{surface:?}: the ground changes nothing at all");
    }
    // Where all pixels are lit at once, the normal of a pixel is kept unfolded in 16-bit
    // floats, and can come back a step or two of a float below straight up. This camera is
    // one for which it does, by two steps: found by replaying the unfolding, the 16-bit
    // floats and the turn back to the world on the processor, for cameras on a grid of
    // quarter metres. It sees nothing but a level floor.
    let floor = |light: Light| {
        let mut scene = TestScene::new(Vec3::new(1.75, 3.25, 2.75), Vec3::ZERO);
        let plane = scene.doc.spawn_plane().scale(400.0, 1.0, 400.0);
        plane.material(rough(1.0)).build();
        light.light(&mut scene);
        picture(&scene, &light.config(Surface::Deferred)).expect("same GPU")
    };
    let (without, with) = (floor(Light::DAY), floor(Light::DAY.with_ground()));
    let (all, _) = differing(&without, &with, (0, 0));
    println!("Deferred, a level floor from a camera of its own: {all} pixels differ");
    assert!(with.get_pixel(WIDTH / 2, HEIGHT / 2).0[0] > 0.1, "no floor");
    assert_eq!(all, 0, "the level floor changed");
}

// REQ-RND-168, criterion 3
#[test]
fn req_rnd_168_a_wall_gets_half_of_what_a_face_that_looks_down_gets() {
    for surface in BOTH_WAYS {
        let day = Light::DAY;
        let config = day.config(surface);
        let down = require_gpu!(gain(Face::Down, day, &config));
        let wall = gain(Face::Wall, day, &config).expect("same GPU");
        println!("{surface:?}: the ground adds {down} below and {wall} to the wall");
        assert!(
            down.abs().max_element() > 0.05,
            "{surface:?}: no gain below"
        );
        assert_near(wall, 0.5 * down, &format!("{surface:?}, wall"));
    }
}

// REQ-RND-168, criterion 4
#[test]
fn req_rnd_168_the_light_on_level_ground_follows_the_sun_and_the_sky() {
    for surface in BOTH_WAYS {
        let share = require_gpu!(entered(surface));
        let lit = |light: Light| matt(Face::Up, light, surface).expect("same GPU");
        let below = |light: Light| {
            let light = light.with_ground();
            matt(Face::Down, light, surface).expect("same GPU")
        };
        let (sky, ambient) = (0.5, 0.2);
        let of_sky = lit(Light {
            even_sky: Some(sky),
            ..Light::NONE
        });
        let of_ambient = lit(Light {
            ambient,
            ..Light::NONE
        });
        let sunless = Light {
            even_sky: Some(sky),
            ambient,
            ..Light::NONE
        };
        // Without a sun: the share of the sky and of the ambient light alone.
        let level = of_sky + share * of_ambient;
        let dark = below(sunless);
        assert_near(dark, of_ambient + GROUND * level, &format!("{surface:?}"));
        // A higher sun gives more: what it gives a face that looks up.
        let mut last = dark;
        for height in [30.0, 60.0] {
            let sun = Light {
                sun: 3.0,
                height,
                ..Light::NONE
            };
            let of_sun = lit(sun);
            let seen = below(Light {
                sun: sun.sun,
                height,
                ..sunless
            });
            let expected = of_ambient + GROUND * (level + of_sun);
            assert_near(seen, expected, &format!("{surface:?}, a sun at {height}"));
            assert!(seen.x > last.x + 0.1, "{surface:?}: {last}, then {seen}");
            last = seen;
        }
    }
}

// REQ-RND-168, criterion 2: also where a surface gets the light of the part of the sky that
// it sees (REQ-RND-156). The block hides nothing below its own face, so that face gets what
// it gets without the cells, less what the cells take for hidden.
#[test]
fn req_rnd_168_the_ground_counts_where_the_open_part_of_the_sky_is_found() {
    let day = Light::DAY;
    let plain = day.config(Surface::Deferred);
    let cells = RenderConfig {
        sky_openness: SkyOpenness::Cells(QualityTier::Medium),
        ..plain.clone()
    };
    let open = require_gpu!(gain(Face::Down, day, &plain));
    let found = gain(Face::Down, day, &cells).expect("same GPU");
    println!("the ground adds {open} below without the cells and {found} with them");
    // Of red, which the ground sends back whole.
    assert!(open.x > 0.05, "no gain below");
    let part = found.x / open.x;
    assert!(
        (0.5..=1.0 + BOUND).contains(&part),
        "with the cells the ground adds {found}, without them {open}"
    );
}
