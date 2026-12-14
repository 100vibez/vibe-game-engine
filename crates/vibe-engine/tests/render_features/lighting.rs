//! Light types, image-based lighting, sky and fog.

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::Skybox;
use vibe_engine::renderer::{
    AmbientLight, AutoExposure, DirectionalLight, Exposure, IndirectLight, PointLight,
    RenderConfig, SpotLight,
};
use vibe_engine::scene::SceneBuilderExt;

const EYE: Vec3 = Vec3::new(0.0, 8.0, 10.0);

fn config() -> RenderConfig {
    RenderConfig::default()
}

/// A floor with only a very weak light, to compare other lights against.
fn dark_scene() -> TestScene {
    let mut scene = TestScene::with_floor(EYE, Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.001));
    scene
}

#[test]
fn directional_light_brightens_surfaces_facing_it() {
    let dark = require_gpu!(dark_scene().shoot("directional_off", &config(), 1));
    let mut scene = TestScene::with_floor(EYE, Vec3::ZERO);
    scene.sun(sun_light());
    let lit = require_gpu!(scene.shoot("directional_on", &config(), 1));
    assert!(lit.luma(Vec3::ZERO) > dark.luma(Vec3::ZERO) + 0.1);
}

#[test]
fn four_directional_lights_add_up() {
    let colors = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::ONE];
    let mut previous = require_gpu!(dark_scene().shoot("directional_0", &config(), 1));
    for count in 1..=4 {
        let mut scene = dark_scene();
        for color in &colors[..count] {
            scene.sun(DirectionalLight::new(Vec3::NEG_Y, *color).with_intensity(0.5));
        }
        // The weak light in dark_scene takes one slot, so stop at the limit.
        if count == 4 {
            break;
        }
        let shot = require_gpu!(scene.shoot(&format!("directional_{count}"), &config(), 1));
        let gain = shot.color(Vec3::ZERO) - previous.color(Vec3::ZERO);
        assert!(
            gain.dot(colors[count - 1]) > 0.02,
            "light {count} adds nothing: {gain}"
        );
        previous = shot;
    }
}

#[test]
fn point_light_is_local_and_coloured() {
    let dark = require_gpu!(dark_scene().shoot("point_off", &config(), 1));
    let mut scene = dark_scene();
    let light = PointLight::new(Vec3::X, 5.0).with_intensity(10.0);
    scene
        .doc
        .spawn("Point")
        .position(-3.0, 1.5, 0.0)
        .component("PointLight", &light)
        .build();
    let lit = require_gpu!(scene.shoot("point_on", &config(), 1));

    let near = lit.color(Vec3::new(-3.0, 0.0, 0.0)) - dark.color(Vec3::new(-3.0, 0.0, 0.0));
    let far = lit.color(Vec3::new(6.0, 0.0, 0.0)) - dark.color(Vec3::new(6.0, 0.0, 0.0));
    assert!(
        near.x > 0.1 && near.x > near.y + 0.05,
        "no red light nearby: {near}"
    );
    assert!(
        far.abs().max_element() < 0.01,
        "light leaks past its range: {far}"
    );
}

#[test]
fn spot_light_only_lights_its_cone() {
    let dark = require_gpu!(dark_scene().shoot("spot_off", &config(), 1));
    let mut scene = dark_scene();
    let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.5).with_intensity(20.0);
    scene
        .doc
        .spawn("Spot")
        .position(0.0, 4.0, 0.0)
        .component("SpotLight", &light)
        .build();
    let lit = require_gpu!(scene.shoot("spot_on", &config(), 1));

    let outside = Vec3::new(6.5, 0.0, 0.0);
    assert!(
        lit.luma(Vec3::ZERO) > dark.luma(Vec3::ZERO) + 0.1,
        "no light inside the cone"
    );
    assert!(
        (lit.luma(outside) - dark.luma(outside)).abs() < 0.01,
        "light outside the cone"
    );
}

