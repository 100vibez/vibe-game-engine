//! A scene looks the same wherever it lies in the world (REQ-RND-179).

use crate::common::*;
use crate::gpu_driver;
use image::RgbaImage;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3, Vec4};
use vibe_engine::prelude::{TextInWorld, TextLook};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    Camera, DirectionalLight, LevelWater, LitAir, Material, Mesh, Projection, QualityTier,
    RenderConfig, Skybox, Smoothing, Sprite, WaterReflection, SAMPLE_PLACES,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const SIZE: (u32, u32) = (960, 540);
/// Where the scene lies, in metres from the origin: 1,000 m, and both numbers are exact.
const FAR: Vec3 = Vec3::new(-960.0, 0.0, 280.0);
/// Frames until temporal smoothing has settled.
const SETTLED: u32 = 6 * SAMPLE_PLACES;

/// Trunks in rows beside a road, seen along it under a low sun from the side and a little behind, so
/// that each throws its shade on others. All of it `moved` from the origin.
fn trunks(moved: Vec3, water: bool) -> SceneDocument {
    let mut scene = SceneDocument::new("Trunks");
    let eye = moved + Vec3::new(0.0, 1.25, 0.0);
    let camera = scene.spawn("Camera").position_vec(eye);
    let camera = camera.looking_at(eye + Vec3::new(0.5, -0.07, -1.0));
    camera.camera_perspective(58.0).build();
    let sky = scene.spawn("Sky");
    sky.component("Skybox", &Skybox::procedural()).build();
    let light = Vec3::new(0.35, -0.35, -1.0).normalize();
    let sun = DirectionalLight::new(light, Vec3::new(1.0, 0.85, 0.6)).with_intensity(8.0);
    let sun = sun.with_shadows(true);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    let ground = scene.spawn_plane().position_vec(moved);
    ground
        .scale(300.0, 1.0, 300.0)
        .material(matte(0.3, 0.25, 0.2))
        .build();
    for tree in 0..60_u32 {
        let (row, step) = (tree % 5, tree / 5);
        let place = Vec3::new(
            3.0 + row as f32 * 5.0,
            3.0,
            -8.0 - step as f32 * 9.0 - row as f32,
        );
        let trunk = scene.spawn_cube().position_vec(moved + place);
        let turn = Quat::from_rotation_y(0.3 * tree as f32);
        let trunk = trunk.rotation(turn).scale(0.7, 6.0, 0.7);
        trunk.material(matte(0.6, 0.5, 0.35)).build();
    }
    if water {
        let sheet = scene
            .spawn_plane()
            .position_vec(moved + Vec3::new(-20.0, 0.1, -40.0));
        let sheet = sheet
            .scale(44.0, 1.0, 70.0)
            .material(matte(0.03, 0.05, 0.04));
        sheet
            .component("LevelWater", &LevelWater { ripples: 0.0 })
            .build();
    }
    scene
}

fn renderer(moved: Vec3, config: &RenderConfig, water: bool) -> Option<HeadlessRenderer> {
    let new = || HeadlessRenderer::new(trunks(moved, water), config.clone(), SIZE.0, SIZE.1);
    let mut renderer = gpu_driver::open(new)?;
    if config.lit_air == LitAir::Volume {
        renderer.world_mut().spawn((FogSettings {
            enabled: true,
            mode: FogMode::Exponential,
            density: 0.006,
            height_falloff: 0.05,
            ..FogSettings::default()
        },));
    }
    Some(renderer)
}

fn configs() -> [(&'static str, RenderConfig, bool); 5] {
    let shadeless = RenderConfig::default();
    let mut plain = shadeless.clone();
    cast_shadows(&mut plain);
    let air = RenderConfig {
        lit_air: LitAir::Volume,
        ..plain.clone()
    };
    let water = RenderConfig {
        water_reflection: WaterReflection::of(QualityTier::High),
        ..plain.clone()
    };
    let smooth = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..plain.clone()
    };
    [
        ("shadeless", shadeless, false),
        ("plain", plain, false),
        ("air", air, false),
        ("water", water, true),
        ("smooth", smooth, false),
    ]
}

