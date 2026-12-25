use super::grain::GrainParams;
use super::*;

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
    let params = |seconds| GrainParams::new(&film.frame(seconds), 1.0, false);
    assert_eq!(params(10.0), params(10.0));
    assert_eq!(params(10.0), params(10.0 + 0.9 / 24.0));
    assert_ne!(params(10.0), params(10.0 + 1.1 / 24.0));
    // The patterns of an hour are all of their own.
    let blocks: std::collections::HashSet<_> = (0..24 * 3600)
        .map(|pattern| params((f64::from(pattern) + 0.5) / 24.0).first_block)
        .collect();
    assert_eq!(blocks.len(), 24 * 3600);
}