// REQ-RND-003, criteria 1 and 2
#[test]
fn spot_light_turns_with_its_entity_and_parent() {
    // The light shines down and to the right. A quarter turn around Y makes it
    // shine down and away from the camera.
    let direction = Vec3::new(1.0, -1.0, 0.0);
    let shoot = |name: &str, own: f32, parent: f32| {
        let mut scene = dark_scene();
        let parent = scene
            .doc
            .spawn("Parent")
            .position(0.0, 3.0, 0.0)
            .rotation_degrees(0.0, parent, 0.0)
            .build();
        let light = SpotLight::new(direction, Vec3::ONE, 12.0, 0.3).with_intensity(40.0);
        scene
            .doc
            .spawn("Spot")
            .parent(parent)
            .rotation_degrees(0.0, own, 0.0)
            .component("SpotLight", &light)
            .build();
        scene.shoot(name, &config(), 1)
    };
    let (right, away) = (Vec3::new(3.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -3.0));
    let straight = require_gpu!(shoot("spot_straight", 0.0, 0.0));
    assert!(straight.luma(right) > straight.luma(away) + 0.1);
    for (name, own, parent) in [
        ("spot_turned", 90.0, 0.0),
        ("spot_parent_turned", 0.0, 90.0),
    ] {
        let turned = require_gpu!(shoot(name, own, parent));
        let (right, away) = (turned.luma(right), turned.luma(away));
        assert!(away > right + 0.1, "{name}: right {right}, away {away}");
    }
}

#[test]
fn ambient_light_brightens_everything() {
    let dark = require_gpu!(dark_scene().shoot("ambient_off", &config(), 1));
    let mut scene = dark_scene();
    let ambient = AmbientLight {
        color: Vec3::ONE,
        intensity: 1.0,
    };
    scene
        .doc
        .spawn("Ambient")
        .component("AmbientLight", &ambient)
        .build();
    let lit = require_gpu!(scene.shoot("ambient_on", &config(), 1));
    assert!(lit.luma(Vec3::ZERO) > dark.luma(Vec3::ZERO) + 0.05);
}

#[test]
fn metal_reflects_the_sky() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 6.0), Vec3::ZERO);
    scene.sky().sphere(Vec3::ZERO, 3.0, mirror(Vec3::ONE));
    let shot = require_gpu!(scene.shoot("ibl_metal", &config(), 1));
    let up = shot.color(Vec3::new(0.0, 1.1, 0.9));
    let down = shot.color(Vec3::new(0.0, -1.1, 0.9));
    assert!(
        up.z > up.x + 0.05,
        "upper half does not show the blue sky: {up}"
    );
    assert!(
        (up - down).length() > 0.1,
        "reflection does not vary: {up} vs {down}"
    );
}

#[test]
fn white_surface_is_as_bright_as_the_sky_that_lights_it() {
    let mut scene = TestScene::new(Vec3::new(0.0, 3.0, 8.0), Vec3::new(0.0, 3.0, 0.0));
    scene.sun(sun_light().with_intensity(0.001));
    // A sky of the same light in every direction. The sky without a picture follows the
    // sun (REQ-RND-048) and is brighter around it, so it is not the same everywhere.
    let picture = write_uniform_sky("sky_uniform.hdr", 0.5);
    let sky = Skybox::from_picture(picture.as_str());
    scene.doc.spawn("Sky").component("Skybox", &sky).build();
    scene
        .doc
        .spawn_plane()
        .scale(60.0, 1.0, 60.0)
        .material(matte(1.0, 1.0, 1.0))
        .build();
    let shot = require_gpu!(scene.shoot("sky_energy", &config(), 1));
    let sky = luma(shot.color_at(WIDTH / 2, 10));
    let floor = shot.luma(Vec3::ZERO);
    let ratio = floor / sky;
    assert!((0.75..1.25).contains(&ratio), "floor {floor} vs sky {sky}");
}

/// A sky picture with the light `value` in every direction.
fn write_uniform_sky(name: &str, value: f32) -> String {
    let picture = image::Rgb32FImage::from_pixel(256, 128, image::Rgb([value; 3]));
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    picture.save(&path).expect("save the sky");
    path.to_string_lossy().into_owned()
}

// REQ-RND-024
#[test]
fn each_of_a_thousand_lamps_lights_its_place() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 20.0, 12.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.001));
    let dark = require_gpu!(scene.shoot("lamps_off", &config(), 1));
    let places: Vec<Vec3> = (0..1024)
        .map(|i| Vec3::new((i % 32) as f32 - 15.5, 0.0, (i / 32) as f32 - 15.5) * 0.5)
        .collect();
    for (i, place) in places.iter().enumerate() {
        // Every second one is a spot light that shines down.
        let above = scene.doc.spawn("Lamp").position_vec(*place + Vec3::Y * 0.3);
        let _ = if i % 2 == 0 {
            let lamp = PointLight::new(Vec3::ONE, 0.5).with_intensity(1.0);
            above.component("PointLight", &lamp).build()
        } else {
            let lamp = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 0.5, 0.6).with_intensity(1.0);
            above.component("SpotLight", &lamp).build()
        };
    }
    let lit = scene.shoot("lamps_1024", &config(), 1);
    let lit = lit.expect("there is a GPU");
    for place in places {
        let gain = lit.luma(place) - dark.luma(place);
        assert!(gain > 0.05, "the lamp at {place} adds only {gain}");
    }
}