/// The places of the scene that are compared with the one at the origin: 1,000 and 10,000 m away.
const PLACES: [(&str, f32); 2] = [("1km", 1.0), ("10km", 10.0)];
/// A difference that counts, of 255.
const STEP: u8 = 8;

/// How many pixels differ by more than [`STEP`], and the largest difference.
fn apart(first: &RgbaImage, second: &RgbaImage) -> (usize, u8) {
    let largest = |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| {
        let differ = a.0.iter().zip(b.0).map(|(a, b)| a.abs_diff(b));
        differ.max().unwrap_or(0)
    };
    let all: Vec<u8> = first.pixels().zip(second.pixels()).map(largest).collect();
    let many = all.iter().filter(|differs| **differs > STEP).count();
    (many, all.into_iter().max().unwrap_or(0))
}

/// The largest step of a pixel over the sample places, as the number of pixels above `step`.
fn restless(renderer: &mut HeadlessRenderer, step: u8) -> usize {
    let (width, height) = SIZE;
    let mut low = vec![255_u8; (width * height) as usize];
    let mut high = vec![0_u8; (width * height) as usize];
    for _ in 0..SAMPLE_PLACES {
        let picture = renderer.render(1).expect("a picture");
        for ((low, high), pixel) in low.iter_mut().zip(&mut high).zip(picture.pixels()) {
            *low = (*low).min(pixel.0[1]);
            *high = (*high).max(pixel.0[1]);
        }
    }
    low.iter()
        .zip(&high)
        .filter(|(low, high)| *high - *low > step)
        .count()
}

/// How far a thing stands before the wall behind it, in metres. That is less than the depth of a
/// pixel is wrong there if the corners are not counted from the camera.
const BEFORE: f32 = 0.03;

/// A wall 40 m away, and close before it a pane of glass, a sprite, a text, a body that shines and
/// one that moves, which is given back.
fn close_before_a_wall(moved: Vec3, smoothing: Smoothing) -> Option<(HeadlessRenderer, Entity)> {
    let scene = TestScene::new(moved, moved + Vec3::NEG_Z);
    let config = RenderConfig {
        smoothing,
        ..scene.with_light(&RenderConfig::default())
    };
    let new = || HeadlessRenderer::new(scene.doc.clone(), config.clone(), SIZE.0, SIZE.1);
    let mut renderer = gpu_driver::open(new)?;
    let world = renderer.world_mut();
    let at = |x: f32, y: f32, before: f32| {
        Transform::from_position(moved + Vec3::new(x, y, before - 40.0))
    };
    let wall = at(0.0, 0.0, -0.5).with_scale(Vec3::new(90.0, 60.0, 1.0));
    world.spawn((wall, Mesh::cube(), matte(0.3, 0.3, 0.3)));
    let sheet = Vec3::new(9.0, 9.0, 0.01);
    let glass = Material {
        base_color: Vec4::new(0.1, 0.3, 0.8, 0.5),
        ..matte(0.1, 0.3, 0.8)
    };
    world.spawn((
        at(-20.0, 8.0, BEFORE).with_scale(sheet),
        Mesh::cube(),
        glass,
    ));
    let shines = Material {
        emissive: Vec3::new(1.0, 0.5, 0.1),
        emissive_intensity: 6.0,
        ..matte(0.0, 0.0, 0.0)
    };
    world.spawn((at(0.0, 8.0, BEFORE).with_scale(sheet), Mesh::cube(), shines));
    let sprite = Sprite::default().with_color([0.1, 0.7, 0.2, 1.0]);
    world.spawn((sprite.with_pixels_per_unit(0.1), at(20.0, 8.0, BEFORE)));
    let text = TextInWorld::new("FAR")
        .with_look(TextLook::new(9.0))
        .shining(1.0);
    world.spawn((text, at(-16.0, -10.0, BEFORE)));
    let moves = world.spawn((
        at(12.0, -10.0, BEFORE).with_scale(sheet),
        Mesh::cube(),
        matte(0.9, 0.2, 0.1),
    ));
    Some((renderer, moves))
}

