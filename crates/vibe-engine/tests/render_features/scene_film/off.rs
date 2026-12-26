//! What film grain and the vignette leave alone.

use super::*;
use vibe_engine::renderer::{DebugVisualization, LocalExposure, LocalExposureSettings};
use vibe_engine::ui::{BoxLook, Menu, MenuLook};

fn lit_floor() -> TestScene {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 2.0, 6.0), Vec3::new(0.0, 0.5, 0.0));
    scene.sun(sun_light());
    scene.cube(Vec3::Y * 0.5, Vec3::ONE, matte(0.8, 0.2, 0.1));
    scene
}

// REQ-RND-101, criterion 1
#[test]
fn req_rnd_101_nothing_has_the_same_bytes_and_makes_no_pipeline() {
    let local = LocalExposure::BilateralGrid(LocalExposureSettings::default());
    let strange = SceneFilm {
        grain: f32::NAN,
        grain_size: f32::NAN,
        vignette: -3.0,
        ..NOTHING
    };
    for local in [LocalExposure::None, local] {
        let mut config = RenderConfig::default();
        config.local_exposure = local;
        let mut renderer = require_gpu!(lit_floor().renderer(&config));
        renderer.run(8).expect("frame should render");
        let made = |renderer: &HeadlessRenderer| renderer.frame_counts().pipelines;
        let before = renderer.render(1).expect("frame should render");
        let pipelines = made(&renderer);
        // The same frames again in a second renderer, so that all else is the same.
        for film in [NOTHING, strange] {
            let mut other = lit_floor().renderer(&config).expect("a GPU");
            other.world_mut().insert_resource(film);
            other.run(8).expect("frame should render");
            let after = other.render(1).expect("frame should render");
            assert!(before == after, "{film:?}: the same bytes");
            assert_eq!(made(&other), pipelines, "{film:?}");
        }
    }
}

// REQ-RND-101, criterion 1
#[test]
fn req_rnd_101_the_values_of_a_debug_view_stay_as_they_are() {
    let mut config = plain();
    config.debug.mode = Some(DebugVisualization::Depth);
    let mut renderer = require_gpu!(lit_floor().renderer(&config));
    renderer.run(2).expect("frame should render");
    let before = with(&mut renderer, NOTHING);
    let film = SceneFilm {
        vignette: 1.0,
        ..GRAIN
    };
    assert!(before == with(&mut renderer, film));
}

// REQ-RND-101, criterion 7
#[test]
fn req_rnd_101_menus_and_texts_on_the_screen_have_neither() {
    let mut renderer = require_gpu!(wall(128.0).renderer(&plain()));
    let red = [1.0, 0.0, 0.0, 1.0];
    let mut look = MenuLook::default();
    look.panel = BoxLook::new([0.2, 0.3, 0.4, 1.0]);
    look.normal = BoxLook::new(red);
    look.focused = BoxLook::new(red);
    let menu = Menu::new().with_look(look).label("Paused");
    renderer
        .world_mut()
        .spawn(menu.button("resume", "Resume").button("quit", "Quit"));
    renderer.run(2).expect("frame should render");
    let before = with(&mut renderer, NOTHING);
    let film = SceneFilm {
        vignette: 0.5,
        ..GRAIN
    };
    let after = with(&mut renderer, film);
    // What the menu covers is what is not the grey of the wall.
    let of_wall = |p: &image::Rgba<u8>| p[0].abs_diff(128) < 3 && p[1].abs_diff(128) < 3;
    let (mut covered, mut changed) = (0, 0);
    for (a, b) in before.pixels().zip(after.pixels()) {
        if of_wall(a) {
            continue;
        }
        covered += 1;
        // The edge of a letter is mixed with what is behind it, but the panel is opaque.
        changed += usize::from(a != b);
    }
    assert!(covered > 3_000, "the menu is there: {covered} pixels");
    assert_eq!(changed, 0, "of {covered}");
}
