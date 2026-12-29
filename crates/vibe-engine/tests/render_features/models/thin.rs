//! REQ-RND-154: light that passes through thin surfaces. Read as linear light before the
//! display curve, at unit exposure, from two squares of a model that each test writes.
use super::{write_gltf, write_image};
use crate::common::*;
use serde_json::{json, Value};
use vibe_engine::math::Vec3;
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, LightThrough, PointLight, QualityTier, RenderConfig,
    SkyOpenness, Surface,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const EXTENSION: &str = "KHR_materials_diffuse_transmission";
/// The share of the light that the thin sheet of most tests passes, by colour.
const SHARE: Vec3 = Vec3::new(0.1, 0.4, 0.2);
/// What enters a smooth surface that is not a metal, seen from straight ahead.
const ENTERED: f32 = 0.96;

/// A smooth grey sheet with two sides.
fn sheet(grey: f32) -> Value {
    json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":0,
            "baseColorFactor":[grey,grey,grey,1]},
        "doubleSided":true
    })
}

/// The same sheet, thin: it passes `factor` of the light with `colour`.
fn thin(grey: f32, factor: f32, colour: [f32; 3]) -> Value {
    let mut sheet = sheet(grey);
    sheet["extensions"][EXTENSION] = json!({
        "diffuseTransmissionFactor":factor,"diffuseTransmissionColorFactor":colour
    });
    sheet
}

/// The sheet of [`SHARE`]: a factor of 0.4 and a colour.
fn leaf() -> Value {
    thin(0.5, 0.4, [0.25, 1.0, 0.5])
}

fn file(left: &Value, right: &Value) -> Value {
    json!({"extensionsUsed":[EXTENSION],"materials":[left,right]})
}

/// The two squares seen from in front, with no light but what a test adds.
fn scene(model: &str) -> TestScene {
    let mut scene = TestScene {
        doc: SceneDocument::new("thin sheets"),
        eye: Vec3::Z * 5.0,
        target: Vec3::ZERO,
    };
    let camera = scene.doc.spawn("Camera").position_vec(scene.eye);
    camera
        .looking_at(Vec3::ZERO)
        .camera_orthographic(4.)
        .build();
    scene.exposed(-1.2_f32.log2());
    scene.doc.spawn("sheets").mesh_asset(model).build();
    scene
}

/// A sun whose light arrives at `cosine` to the squares: from in front, or from behind for a
/// negative one. A surface that faces it gets an irradiance of pi. It casts shadows where the
/// frame has them.
fn sun(scene: &mut TestScene, cosine: f32) {
    let across = (1.0 - cosine * cosine).sqrt();
    let direction = Vec3::new(0.0, -across, -cosine);
    let light = DirectionalLight::new(direction, Vec3::ONE);
    scene.sun(
        light
            .with_intensity(std::f32::consts::PI)
            .with_shadows(true),
    );
}

/// A scene without a sun gets one of the engine: this one gives no light.
fn no_sun(scene: &mut TestScene) {
    scene.sun(sun_light().with_intensity(0.));
}

/// A configuration without light from the sky.
fn dark(surface: Surface, through: LightThrough) -> RenderConfig {
    let mut config = RenderConfig {
        surface,
        light_through: through,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.);
    config
}

/// The scene as it is lit, before the display curve.
fn drawn(scene: &TestScene, config: &RenderConfig) -> Option<image::Rgba32FImage> {
    let mut renderer = scene.renderer_with(config, TextureCompression::Off)?;
    let none = AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.,
    };
    renderer.world_mut().insert_resource(none);
    Some(renderer.render_hdr(2).expect("HDR picture"))
}

/// The light at the place (x, y) of the left and of the right square.
fn light_at(scene: &TestScene, config: &RenderConfig, (x, y): (f32, f32)) -> Option<[Vec3; 2]> {
    let hdr = drawn(scene, config)?;
    let per_unit = HEIGHT as f32 / 4.0;
    let row = (HEIGHT as f32 * 0.5 - y * per_unit) as u32;
    Some([-1., 1.].map(|side| {
        let column = (WIDTH as f32 * 0.5 + (side + x) * per_unit) as u32;
        Vec3::from_slice(&hdr.get_pixel(column, row).0)
    }))
}