/// Saves a picture for review.
fn save(picture: &RgbaImage, name: &str) {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
    std::fs::create_dir_all(&folder).expect("a folder");
    picture
        .save(folder.join(format!("rnd179-{name}.png")))
        .expect("saved");
}

/// The picture of the scene after temporal smoothing has settled, and how many pixels still change.
fn settled(
    moved: Vec3,
    (name, config, water): &(&str, RenderConfig, bool),
) -> Option<(RgbaImage, usize)> {
    let is_smooth = config.smoothing == Smoothing::Temporal;
    let mut renderer = renderer(moved, config, *water)?;
    let frames = if is_smooth { SETTLED } else { 4 };
    let picture = renderer.render(frames).expect("a picture");
    save(&picture, &format!("{name}-{}", moved.length()));
    let changes = if is_smooth {
        restless(&mut renderer, 4)
    } else {
        0
    };
    Some((picture, changes))
}

/// Criteria 2 and 3. What is left without smoothing are single pixels at the hard edges of shadows.
#[test]
fn req_rnd_179_a_scene_looks_the_same_far_from_the_origin() {
    let pixels = (SIZE.0 * SIZE.1) as usize;
    for case in configs() {
        let (near, near_changes) = require_gpu!(settled(Vec3::ZERO, &case));
        let (name, config, _) = &case;
        let share = match config.smoothing {
            Smoothing::Temporal => 10_000,
            _ => 1_000,
        };
        for (place, times) in PLACES {
            let (far, changes) = require_gpu!(settled(FAR * times, &case));
            let (many, most) = apart(&near, &far);
            eprintln!("{name} {place}: {many} pixels differ, by {most} at most; {changes} change, {near_changes} at the origin");
            assert!(
                many <= pixels / share,
                "{name} {place}: {many} pixels differ"
            );
            assert!(
                changes * 100 <= near_changes * 105,
                "{name} {place}: {changes} pixels change from frame to frame, {near_changes} at the origin"
            );
        }
    }
}

/// The picture of [`close_before_a_wall`] while one body moves.
fn of_wall(moved: Vec3, name: &str, smoothing: Smoothing) -> Option<RgbaImage> {
    let (mut renderer, moves) = close_before_a_wall(moved, smoothing)?;
    renderer.run(SAMPLE_PLACES).expect("frames");
    for _ in 0..2 * SAMPLE_PLACES {
        let world = renderer.world_mut();
        let mut body = world
            .get_mut::<Transform>(moves)
            .expect("the body that moves");
        body.position.x += 0.0625;
        renderer.run(1).expect("a frame");
    }
    let picture = renderer.render(1).expect("a picture");
    save(&picture, &format!("wall-{name}-{}", moved.length()));
    Some(picture)
}

/// Criterion 4: what stands close before a thing is not hidden by it, in any pass.
#[test]
fn req_rnd_179_what_stands_close_before_a_wall_stays_before_it() {
    for (name, smoothing) in [
        ("once", Smoothing::None),
        ("over-time", Smoothing::Temporal),
    ] {
        let near = require_gpu!(of_wall(Vec3::ZERO, name, smoothing.clone()));
        for (place, times) in PLACES {
            let far = require_gpu!(of_wall(FAR * times, name, smoothing.clone()));
            let (many, most) = apart(&near, &far);
            eprintln!("wall {name} {place}: {many} pixels differ, by {most} at most");
            assert_eq!(many, 0, "{name} {place}: the most by {most}");
        }
    }
}

