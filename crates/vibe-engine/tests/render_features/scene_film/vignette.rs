//! The vignette.

use super::*;
use vibe_engine::renderer::Camera;

/// The part of the light that is left at each pixel of a bright wall, and what the law says.
fn left(fov: Option<f32>, strength: f32) -> Option<Vec<(f32, f32)>> {
    let mut scene = wall(250.0);
    let camera = scene.doc.entities.iter_mut().find(|e| e.name == "Camera");
    let camera = camera.expect("the scene has its camera");
    let lens = match fov {
        Some(fov) => Camera::perspective(fov, 0.1, 100.0),
        None => Camera::orthographic(5.0, 0.1, 100.0),
    };
    let data = vibe_engine::scene::ComponentData::from_value(&lens).expect("a camera is data");
    camera.components.insert("Camera".to_string(), data);
    let mut renderer = scene.renderer(&plain())?;
    renderer.run(2).expect("frame should render");
    let before = with(&mut renderer, NOTHING);
    let film = SceneFilm {
        vignette: strength,
        ..NOTHING
    };
    let after = with(&mut renderer, film);
    let up = (fov.unwrap_or(40.0).to_radians() / 2.0).tan();
    let side = up * WIDTH as f32 / HEIGHT as f32;
    let law = |x: u32, y: u32| {
        let x = ((x as f32 + 0.5) / WIDTH as f32 * 2.0 - 1.0) * side;
        let y = ((y as f32 + 0.5) / HEIGHT as f32 * 2.0 - 1.0) * up;
        (1.0 + x * x + y * y).powf(-2.0 * strength)
    };
    let light = |p: &image::Rgba<u8>| light_of(f32::from(p[1]));
    let pixels = after.enumerate_pixels().zip(before.pixels());
    Some(
        pixels
            .map(|((x, y, a), b)| (light(a) / light(b), law(x, y)))
            .collect(),
    )
}

// REQ-RND-101, criterion 2
#[test]
fn req_rnd_101_the_vignette_follows_the_law_of_the_field_of_view() {
    let views = [Some(40.0), Some(60.0), Some(75.0), None];
    for (fov, strength) in views
        .map(|fov| (fov, 1.0))
        .into_iter()
        .chain([(Some(60.0), 0.3)])
    {
        let pixels = require_gpu!(left(fov, strength));
        let corner = pixels[0];
        assert!(corner.0 < 0.75, "{fov:?}: the corner is darker: {corner:?}");
        // One step of 255 is up to 5 % of the light in the darkest corner.
        for (index, (light, law)) in pixels.iter().enumerate() {
            let off = (light - law).abs();
            assert!(off < 0.012, "{fov:?} {index}: {light} and {law}");
        }
        let ratio = pixels.iter().map(|(light, law)| light / law).sum::<f32>();
        let ratio = ratio / pixels.len() as f32;
        assert!((ratio - 1.0).abs() < 0.01, "{fov:?}: {ratio}");
    }
}

// REQ-RND-101, criterion 2
#[test]
fn req_rnd_101_the_vignette_turns_no_hue() {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
    let orange = Vec3::new(0.8, 0.4, 0.2);
    scene.cube(Vec3::ZERO, Vec3::new(60.0, 60.0, 0.2), glowing(orange, 1.0));
    let mut renderer = require_gpu!(scene.renderer(&plain()));
    renderer.run(2).expect("frame should render");
    let film = SceneFilm {
        vignette: 1.0,
        ..NOTHING
    };
    let picture = with(&mut renderer, film);
    let corner = picture.get_pixel(3, 3).0.map(|v| light_of(f32::from(v)));
    let middle = picture.get_pixel(WIDTH / 2, HEIGHT / 2).0;
    let middle = middle.map(|v| light_of(f32::from(v)));
    let factors = [0, 1, 2].map(|i| corner[i] / middle[i]);
    assert!(factors[1] < 0.25, "the corner is dark: {factors:?}");
    assert!((factors[0] - factors[2]).abs() < 0.02, "{factors:?}");
}
