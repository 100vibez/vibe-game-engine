//! REQ-RND-098: what the shader gets for the settings of a scene.

use super::*;

fn matrix(grade: SceneGrade) -> Mat3 {
    let [x, y, z] = grade.uniform().white;
    let column = |c: [f32; 4]| Vec3::new(c[0], c[1], c[2]);
    Mat3::from_cols(column(x), column(y), column(z))
}

fn at(temperature: f32) -> SceneGrade {
    SceneGrade {
        temperature,
        ..SceneGrade::default()
    }
}

/// The light in linear sRGB of a chromaticity.
fn light(x: f32, y: f32) -> Vec3 {
    let from_xyz = Mat3::from_cols(
        Vec3::new(3.240_97, -0.969_244, 0.055_63),
        Vec3::new(-1.537_383, 1.875_968, -0.203_977),
        Vec3::new(-0.498_611, 0.041_555, 1.056_972),
    );
    from_xyz * Vec3::new(x / y, 1.0, (1.0 - x - y) / y)
}

// REQ-RND-119, criteria 1 and 4
#[test]
fn req_rnd_119_a_scene_has_the_curve_of_its_project_unless_it_chooses_one() {
    let read = |file: &str| serde_json::from_str::<SceneGrade>(file).expect("read");
    let old = read(r#"{ "contrast": 1.2 }"#);
    assert_eq!(old.tone_curve, SceneToneCurve::AsProject);
    let projects = [
        Tonemapping::None,
        Tonemapping::Reinhard,
        Tonemapping::ACES,
        Tonemapping::Filmic,
        Tonemapping::AgX,
    ];
    for project in projects {
        assert_eq!(old.tone_curve.in_project(project), project);
    }
    let names = ["None", "Reinhard", "ACES", "Filmic", "AgX"];
    for (name, curve) in names.into_iter().zip(projects) {
        let grade = read(&format!(r#"{{ "tone_curve": "{name}" }}"#));
        let written = serde_json::to_string(&grade).expect("written");
        assert_eq!(read(&written), grade);
        for project in projects {
            assert_eq!(grade.tone_curve.in_project(project), curve, "{name}");
        }
        // The choice of a curve is no grading.
        assert_eq!(grade.uniform(), GradeUniform::default(), "{name}");
    }
    let written = serde_json::to_string(&SceneGrade::default()).expect("written");
    assert!(written.contains(r#""tone_curve":"AsProject""#), "{written}");
    assert_eq!(SceneToneCurve::ALL.len(), 6);
    assert_eq!(SceneToneCurve::ALL[0], SceneToneCurve::default());
}

// REQ-RND-098, criterion 1
#[test]
fn req_rnd_098_neutral_settings_are_no_grading() {
    assert_eq!(SceneGrade::default().uniform(), GradeUniform::default());
    let grey = SceneGrade {
        shadows: [0.3; 3],
        midtones: [0.0; 3],
        highlights: [7.0; 3],
        ..SceneGrade::default()
    };
    assert_eq!(grey.uniform(), GradeUniform::default(), "grey is no tint");
}

// REQ-RND-098, criterion 2
#[test]
fn req_rnd_098_the_light_of_the_temperature_becomes_white() {
    // The black body of 3000 K, and the daylight of 5000, 6500 and 9000 K.
    let lights = [
        (3000.0, 0.4369, 0.4041),
        (5000.0, 0.3457, 0.3587),
        (6500.0, 0.3128, 0.3292),
        (9000.0, 0.2853, 0.2996),
    ];
    for (temperature, x, y) in lights {
        let white = matrix(at(temperature + 0.01)) * light(x, y);
        let grey = white / white.dot(BRIGHTNESS);
        assert!(
            (grey - Vec3::ONE).abs().max_element() < 0.01,
            "{temperature} K becomes {grey}"
        );
    }
}

// REQ-RND-098, criterion 2
#[test]
fn req_rnd_098_a_higher_temperature_is_warmer_and_a_higher_tint_more_magenta() {
    let warmth = |temperature| {
        let white = matrix(at(temperature)) * Vec3::ONE;
        // Red may be below 0 here: the shader holds it.
        white.x - white.z
    };
    let mut last = f32::NEG_INFINITY;
    for step in 0..=230 {
        let temperature = 2000.0 + 100.0 * step as f32 + 0.5;
        let now = warmth(temperature);
        assert!(now > last, "{temperature} K: {now} after {last}");
        last = now;
    }
    let green = |tint| {
        let grade = SceneGrade {
            tint,
            ..SceneGrade::default()
        };
        (matrix(grade) * Vec3::ONE).y
    };
    assert!(green(50.0) < 0.95 && green(-50.0) > 1.05);
}

// REQ-RND-098, criterion 6
#[test]
fn req_rnd_098_any_value_gives_the_shader_numbers_that_it_can_use() {
    let odd = [
        0.0,
        -1.0,
        -1e30,
        1e30,
        1e-30,
        f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ];
    let plain = SceneGrade::default();
    for a in odd {
        for b in odd {
            let grades = [
                SceneGrade {
                    temperature: a,
                    tint: b,
                    ..plain
                },
                SceneGrade {
                    contrast: a,
                    saturation: b,
                    ..plain
                },
                SceneGrade {
                    shadows: [a, b, 1.0],
                    highlights: [b, b, a],
                    ..plain
                },
            ];
            for grade in grades {
                let uniform = grade.uniform();
                let numbers: &[f32] = bytemuck::cast_slice(std::slice::from_ref(&uniform));
                let usable = |n: &f32| n.is_finite() && n.abs() < 1000.0;
                assert!(numbers.iter().all(usable), "{grade:?} gives {uniform:?}");
                let rest = &numbers[12..];
                assert!(
                    rest.iter().all(|n| *n >= 0.0),
                    "{grade:?} gives {uniform:?}"
                );
            }
        }
    }
}
