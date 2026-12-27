use super::grain::GrainParams;
use super::*;
use crate::rounding::Dithering;

// REQ-RND-108, criterion 6
#[test]
fn req_rnd_108_a_scene_has_the_noise_of_its_project_unless_it_chooses_one() {
    let read = |file: &str| serde_json::from_str::<SceneFilm>(file).expect("read");
    let old = read(r#"{ "grain": 0.2 }"#);
    assert_eq!(old.dithering, SceneDithering::AsProject);
    assert_eq!(old.parts().dithering, SceneDithering::AsProject);
    let projects = [Dithering::Off, Dithering::Still, Dithering::NewEachFrame];
    for project in projects {
        assert_eq!(old.dithering.in_project(project), project);
    }
    let own = [
        ("Off", Dithering::Off),
        ("Still", Dithering::Still),
        ("NewEachFrame", Dithering::NewEachFrame),
    ];
    for (name, noise) in own {
        let film = read(&format!(r#"{{ "dithering": "{name}" }}"#));
        let written = serde_json::to_string(&film).expect("written");
        assert_eq!(read(&written), film);
        for project in projects {
            let chosen = film.in_range().parts().dithering;
            assert_eq!(chosen.in_project(project), noise, "{name} in {project:?}");
        }
    }
    let written = serde_json::to_string(&SceneFilm::default()).expect("written");
    assert!(written.contains(r#""dithering":"AsProject""#), "{written}");
    assert_eq!(SceneDithering::ALL.len(), 4);
}

// REQ-RND-135, criterion 5
#[test]
fn req_rnd_135_a_scene_has_the_sharpness_of_its_project_unless_it_has_its_own() {
    let read = |file: &str| serde_json::from_str::<SceneFilm>(file).expect("read");
    let of = |file: &str| read(file).frame(0.0).sharpness(0.3);
    assert_eq!(of(r#"{ "grain": 0.2 }"#), 0.3, "a file from before");
    assert_eq!(of(r#"{ "sharpness": 0.7 }"#), 0.3);
    assert_eq!(of(r#"{ "sharpening": "Own" }"#), 0.0);
    assert_eq!(of(r#"{ "sharpening": "Own", "sharpness": 0.7 }"#), 0.7);
    assert_eq!(of(r#"{ "sharpening": "Own", "sharpness": 7.0 }"#), 1.0);
    let own = read(r#"{ "sharpening": "Own", "sharpness": 0.7 }"#);
    let written = serde_json::to_string(&own).expect("written");
    assert_eq!(read(&written), own);
}

fn grain(grain: f32) -> SceneFilm {
    SceneFilm {
        grain,
        ..SceneFilm::default()
    }
}

// REQ-RND-101, criterion 1
#[test]
fn req_rnd_101_strange_numbers_take_the_nearest_that_makes_sense() {
    let film = |grain, grain_size, vignette| SceneFilm {
        grain,
        grain_size,
        vignette,
        ..SceneFilm::default()
    };
    let cases = [
        (film(f32::NAN, f32::NAN, f32::NAN), SceneFilm::default()),
        (film(-1.0, 0.0, -1.0), film(0.0, 0.5, 0.0)),
        (film(f32::INFINITY, 1e9, 7.0), film(1.0, 4.0, 1.0)),
    ];
    for (given, expected) in cases {
        assert_eq!(given.in_range(), expected);
    }
    assert_eq!(SceneFilm::default().parts(), FilmParts::default());
    let nothing = film(f32::NAN, 2.0, -3.0).parts();
    assert_eq!(nothing, FilmParts::default());
}

// REQ-RND-101, criterion 5
#[test]
fn req_rnd_101_the_pattern_stands_still_with_the_time_of_the_game() {
    let film = grain(0.5);
    let params = |seconds| GrainParams::new(&film.frame(seconds), 1.0);
    assert_eq!(params(10.0), params(10.0));
    assert_eq!(params(10.0), params(10.0 + 0.9 / 24.0));
    assert_ne!(params(10.0), params(10.0 + 1.1 / 24.0));
    // The patterns of an hour are all of their own.
    let blocks: std::collections::HashSet<_> = (0..24 * 3600)
        .map(|pattern| params((f64::from(pattern) + 0.5) / 24.0).first_block)
        .collect();
    assert_eq!(blocks.len(), 24 * 3600);
}