fn light(scene: &TestScene, config: &RenderConfig) -> Option<[Vec3; 2]> {
    light_at(scene, config, (0.0, 0.0))
}

/// Within 3 % of the expected light, or within a thousandth for a dark one.
fn near(actual: Vec3, expected: Vec3, what: &str) {
    let allowed = (expected.max_element() * 0.03).max(0.001);
    assert!(
        actual.abs_diff_eq(expected, allowed),
        "{what}: {actual}, expected {expected}"
    );
}

// REQ-RND-154, criterion 4
#[test]
fn req_rnd_154_a_sheet_passes_its_share_of_the_light_behind_it() {
    let model = write_gltf("thin_sun", file(&leaf(), &sheet(0.5)));
    for surface in [Surface::Deferred, Surface::Forward] {
        for through in [LightThrough::Directional, LightThrough::All] {
            let config = dark(surface, through);
            let what = format!("{surface:?}, {through:?}");
            // From in front, at 60 degrees: the thin sheet reflects less by what it passes,
            // which is its largest channel.
            let mut front = scene(&model);
            sun(&mut front, 0.5);
            let [left, right] = require_gpu!(light(&front, &config));
            near(right, Vec3::splat(0.5 * ENTERED * 0.5), &what);
            near(left, right * (1.0 - SHARE.max_element()), &what);
            // From behind: the share, with the cosine on the far side.
            for cosine in [1.0, 0.5] {
                let mut behind = scene(&model);
                sun(&mut behind, -cosine);
                let [left, right] = require_gpu!(light(&behind, &config));
                near(left, SHARE * ENTERED * cosine, &what);
                near(right, Vec3::ZERO, &what);
            }
        }
    }
}

// REQ-RND-154, criterion 5
#[test]
fn req_rnd_154_a_sheet_in_the_shadow_of_a_wall_passes_no_sunlight() {
    let model = write_gltf("thin_shadow", file(&leaf(), &leaf()));
    // The camera of the other tests of shadows, which looks at the squares from in front.
    let view = || {
        let mut view = TestScene::new(Vec3::Z * 6.0, Vec3::ZERO);
        view.exposed(-1.2_f32.log2());
        sun(&mut view, -1.0);
        view.doc.spawn("sheets").mesh_asset(model.as_str()).build();
        view
    };
    let light = |view: &TestScene, config: &RenderConfig| {
        let hdr = drawn(view, config)?;
        Some([-1., 1.].map(|x| {
            let (column, row) = view.pixel(Vec3::X * x, WIDTH, HEIGHT);
            Vec3::from_slice(&hdr.get_pixel(column, row).0)
        }))
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        let mut config = dark(surface, LightThrough::All);
        cast_shadows(&mut config);
        // The sheet is in its own shadow map, and is lit through all the same.
        let [left, _] = require_gpu!(light(&view(), &config));
        near(left, SHARE * ENTERED, &format!("{surface:?}, open"));
        // A wall behind the left square, between it and the sun.
        let mut walled = view();
        let wall = Vec3::new(-1.0, 0.0, -2.0);
        walled.cube(wall, Vec3::new(1.9, 3.0, 0.2), matte(0.5, 0.5, 0.5));
        let [left, right] = require_gpu!(light(&walled, &config));
        near(left, Vec3::ZERO, &format!("{surface:?}, behind the wall"));
        let what = format!("{surface:?}, beside the wall");
        near(right, SHARE * ENTERED, &what);
    }
}

/// A lamp on the axis of the left square, in front of it or behind it, which casts shadows
/// where the frame has them.
fn lamp(scene: &mut TestScene, z: f32) {
    let lamp = scene.doc.spawn("Lamp").position(-1.0, 0.0, z);
    let point = PointLight::new(Vec3::ONE, 20.0).with_intensity(40.0);
    let point = point.with_shadows(true);
    lamp.component("PointLight", &point).build();
}