// REQ-RND-022, REQ-RND-048
#[test]
fn sky_intensity_changes_the_background_and_its_light() {
    let shoot = |name: &str, intensity: f32| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 1.0, 8.0), Vec3::ZERO);
        // A sunny day, and a cube above the floor that keeps the sun from the middle of the
        // picture, out of view: there the floor has the light of the sky only.
        scene.exposed(15.0);
        let towards = Vec3::new(0.5, 1.0, 0.3).normalize();
        let sun = DirectionalLight::new(-towards, Vec3::ONE)
            .with_intensity(100_000.0)
            .with_shadows(true);
        scene.sun(sun);
        scene.cube(towards * 9.0, Vec3::splat(4.0), matte(0.5, 0.5, 0.5));
        let sky = Skybox::procedural().with_intensity(intensity);
        scene.doc.spawn("Sky").component("Skybox", &sky).build();
        let mut config = config();
        cast_shadows(&mut config);
        scene.shoot(name, &config, 1)
    };
    let dim = require_gpu!(shoot("sky_dim", 0.2));
    let bright = require_gpu!(shoot("sky_bright", 1.0));
    let floor = (dim.luma(Vec3::ZERO), bright.luma(Vec3::ZERO));
    let (dim, bright) = (dim.color_at(WIDTH / 2, 10), bright.color_at(WIDTH / 2, 10));
    assert!(bright.z > bright.x, "sky is not blue: {bright}");
    assert!(
        luma(bright) > luma(dim) + 0.1,
        "intensity has no effect: {dim} vs {bright}"
    );
    assert!(floor.1 > floor.0 + 0.1, "the floor stays {floor:?}");
}

/// A dark sky with a coloured quarter around each direction: -Z red, +X green, +Z blue, and
/// -X yellow.
pub(crate) fn write_sky(name: &str) -> String {
    let colors = [
        [0.0, 0.0, 2.0],
        [2.0, 2.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
    ];
    let picture = image::Rgb32FImage::from_fn(256, 128, |x, _| {
        // The middle of the first quarter is at the left and right edge of the picture.
        image::Rgb(colors[((x + 32) / 64 % 4) as usize])
    });
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    picture.save(&path).expect("save the sky");
    path.to_string_lossy().into_owned()
}

/// Names the strongest parts of a colour.
fn name_of(color: Vec3) -> &'static str {
    let strong = color.max_element() * 0.9;
    match (color.x > strong, color.y > strong, color.z > strong) {
        (true, false, false) => "red",
        (false, true, false) => "green",
        (false, false, true) => "blue",
        (true, true, false) => "yellow",
        _ => "mixed",
    }
}

// REQ-RND-022
#[test]
fn a_picture_is_the_sky_and_lights_the_scene() {
    let path = write_sky("sky_colours.hdr");
    // Looking at a direction: the colour behind, and on a white wall that faces the camera.
    let look = |target: Vec3, rotation: f32| {
        let mut scene = TestScene::new(Vec3::ZERO, target);
        scene.sun(sun_light().with_intensity(0.001));
        let sky = Skybox::from_picture(path.as_str())
            .with_rotation(rotation)
            .with_intensity(0.2);
        scene.doc.spawn("Sky").component("Skybox", &sky).build();
        let right = target.cross(Vec3::Y);
        scene.cube(
            target * 8.0 + right * 2.0,
            Vec3::splat(2.0),
            matte(1.0, 1.0, 1.0),
        );
        let name = format!("sky_picture_{target}_{rotation}");
        let shot = scene.shoot(&name, &config(), 1)?;
        let wall = shot.color(target * 7.0 + right * 2.0);
        let behind = shot.color_at(WIDTH / 2 - 20, HEIGHT / 2);
        Some((name_of(behind), name_of(wall)))
    };
    assert_eq!(require_gpu!(look(Vec3::NEG_Z, 0.0)), ("red", "blue"));
    assert_eq!(look(Vec3::X, 0.0), Some(("green", "yellow")));
    assert_eq!(look(Vec3::Z, 0.0), Some(("blue", "red")));
    assert_eq!(look(Vec3::NEG_X, 0.0), Some(("yellow", "green")));
    // Turned to the left, what was on the right is in front.
    assert_eq!(look(Vec3::NEG_Z, 90.0), Some(("green", "yellow")));
}