/// A flat face 75 m away on the coast of an island, 2.3 km from the origin, that the sun shines on.
/// Nothing stands before it. It is two triangles, so that no corner and no bent normal is at fault.
fn face_in_the_sun(shadows: bool) -> Option<RgbaImage> {
    let mut scene = SceneDocument::new("Face");
    let eye = Vec3::new(-487.553, 47.4, 2318.401);
    let camera = scene.spawn("Camera").position_vec(eye);
    let camera = camera.looking_at(eye + Vec3::new(-0.888_358, 0.0, -0.459_151));
    camera.camera_perspective(55.0).build();
    let light = Vec3::new(-0.469_846, -0.573_576, -0.671_01);
    let sun = DirectionalLight::new(light, Vec3::ONE).with_intensity(3.0);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun.with_shadows(shadows))
        .build();
    let faces = Vec3::new(0.841_987, 0.191_395, 0.504_407).normalize();
    let face = scene
        .spawn_plane()
        .position(-557.94, 31.35, 2281.11)
        .rotation(Quat::from_rotation_arc(Vec3::Y, faces));
    face.scale(300.0, 1.0, 300.0)
        .material(matte(0.3, 0.3, 0.3))
        .build();
    let mut config = RenderConfig::default();
    cast_shadows(&mut config);
    let new = || HeadlessRenderer::new(scene, config, SIZE.0, SIZE.1);
    let picture = gpu_driver::open(new)?.render(4).expect("a picture");
    save(&picture, &format!("face-{shadows}"));
    Some(picture)
}

/// Criterion 2, where it was seen on a cliff: a face that nothing shades has no dots and no stripes of
/// its own shade.
#[test]
fn req_rnd_179_a_flat_face_far_from_the_origin_does_not_shade_itself() {
    let open = require_gpu!(face_in_the_sun(false));
    let darkest = open.pixels().map(|pixel| pixel.0[1]).min();
    assert!(
        darkest > Some(40),
        "the sun shines on all of it: {darkest:?}"
    );
    let shaded = require_gpu!(face_in_the_sun(true));
    let (many, most) = apart(&open, &shaded);
    eprintln!("face: {many} pixels differ, by {most} at most");
    assert_eq!(many, 0, "the most by {most}");
}

/// Criterion 5: a sheet of level water as wide as the sea, seen from a cliff far from the origin. Its
/// two triangles are 120 km long, so that the last bits of a depth are centimetres of water.
#[test]
fn req_rnd_179_the_sea_is_drawn_whole_from_a_cliff() {
    let mut scene = SceneDocument::new("Sea");
    let eye = Vec3::new(1237.1, 31.86, 1986.55);
    let camera = scene.spawn("Camera").position_vec(eye);
    let camera = camera.looking_at(eye + Vec3::new(0.9994, -0.137, -0.0148));
    let lens = Camera {
        projection: Projection::Perspective {
            fov: 55.0_f32.to_radians(),
            near: 0.5,
            far: 70_000.0,
        },
        ..Camera::default()
    };
    camera.camera(lens).build();
    let sky = scene.spawn("Sky");
    sky.component("Skybox", &Skybox::procedural()).build();
    let sea = scene.spawn_plane().scale(120_000.0, 1.0, 120_000.0);
    sea.material(matte(0.3, 0.5, 0.6))
        .component("LevelWater", &LevelWater { ripples: 1.0 })
        .build();
    let config = RenderConfig {
        water_reflection: WaterReflection::of(QualityTier::High),
        ..RenderConfig::default()
    };
    let new = || HeadlessRenderer::new(scene, config, SIZE.0, SIZE.1);
    let mut renderer = require_gpu!(gpu_driver::open(new));
    let picture = renderer.render(4).expect("a picture");
    save(&picture, "sea");
    let dark = picture.pixels().filter(|pixel| pixel.0[2] < 8).count();
    eprintln!("sea: {dark} pixels are black");
    assert_eq!(dark, 0, "the water is not drawn there");
}
