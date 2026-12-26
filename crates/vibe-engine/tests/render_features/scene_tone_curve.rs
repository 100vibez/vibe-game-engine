//! The tone curve that a scene chooses in place of that of its project (REQ-RND-119,
//! ADR-0197).

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DebugVisualization, DirectionalLight, Dithering, RenderConfig, SceneGrade, SceneToneCurve,
    Smoothing, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

/// Warm lights: a street lamp, an orange lamp and fire.
const WARM: [(&str, Vec3); 3] = [
    ("street lamp", Vec3::new(0.88, 0.41, 0.128)),
    ("orange lamp", Vec3::new(1.0, 0.37, 0.08)),
    ("fire", Vec3::new(1.0, 0.25, 0.02)),
];
const CURVES: [(SceneToneCurve, Tonemapping); 5] = [
    (SceneToneCurve::None, Tonemapping::None),
    (SceneToneCurve::Reinhard, Tonemapping::Reinhard),
    (SceneToneCurve::ACES, Tonemapping::ACES),
    (SceneToneCurve::Filmic, Tonemapping::Filmic),
    (SceneToneCurve::AgX, Tonemapping::AgX),
];

/// A project with the curve `curve`, whose picture is the light under that curve, `stops`
/// brighter. The subject of these tests is an exact colour, so the picture has no noise.
fn project(curve: Tonemapping, stops: f32) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = curve;
    config.smoothing = Smoothing::None;
    config.output.exposure = stops;
    config.output.dithering = Dithering::Off;
    config
}

fn choosing(curve: SceneToneCurve) -> SceneGrade {
    SceneGrade {
        tone_curve: curve,
        ..SceneGrade::default()
    }
}

/// A wall of `light` that fills the picture, in a scene with `grade` if there is one.
fn wall(light: Vec3, grade: Option<SceneGrade>) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let size = Vec3::new(30.0, 30.0, 0.2);
    scene.cube(Vec3::ZERO, size, glowing(light, 1.0));
    if let Some(grade) = grade {
        let place = scene.doc.spawn("Environment");
        place.component("SceneGrade", &grade).build();
    }
    scene
}

/// The steps of 255 that the display gets in the middle of the picture of a wall of `light`,
/// in a scene that chooses `curve` in a project of ACES.
fn stored(light: Vec3, curve: SceneToneCurve, stops: f32) -> Option<[f32; 3]> {
    let scene = wall(light, Some(choosing(curve)));
    let shot = scene.shoot("tone_curve_wall", &project(Tonemapping::ACES, stops), 1)?;
    let [r, g, b, _] = shot.image.get_pixel(WIDTH / 2, HEIGHT / 2).0;
    Some([r, g, b].map(f32::from))
}