// REQ-RND-154, criteria 6 and 7
#[test]
fn req_rnd_154_a_lamp_behind_a_sheet_lights_it_where_all_light_passes() {
    let model = write_gltf("thin_lamp", file(&leaf(), &leaf()));
    // Beside the middle, where the smooth sheet does not mirror the lamp.
    let place = (-0.5, 0.5);
    for surface in [Surface::Deferred, Surface::Forward] {
        for shadows in [false, true] {
            let mut config = dark(surface, LightThrough::All);
            if shadows {
                cast_shadows(&mut config);
            }
            let what = format!("{surface:?}, shadows {shadows}");
            let mut front = scene(&model);
            no_sun(&mut front);
            lamp(&mut front, 3.0);
            let [reflected, _] = require_gpu!(light_at(&front, &config, place));
            assert!(reflected.x > 0.05, "{what}: the lamp lights the sheet");
            // The same lamp behind: the share in place of what the sheet reflects.
            let mut behind = scene(&model);
            no_sun(&mut behind);
            lamp(&mut behind, -3.0);
            let [passed, _] = require_gpu!(light_at(&behind, &config, place));
            let kept = 0.5 * (1.0 - SHARE.max_element());
            near(passed, SHARE * (reflected.x / kept), &what);

            if shadows {
                // A wall between the lamp and the sheet takes the light away.
                let mut walled = scene(&model);
                no_sun(&mut walled);
                lamp(&mut walled, -3.0);
                let wall = Vec3::new(-1.0, 0.0, -1.5);
                walled.cube(wall, Vec3::new(1.9, 1.9, 0.2), matte(0.5, 0.5, 0.5));
                let [passed, _] = require_gpu!(light_at(&walled, &config, place));
                near(passed, Vec3::ZERO, &format!("{what}, behind a wall"));
            }

            config.light_through = LightThrough::Directional;
            let [passed, _] = require_gpu!(light_at(&behind, &config, place));
            near(
                passed,
                Vec3::ZERO,
                &format!("{what}, directional lights alone"),
            );
        }
    }
}

// REQ-RND-154, criteria 6 and 7
#[test]
fn req_rnd_154_under_an_even_sky_a_white_sheet_is_as_bright_thin_as_not() {
    // What a white sheet passes from the far side is what it does not reflect on the near
    // side, so under an even sky no light is won or lost.
    let white = thin(1.0, 0.4, [1.0; 3]);
    let model = write_gltf("thin_sky", file(&white, &sheet(1.0)));
    for surface in [Surface::Deferred, Surface::Forward] {
        let mut config = dark(surface, LightThrough::All);
        config.debug.uniform_sky = Some(1.0);
        let mut view = scene(&model);
        no_sun(&mut view);
        let [left, right] = require_gpu!(light(&view, &config));
        assert!(right.x > 0.5, "{surface:?}: the sky lights the sheet");
        near(left, right, &format!("{surface:?}, all light"));

        // Without the light of the surroundings the thin sheet has lost its share.
        config.light_through = LightThrough::Directional;
        let [left, right] = require_gpu!(light(&view, &config));
        assert!(
            left.x < 0.75 * right.x,
            "{surface:?}: {left} beside {right}"
        );
    }
}

// REQ-RND-154, criterion 6, with the cells of REQ-RND-156
#[test]
fn req_rnd_156_a_thin_sheet_passes_the_light_of_the_sky_that_its_far_side_sees() {
    let white = thin(1.0, 0.4, [1.0; 3]);
    let model = write_gltf("thin_open_sky", file(&white, &sheet(1.0)));
    let lit = |view: &TestScene, config: &RenderConfig| {
        let mut renderer = view.renderer_with(config, TextureCompression::Off)?;
        let none = AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.,
        };
        renderer.world_mut().insert_resource(none);
        crate::open_sky::wait_for_cells(&mut renderer);
        let hdr = renderer.render_hdr(2).expect("HDR picture");
        let column = |side: f32| (WIDTH as f32 * 0.5 + side * HEIGHT as f32 / 4.0) as u32;
        Some([-1., 1.].map(|side| hdr.get_pixel(column(side), HEIGHT / 2).0[1]))
    };
    for surface in [Surface::Deferred, Surface::Forward] {
        for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
            let what = format!("{surface:?}, {tier:?}");
            let mut config = dark(surface, LightThrough::All);
            config.debug.uniform_sky = Some(1.0);
            config.sky_openness = SkyOpenness::Cells(tier);
            // Both sides see the sky: no light is won or lost, as without the cells.
            let mut free = scene(&model);
            no_sun(&mut free);
            let [left, right] = require_gpu!(lit(&free, &config));
            println!("{what}: free {left:.3} beside {right:.3}");
            assert!(right > 0.5, "{what}: the sky lights the sheet");
            assert!(
                (left - right).abs() < 0.03 * right,
                "{what}: {left}, {right}"
            );
            // A wall close behind takes the sky from the far side alone.
            let mut walled = scene(&model);
            no_sun(&mut walled);
            let (wall, size) = (Vec3::NEG_Z * 2.4, Vec3::new(16.0, 16.0, 4.0));
            walled.cube(wall, size, matte(0.5, 0.5, 0.5));
            let [left, right] = require_gpu!(lit(&walled, &config));
            println!("{what}: before a wall {left:.3} beside {right:.3}");
            assert!(left < 0.75 * right, "{what}: {left}, {right}");
        }
    }
}