// REQ-RND-022
#[test]
fn a_sky_that_cannot_be_loaded_is_replaced_by_the_built_in_one() {
    let shoot = |sky: &Skybox| {
        let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
        scene.doc.spawn("Sky").component("Skybox", sky).build();
        scene.shoot("sky_missing", &config(), 1)
    };
    let built_in = require_gpu!(shoot(&Skybox::procedural()));
    let missing = require_gpu!(shoot(&Skybox::from_picture("no/such/sky.hdr")));
    assert_eq!(built_in.difference(&missing), 0.0);
}

// REQ-RND-022
#[test]
fn a_small_sun_in_a_picture_lights_evenly() {
    // One pixel that gives as much light as a sky of 1.
    let mut picture = image::Rgb32FImage::new(256, 128);
    picture.put_pixel(128, 32, image::Rgb([14_800.0; 3]));
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sky_sun.hdr");
    picture.save(&path).expect("save the sky");
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.001));
    let sky = Skybox::from_picture(path.to_string_lossy()).with_intensity(0.1);
    scene.doc.spawn("Sky").component("Skybox", &sky).build();
    scene.sphere(Vec3::new(0.0, 1.0, 0.0), 2.0, matte(0.8, 0.8, 0.8));
    let shot = require_gpu!(scene.shoot("sky_sun", &config(), 1));
    let places = [-2.0, -1.5, 1.5, 2.0].map(|x| shot.luma(Vec3::new(x, 0.0, 1.0)));
    let (low, high) = places
        .iter()
        .fold((f32::MAX, 0.0_f32), |(l, h), p| (l.min(*p), h.max(*p)));
    let in_range = low > 0.1 && high < 0.8;
    assert!(in_range, "the sun gives the wrong light: {places:?}");
    assert!(high - low < 0.02, "the floor has spots: {places:?}");
}

#[test]
fn fog_hides_distant_objects() {
    let shoot = |name: &str, mode: Option<FogMode>| {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 8.0), Vec3::ZERO);
        scene.sun(sun_light());
        scene.cube(
            Vec3::new(0.0, 0.0, -20.0),
            Vec3::splat(6.0),
            matte(0.0, 0.0, 0.0),
        );
        if let Some(mode) = mode {
            let fog = FogSettings {
                enabled: true,
                mode,
                color: [1.0, 0.0, 0.0],
                density: 0.1,
                start: 5.0,
                end: 30.0,
                ..Default::default()
            };
            scene
                .doc
                .spawn("Fog")
                .component("FogSettings", &fog)
                .build();
        }
        scene.shoot(name, &config(), 1)
    };
    let clear = require_gpu!(shoot("fog_off", None));
    let modes = [
        FogMode::Linear,
        FogMode::Exponential,
        FogMode::ExponentialSquared,
    ];
    for mode in modes {
        let foggy = require_gpu!(shoot(&format!("fog_{mode:?}"), Some(mode)));
        let far = Vec3::new(0.0, 1.0, -17.0);
        let near = Vec3::new(0.0, 0.0, 5.0);
        let far_change = foggy.color(far).x - clear.color(far).x;
        let near_change = foggy.color(near).x - clear.color(near).x;
        assert!(
            far_change > 0.2,
            "{mode:?} fog is missing far away: {far_change}"
        );
        assert!(
            far_change > near_change + 0.1,
            "{mode:?} fog ignores distance"
        );
    }
}

// REQ-RND-022
#[test]
fn the_brightest_sun_that_a_picture_can_have_does_not_spoil_the_light() {
    let mut picture = image::Rgb32FImage::from_pixel(256, 128, image::Rgb([0.2; 3]));
    picture.put_pixel(128, 32, image::Rgb([200_000.0; 3]));
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sky_extreme.hdr");
    picture.save(&path).expect("save the sky");
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.001));
    let sky = Skybox::from_picture(path.to_string_lossy()).with_intensity(2.0);
    scene.doc.spawn("Sky").component("Skybox", &sky).build();
    let mut config = config();
    config.indirect_light = IndirectLight::Probes;
    config.exposure = Exposure::Adapting(AutoExposure::default());
    let mut renderer = require_gpu!(scene.renderer(&config));
    let light = renderer.render_hdr(8).expect("frames should render");
    let broken = light.pixels().flat_map(|p| p.0).filter(|v| !v.is_finite());
    assert_eq!(broken.count(), 0, "values that are no numbers");
}
