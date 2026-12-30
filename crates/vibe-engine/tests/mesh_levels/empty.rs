//! Models with an empty node for a level: the last, so that it is not drawn when it is small, or
//! the first.

use super::*;

/// Levels of 32 and 16 parts and an empty one after them.
pub(super) fn ends_empty() -> Model {
    let levels = [level(32, RED), level(16, RED), level(8, RED)];
    let mut model = model(&levels, &[0.5, 0.25]);
    model.nodes[2].mesh = None;
    model
}

// REQ-RND-155, criteria 1 and 6
#[test]
fn req_rnd_155_an_empty_last_level_takes_no_shadow_of_the_sun_away() {
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..config(at_once(1.0))
    };
    let Some(mut renderer) = scene(ends_empty(), &[Vec3::ZERO], &config) else {
        return;
    };
    show_at(&mut renderer, 0.51);
    let seen = frame(&mut renderer);
    assert_eq!(seen.camera.triangles, triangles(32));
    // A map shows the coarsest level that has a mesh, however small the thing is on it.
    let maps = seen.sun_maps.iter().map(|map| map.triangles);
    let maps: Vec<u64> = maps.filter(|triangles| *triangles > 0).collect();
    assert!(!maps.is_empty(), "no shadow: {:?}", seen.sun_maps);
    assert!(maps.iter().all(|map| *map == triangles(16)), "{maps:?}");
}

// REQ-RND-155, criterion 1
#[test]
fn req_rnd_155_the_camera_draws_nothing_of_an_empty_last_level() {
    let Some(mut renderer) = scene(ends_empty(), &[Vec3::ZERO], &config(at_once(1.0))) else {
        return;
    };
    let drawn = [0.51, 0.3, 0.1].map(|size| {
        show_at(&mut renderer, size);
        frame(&mut renderer).camera.triangles
    });
    assert_eq!(drawn, [triangles(32), triangles(16), 0]);
}

/// A ball over a white box in a low sun, seen where its second level is right: what the camera and
/// each sun map draw, and how light the box is where the shadow of the ball lies.
fn over_a_box(levels: Model, config: &RenderConfig) -> Option<(u64, Vec<u64>, f32)> {
    let mut doc = SceneDocument::new("an empty first level");
    doc.spawn("Camera").camera_perspective(60.0).build();
    let sun = DirectionalLight::new(Vec3::new(0.0, -0.02, 1.0).normalize(), Vec3::ONE);
    let sun = sun.with_intensity(120.0).with_shadows(true);
    doc.spawn("Sun").component("DirectionalLight", &sun).build();
    let mut renderer = with_balls(doc, levels, &[Vec3::ZERO], config)?;
    let white = Material {
        base_color: Vec3::ONE.extend(1.0),
        roughness: 1.0,
        ..Material::default()
    };
    let (middle, size) = (Vec3::new(0.0, -1.1, 46.0), Vec3::new(10.0, 0.2, 7.9));
    add_box(&mut renderer, middle, size, white);
    renderer.move_camera(Vec3::Z * 50.0, Quat::IDENTITY);
    let first = frame(&mut renderer);
    let maps = first.sun_maps.iter().map(|map| map.triangles).collect();
    let picture = renderer.render_hdr(2).expect("a picture");
    let shaded = picture.enumerate_pixels();
    let shaded = shaded.filter(|(x, y, _)| (40..=55).contains(x) && (66..=83).contains(y));
    let green: Vec<f32> = shaded.map(|(_, _, pixel)| pixel[1]).collect();
    let mean = green.iter().sum::<f32>() / green.len() as f32;
    Some((first.camera.triangles, maps, mean))
}

// REQ-RND-155, criterion 6: the near maps ask for the first level, where the camera is far away
// and draws the second.
#[test]
fn req_rnd_155_an_empty_first_level_takes_no_shadow_of_the_sun_away() {
    let whole = model(
        &[level(16, RED), level(16, RED), level(16, RED)],
        &[0.04, 0.004],
    );
    let mut empty = whole.clone();
    empty.nodes[0].mesh = None;
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = RenderConfig {
            surface,
            sun_shadows: SunShadows::of(QualityTier::High),
            ..config(at_once(1.0))
        };
        let Some(expected) = over_a_box(whole.clone(), &config) else {
            return;
        };
        let seen = over_a_box(empty.clone(), &config).expect("same GPU");
        println!("{surface:?}: {expected:?} and {seen:?}");
        assert!(expected.1.iter().all(|map| *map > triangles(16)));
        assert_eq!((seen.0, &seen.1), (expected.0, &expected.1));
        assert!((seen.2 - expected.2).abs() < 1e-3, "the shadow is lighter");
    }
}