// REQ-RND-154, criterion 7
#[test]
fn req_rnd_154_without_the_level_a_thin_sheet_is_drawn_like_any_other() {
    let model = write_gltf("thin_off", file(&leaf(), &sheet(0.5)));
    for surface in [Surface::Deferred, Surface::Forward] {
        let mut config = dark(surface, LightThrough::None);
        config.debug.uniform_sky = Some(0.5);
        for cosine in [0.5, -0.5] {
            let mut view = scene(&model);
            sun(&mut view, cosine);
            let [left, right] = require_gpu!(light(&view, &config));
            assert_eq!(left, right, "{surface:?}, sun at {cosine}");
        }
    }
    // A sheet that is not thin is the same beside a thin one, whatever the level.
    for surface in [Surface::Deferred, Surface::Forward] {
        let plain = |through: LightThrough, cosine: f32| {
            let mut config = dark(surface, through);
            config.debug.uniform_sky = Some(0.5);
            let mut view = scene(&model);
            sun(&mut view, cosine);
            lamp(&mut view, 3.0 * cosine.signum());
            Some(light(&view, &config)?[1])
        };
        for cosine in [0.5, -0.5] {
            let none = require_gpu!(plain(LightThrough::None, cosine));
            for through in [LightThrough::Directional, LightThrough::All] {
                let beside = require_gpu!(plain(through, cosine));
                assert_eq!(beside, none, "{surface:?}, {through:?}, sun at {cosine}");
            }
        }
    }
    // The default of a frame is all light.
    assert_eq!(RenderConfig::default().light_through, LightThrough::All);
}

// REQ-RND-154, criteria 1 and 4
#[test]
fn req_rnd_154_the_picture_of_a_sheet_gives_the_colour_and_the_share() {
    // Half of the light in red as a file stores it is 0.2158 of it; the alpha is linear.
    let texel = [128, 255, 0, 128];
    let image = write_image("thin_picture", texel, texel);
    let colour = Vec3::new(0.2158, 1.0, 0.0);
    let both = {
        let mut sheet = thin(0.5, 0.8, [1.0; 3]);
        sheet["extensions"][EXTENSION]["diffuseTransmissionColorTexture"] = json!({"index":0});
        sheet["extensions"][EXTENSION]["diffuseTransmissionTexture"] = json!({"index":0});
        sheet
    };
    let mut only_colour = both.clone();
    let extension = only_colour["extensions"][EXTENSION].as_object_mut();
    extension
        .expect("an object")
        .remove("diffuseTransmissionTexture");
    let mut content = file(&both, &only_colour);
    content["textures"] = json!([{"source":0}]);
    content["images"] = json!([{"uri":image}]);
    let model = write_gltf("thin_picture", content);
    for surface in [Surface::Deferred, Surface::Forward] {
        let mut view = scene(&model);
        sun(&mut view, -1.0);
        let config = dark(surface, LightThrough::All);
        let [left, right] = require_gpu!(light(&view, &config));
        near(
            right,
            colour * 0.8 * ENTERED,
            &format!("{surface:?}, colour"),
        );
        let share = 128.0 / 255.0;
        near(
            left,
            colour * 0.8 * share * ENTERED,
            &format!("{surface:?}, both"),
        );
    }
}
