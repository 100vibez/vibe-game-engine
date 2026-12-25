//! The colour grading that a scene sets (REQ-RND-098, ADR-0178).

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DirectionalLight, LocalExposure, LocalExposureSettings, RenderConfig, SceneGrade, Smoothing,
    Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

/// Brightness by Rec. 709, of linear light.
const BRIGHTNESS: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
const AURORA: Vec3 = Vec3::new(0.06, 1.0, 0.30);
const DEEP_ORANGE: Vec3 = Vec3::new(1.0, 0.2, 0.005);
const LAMP: Vec3 = Vec3::new(1.0, 0.37, 0.08);

fn neutral() -> SceneGrade {
    SceneGrade::default()
}

/// The picture is the light itself, `stops` brighter.
fn config(stops: f32) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.tonemapping = Tonemapping::None;
    config.smoothing = Smoothing::None;
    config.output.exposure = stops;
    config
}

/// A wall of `light` that fills the picture.
fn wall(light: Vec3) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let size = Vec3::new(30.0, 30.0, 0.2);
    scene.cube(Vec3::ZERO, size, glowing(light, 1.0));
    scene
}

fn with(mut scene: TestScene, grade: SceneGrade) -> TestScene {
    let place = scene.doc.spawn("Environment");
    place.component("SceneGrade", &grade).build();
    scene
}

/// The light in the middle of the picture of a wall of `light` with `grade`.
fn shown(light: Vec3, grade: SceneGrade, stops: f32) -> Option<Vec3> {
    let scene = with(wall(light), grade);
    let shot = scene.shoot("grade_wall", &config(stops), 1)?;
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let color = shot.color_at(WIDTH / 2, HEIGHT / 2);
    Some(Vec3::from(color.to_array().map(linear)))
}

/// Something of everything: lit floor, a lamp, colours, a shadow side.
fn colourful() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 6.0), Vec3::new(0.0, 0.5, 0.0));
    scene.sun(sun_light());
    for (x, light) in [(-2.0, AURORA), (0.0, DEEP_ORANGE), (2.0, LAMP * 20.0)] {
        scene.cube(Vec3::new(x, 0.5, 0.0), Vec3::ONE, glowing(light, 1.0));
    }
    scene
}

// REQ-RND-098, criterion 1
#[test]
fn req_rnd_098_neutral_settings_have_the_same_bytes_and_make_no_pipeline() {
    let local = LocalExposure::BilateralGrid(LocalExposureSettings::default());
    for local in [LocalExposure::None, local] {
        let mut config = RenderConfig::default();
        config.local_exposure = local;
        let plain = colourful();
        let without = require_gpu!(plain.shoot("grade_none", &config, 2));
        let lit = without.luma(Vec3::new(0.0, 0.0, 2.0));
        assert!(lit > 0.1, "the floor is lit: {lit}");
        let graded = with(colourful(), neutral());
        let with_neutral = graded.shoot("grade_neutral", &config, 2).expect("a GPU");
        assert!(without.image == with_neutral.image, "the same bytes");
        let pipelines = |scene: &TestScene| {
            let mut renderer = scene.renderer(&config).expect("a GPU");
            renderer.run(1).expect("frame should render");
            renderer.frame_counts().pipelines
        };
        assert_eq!(pipelines(&plain), pipelines(&graded));
    }
}

/// Settings that are each one small step away from neutral.
fn first_touches() -> [SceneGrade; 11] {
    [
        SceneGrade {
            contrast: 1.01,
            ..neutral()
        },
        SceneGrade {
            contrast: 0.99,
            ..neutral()
        },
        SceneGrade {
            temperature: 6490.0,
            ..neutral()
        },
        SceneGrade {
            temperature: 6510.0,
            ..neutral()
        },
        SceneGrade {
            tint: 0.25,
            ..neutral()
        },
        SceneGrade {
            tint: -0.25,
            ..neutral()
        },
        SceneGrade {
            saturation: 1.01,
            ..neutral()
        },
        SceneGrade {
            saturation: 0.999,
            ..neutral()
        },
        SceneGrade {
            shadows: [1.0, 1.0, 0.99],
            ..neutral()
        },
        SceneGrade {
            midtones: [0.99, 1.0, 1.0],
            ..neutral()
        },
        SceneGrade {
            highlights: [1.0, 0.99, 1.0],
            ..neutral()
        },
    ]
}

/// How far the picture of a wall of `light` is from neutral with `grade`, in steps of 255.
fn jump(light: Vec3, grade: SceneGrade) -> Option<f32> {
    let picture = |grade| {
        let scene = with(wall(light), grade);
        let shot = scene.shoot("grade_touch", &config(0.0), 1)?;
        Some(shot.color_at(WIDTH / 2, HEIGHT / 2) * 255.0)
    };
    Some((picture(grade)? - picture(neutral())?).abs().max_element())
}