/// The light that the display shows there.
fn shown(light: Vec3, curve: SceneToneCurve, stops: f32) -> Option<Vec3> {
    let linear = |step: f32| {
        let v = step / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(Vec3::from(stored(light, curve, stops)?.map(linear)))
}

/// The hue of linear light in degrees, as Oklab has it.
fn hue(light: Vec3) -> f32 {
    let l = 0.412_221_46 * light.x + 0.536_332_55 * light.y + 0.051_445_995 * light.z;
    let m = 0.211_903_5 * light.x + 0.680_699_5 * light.y + 0.107_396_96 * light.z;
    let s = 0.088_302_46 * light.x + 0.281_718_85 * light.y + 0.629_978_7 * light.z;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    b.atan2(a).to_degrees()
}

/// How far the hue of `light` has turned in the picture under `curve`, `stops` brighter.
fn turn(light: Vec3, curve: SceneToneCurve, stops: f32) -> Option<f32> {
    Some(hue(shown(light, curve, stops)?) - hue(light))
}

// REQ-RND-119, criteria 1 and 2
#[test]
fn req_rnd_119_a_scene_that_names_a_curve_has_the_picture_of_a_project_with_it() {
    let light = Vec3::new(0.9, 0.5, 0.2);
    let picture = |grade: Option<SceneGrade>, curve: Tonemapping| {
        wall(light, grade).shoot("tone_curve_same", &project(curve, 1.0), 1)
    };
    let before = require_gpu!(picture(None, Tonemapping::ACES));
    let neutral = picture(Some(SceneGrade::default()), Tonemapping::ACES).expect("GPU");
    assert!(before.image == neutral.image, "a grade that names no curve");
    let as_project = Some(choosing(SceneToneCurve::AsProject));
    let as_project = picture(as_project, Tonemapping::ACES).expect("GPU");
    assert!(before.image == as_project.image, "as the project");
    for (of_scene, of_project) in CURVES {
        let chosen = picture(Some(choosing(of_scene)), Tonemapping::ACES).expect("GPU");
        let project = picture(None, of_project).expect("GPU");
        assert!(chosen.image == project.image, "{of_scene:?}");
        // And whatever the project has.
        let other = picture(Some(choosing(of_scene)), Tonemapping::Reinhard).expect("GPU");
        assert!(
            other.image == project.image,
            "{of_scene:?} in another project"
        );
    }
    let aces = picture(None, Tonemapping::ACES).expect("GPU");
    let agx = picture(None, Tonemapping::AgX).expect("GPU");
    assert!(aces.image != agx.image, "the curves differ on this wall");
}

// REQ-RND-119, criterion 3: with AgX, warm light turns towards yellow by less than half of
// what the curve of a new project turns it, from its own brightness to eight times that.
#[test]
fn req_rnd_119_bright_warm_light_keeps_its_hue_with_agx() {
    require_gpu!(shown(WARM[0].1, SceneToneCurve::AgX, 0.0));
    for (name, light) in WARM {
        for stops in [0.0, 1.0, 2.0, 3.0] {
            let kept = turn(light, SceneToneCurve::AgX, stops).expect("GPU");
            let default = turn(light, SceneToneCurve::ACES, stops).expect("GPU");
            println!("{name}, {stops} stops: AgX {kept:+.1}, ACES {default:+.1} degrees");
            let most = if stops <= 2.0 { 15.0 } else { 20.0 };
            assert!(kept.abs() < most, "{name} at {stops} stops: {kept}");
            assert!(default.abs() > 20.0, "{name} at {stops} stops: {default}");
            assert!(kept.abs() < default.abs() / 2.0, "{name} at {stops} stops");
        }
    }
}

// REQ-RND-119, criterion 3: a lamp that grows from dark to eight times its light gets
// brighter all the way, without a step, and grey stays grey.
#[test]
fn req_rnd_119_a_lamp_that_grows_brighter_has_no_step_with_agx() {
    let lamp = WARM[1].1;
    require_gpu!(stored(lamp, SceneToneCurve::AgX, 0.0));
    let stops = |step: u8| -6.0 + f32::from(step) * 0.25;
    let steps: Vec<[f32; 3]> = (0..=36)
        .map(|step| stored(lamp, SceneToneCurve::AgX, stops(step)).expect("GPU"))
        .collect();
    let mut largest = 0.0_f32;
    for (before, after) in steps.iter().zip(&steps[1..]) {
        for colour in 0..3 {
            let grown = after[colour] - before[colour];
            assert!(grown >= 0.0, "falls: {before:?} {after:?}");
            largest = largest.max(grown);
        }
    }
    println!("the largest step of a quarter stop: {largest} of 255");
    assert!(largest <= 12.0, "{largest}");
    for stops in [-3.0, 0.0, 3.0] {
        let grey = stored(Vec3::splat(0.4), SceneToneCurve::AgX, stops).expect("GPU");
        let spread = grey.iter().fold(0.0_f32, |most, part| most.max(*part))
            - grey.iter().fold(255.0_f32, |least, part| least.min(*part));
        assert!(spread <= 1.0, "grey at {stops} stops: {grey:?}");
    }
}

// REQ-RND-119, criterion 6
#[test]
fn req_rnd_119_a_debug_view_keeps_the_curve_of_the_project() {
    let light = Vec3::new(0.9, 0.5, 0.2);
    let view = |grade: Option<SceneGrade>| {
        let mut config = project(Tonemapping::ACES, 0.0);
        config.debug.mode = Some(DebugVisualization::Unlit);
        wall(light, grade).shoot("tone_curve_debug", &config, 1)
    };
    let plain = require_gpu!(view(None));
    let chosen = view(Some(choosing(SceneToneCurve::AgX))).expect("GPU");
    assert!(plain.image == chosen.image);
}

// REQ-RND-119, criterion 4
#[test]
fn req_rnd_119_a_change_while_the_game_runs_is_in_the_next_frame() {
    let light = Vec3::new(0.9, 0.5, 0.2);
    let config = project(Tonemapping::ACES, 1.0);
    let scene = wall(light, None);
    let mut renderer = require_gpu!(scene.renderer(&config));
    let before = scene.shoot_with(&mut renderer, "tone_curve_live_before", 2);
    let world = renderer.world_mut();
    world.insert_resource(choosing(SceneToneCurve::AgX));
    let with = scene.shoot_with(&mut renderer, "tone_curve_live_with", 1);
    assert_eq!(renderer.frame_counts().pipelines, 0, "no new pipeline");
    assert!(with.image != before.image, "the next frame has the curve");
    let agx = project(Tonemapping::AgX, 1.0);
    let agx = scene.shoot("tone_curve_live_agx", &agx, 2).expect("a GPU");
    assert!(with.image == agx.image, "that of a project with AgX");
    renderer.world_mut().remove_resource::<SceneGrade>();
    let back = scene.shoot_with(&mut renderer, "tone_curve_live_back", 1);
    assert!(back.image == before.image, "and back");
}