// REQ-RND-098, criterion 1
#[test]
fn req_rnd_098_the_first_touch_of_a_value_makes_no_jump() {
    // Pure colours have channels at 0 before any grading: nothing may lift them.
    for light in [Vec3::X, Vec3::Y, Vec3::Z] {
        for light in [light * 0.02, light * 0.5] {
            for grade in first_touches() {
                let steps = require_gpu!(jump(light, grade));
                assert!(steps <= 2.0, "{light} by {steps} with {grade:?}");
            }
        }
    }
}

// REQ-RND-098, criterion 1
#[test]
fn req_rnd_098_a_deep_colour_follows_a_small_change_in_proportion() {
    // Its blue is under the edge of the hold. Half of a change does about half of it.
    let blue = |saturation| {
        let grade = SceneGrade {
            saturation,
            ..neutral()
        };
        shown(DEEP_ORANGE * 0.9, grade, 0.0).map(|light| light.z)
    };
    let before = require_gpu!(blue(1.0));
    let change = |saturation| blue(saturation).expect("a GPU") - before;
    for (half, whole) in [(0.99, 0.98), (1.005, 1.01)] {
        let ratio = change(half) / change(whole);
        assert!(
            (0.35..0.75).contains(&ratio),
            "{ratio} from {half} to {whole}"
        );
    }
}

// REQ-RND-098, criterion 2
#[test]
fn req_rnd_098_the_light_of_the_chosen_temperature_becomes_grey() {
    // The black body of 3000 K, the middle of black body and daylight at 4500 K, and the
    // daylight of 9000 K, as chromaticities.
    let lights = [
        (3000.0, 0.4369, 0.4041),
        (4500.0, 0.3614, 0.3672),
        (9000.0, 0.2853, 0.2996),
    ];
    for (temperature, x, y) in lights {
        let (big_x, big_z) = (x / y, (1.0 - x - y) / y);
        let light = Vec3::new(
            3.240_97 * big_x - 1.537_383 - 0.498_611 * big_z,
            -0.969_244 * big_x + 1.875_968 + 0.041_555 * big_z,
            0.055_63 * big_x - 0.203_977 + 1.056_972 * big_z,
        ) * 0.4;
        let grade = SceneGrade {
            temperature,
            ..neutral()
        };
        let grey = require_gpu!(shown(light, grade, 0.0));
        let spread = grey.max_element() / grey.min_element();
        assert!(spread < 1.03, "{light} at {temperature} K becomes {grey}");
    }
}

// REQ-RND-098, criterion 3
#[test]
fn req_rnd_098_middle_grey_stays_under_contrast_at_any_exposure() {
    for stops in [0.0, 3.0] {
        let grey = Vec3::splat(0.18 / f32::exp2(stops));
        for contrast in [0.5, 1.5] {
            let grade = SceneGrade {
                contrast,
                ..neutral()
            };
            let still = require_gpu!(shown(grey, grade, stops)).y;
            assert!((still / 0.18 - 1.0).abs() < 0.02, "{still} at {contrast}");
            // Two stops above, light goes by the power that was asked for.
            let above = shown(grey * 4.0, grade, stops).expect("a GPU").y;
            let expected = 0.18 * f32::exp2(2.0 * contrast);
            let expected = expected.min(1.0);
            assert!(
                (above / expected - 1.0).abs() < 0.02,
                "{above} at {contrast}"
            );
        }
    }
}

// REQ-RND-098, criterion 6
#[test]
fn req_rnd_098_contrast_stops_growing_eight_stops_above_middle_grey() {
    // No contrast at all makes middle grey of all light in its reach.
    let grade = SceneGrade {
        contrast: 0.0,
        ..neutral()
    };
    let above = |stops: f32| shown(Vec3::splat(0.18 * stops.exp2()), grade, 0.0);
    let within = require_gpu!(above(6.0)).y;
    assert!((within / 0.18 - 1.0).abs() < 0.02, "{within}");
    let beyond = above(9.0).expect("a GPU").y;
    assert!((beyond / 0.36 - 1.0).abs() < 0.02, "{beyond}");
}

// REQ-RND-098, criterion 3
#[test]
fn req_rnd_098_contrast_keeps_the_hue_of_a_lamp() {
    let grade = SceneGrade {
        contrast: 1.5,
        ..neutral()
    };
    let light = LAMP * 0.2;
    let after = require_gpu!(shown(light, grade, 0.0));
    for (part, was) in [(after.y / after.x, 0.37), (after.z / after.x, 0.08)] {
        assert!((part / was - 1.0).abs() < 0.06, "{after}");
    }
}

// REQ-RND-098, criterion 4
#[test]
fn req_rnd_098_no_channel_goes_below_zero() {
    let strong = [
        SceneGrade {
            saturation: 2.0,
            ..neutral()
        },
        SceneGrade {
            temperature: 2700.0,
            ..neutral()
        },
        SceneGrade {
            temperature: 2000.0,
            tint: 100.0,
            saturation: 2.0,
            ..neutral()
        },
        SceneGrade {
            temperature: 15_000.0,
            tint: -100.0,
            saturation: 2.0,
            ..neutral()
        },
    ];
    for light in [AURORA, DEEP_ORANGE] {
        for grade in strong {
            // A picture shows a channel below 0 as 0, so that all of it is brighter than the
            // light was. The same light in black and white has the brightness that is right.
            let grey = SceneGrade {
                saturation: 0.0,
                ..grade
            };
            let light = light * 0.05;
            let after = require_gpu!(shown(light, grade, 0.0));
            let right = shown(light, grey, 0.0).expect("a GPU").y;
            let ratio = after.dot(BRIGHTNESS) / right;
            assert!(
                (ratio - 1.0).abs() < 0.03,
                "{ratio}: {light} with {grade:?} is {after}"
            );
        }
    }
}

// REQ-RND-098, criterion 4
#[test]
fn req_rnd_098_saturation_keeps_the_brightness() {
    for light in [AURORA, DEEP_ORANGE, LAMP] {
        let light = light * 0.2;
        for saturation in [0.0, 0.5, 1.5, 2.0] {
            let grade = SceneGrade {
                saturation,
                ..neutral()
            };
            let after = require_gpu!(shown(light, grade, 0.0));
            let (was, now) = (light.dot(BRIGHTNESS), after.dot(BRIGHTNESS));
            assert!(
                (now / was - 1.0).abs() < 0.03,
                "{light} at {saturation}: {after}"
            );
            if saturation == 0.0 {
                assert!(after.max_element() / after.min_element() < 1.02, "{after}");
            }
        }
    }
}

// REQ-RND-098, criterion 5
#[test]
fn req_rnd_098_black_stays_black_under_a_tint_and_bright_light_gets_its_own() {
    let grade = SceneGrade {
        shadows: [0.2, 0.4, 1.0],
        highlights: [1.0, 0.7, 0.3],
        contrast: 0.5,
        ..neutral()
    };
    let black = require_gpu!(shown(Vec3::ZERO, grade, 8.0));
    assert_eq!(black, Vec3::ZERO);
    let dark = shown(Vec3::splat(0.005), grade, 0.0).expect("a GPU");
    assert!(dark.z > 1.5 * dark.x, "dark light is blue: {dark}");
    let bright = shown(Vec3::splat(3.0), grade, -0.5).expect("a GPU");
    assert!(
        bright.x > 1.5 * bright.z,
        "bright light is orange: {bright}"
    );
}

// REQ-RND-098, criterion 6
#[test]
fn req_rnd_098_absurd_values_give_a_picture() {
    let absurd = [
        SceneGrade {
            temperature: 0.0,
            tint: -1e9,
            ..neutral()
        },
        SceneGrade {
            temperature: -300.0,
            tint: 1e9,
            ..neutral()
        },
        SceneGrade {
            temperature: 1e30,
            contrast: 1e30,
            saturation: 1e30,
            ..neutral()
        },
        SceneGrade {
            contrast: -5.0,
            saturation: -5.0,
            ..neutral()
        },
        SceneGrade {
            shadows: [-1.0, 0.0, 0.0],
            highlights: [0.0, 0.0, 1e30],
            ..neutral()
        },
    ];
    let curves = [
        Tonemapping::None,
        Tonemapping::ACES,
        Tonemapping::AgX,
        Tonemapping::Reinhard,
        Tonemapping::Filmic,
    ];
    for grade in absurd {
        for curve in curves {
            let mut config = config(0.0);
            config.tonemapping = curve;
            // The brightest light that the picture can hold. A number that is none would be
            // black; light that went out of range too.
            let scene = with(wall(Vec3::splat(60_000.0)), grade);
            let shot = require_gpu!(scene.shoot("grade_absurd", &config, 1));
            let color = shot.color_at(WIDTH / 2, HEIGHT / 2);
            assert!(color.max_element() > 0.3, "{curve:?} {grade:?}: {color}");
        }
    }
}

// REQ-RND-098, criterion 7
#[test]
fn req_rnd_098_a_change_while_the_game_runs_is_in_the_next_frame() {
    let config = RenderConfig::default();
    let cool = SceneGrade {
        temperature: 3000.0,
        contrast: 1.3,
        ..neutral()
    };
    let scene = colourful();
    let mut renderer = require_gpu!(scene.renderer(&config));
    let before = scene.shoot_with(&mut renderer, "grade_live_before", 2);
    renderer.world_mut().insert_resource(cool);
    let after = scene.shoot_with(&mut renderer, "grade_live_after", 1);
    assert_eq!(renderer.frame_counts().pipelines, 0, "no new pipeline");
    assert!(after.changed_pixels(&before) > 1000);
    let fresh = with(colourful(), cool);
    let fresh = fresh.shoot("grade_live_fresh", &config, 1).expect("a GPU");
    assert_eq!(after.changed_pixels(&fresh), 0);
    renderer.world_mut().remove_resource::<SceneGrade>();
    let back = scene.shoot_with(&mut renderer, "grade_live_back", 1);
    assert_eq!(back.changed_pixels(&before), 0);
}
