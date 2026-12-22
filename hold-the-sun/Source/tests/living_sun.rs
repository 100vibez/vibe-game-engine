//! The pass of the living sun, drawn without a window by the engine's renderer.
use glam::Vec3;
use hold_the_sun::bowl::Bowl;
use hold_the_sun::living_sun::{breath, LivingSun, SunLook};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{AmbientLight, CameraExposure, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const SIZE: u32 = 128;
const LOOK: SunLook = SunLook {
    centre: Vec3::ZERO,
    radius: 0.025,
    luminance: 1000.0,
    glow: 1000.0,
    ev100: 9.0,
    life: 1.0,
    time: 5.0,
};

/// A dark scene with a camera 20 cm before the sun, and a wall before or behind it.
fn renderer(sun: &LivingSun, wall: f32) -> HeadlessRenderer {
    let mut scene = SceneDocument::new("Sun");
    let _ = scene
        .spawn("Camera")
        .position(0.0, 0.0, 0.2)
        .camera(Camera {
            projection: Projection::Perspective {
                fov: 0.5,
                near: 0.01,
                far: 10.0,
            },
            ..Default::default()
        })
        .component("CameraExposure", &CameraExposure::new(LOOK.ev100))
        .build();
    let _ = scene
        .spawn("Dark")
        .component("AmbientLight", &AmbientLight::new(Vec3::ONE, 0.0))
        .build();
    let _ = scene
        .spawn("No daylight")
        .component(
            "DirectionalLight",
            &vibe_engine::renderer::DirectionalLight::default().with_intensity(0.0),
        )
        .build();
    let _ = scene
        .spawn("Wall")
        .position(0.0, 0.0, wall)
        .scale(0.3, 0.3, 0.01)
        .mesh_cube()
        .color([0.0, 0.0, 0.0, 1.0])
        .build();
    let mut config = RenderConfig {
        added: vec![sun.feature()],
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.0);
    HeadlessRenderer::new(scene, config, SIZE, SIZE).expect("a renderer")
}

/// The picture as bytes, and the colour of a pixel in it.
fn draw(renderer: &mut HeadlessRenderer) -> (Vec<u8>, impl Fn(u32, u32) -> [u8; 3]) {
    let picture = renderer.render(3).expect("a picture");
    let bytes = picture.as_raw().clone();
    (bytes, move |x, y| {
        let pixel = picture.get_pixel(x, y).0;
        [pixel[0], pixel[1], pixel[2]]
    })
}

#[test]
#[ignore = "needs a GPU"]
fn the_sun_is_warm_moves_with_its_time_and_hides_behind_things() {
    let sun = LivingSun::new(LOOK);
    let mut open = renderer(&sun, -0.1);
    let (first, at) = draw(&mut open);
    let [red, _, blue] = at(SIZE / 2, SIZE / 2 + 20);
    assert!(red > 150 && red > blue, "the surface: {red}, {blue}");
    assert!(at(2, 2).iter().all(|&c| c < 8), "the dark: {:?}", at(2, 2));

    let (same, _) = draw(&mut open);
    assert!(first == same, "it stands still while its time does");
    sun.set(SunLook { time: 8.0, ..LOOK });
    let (later, _) = draw(&mut open);
    assert!(first != later, "it moves with its time");
    sun.set(SunLook {
        radius: 0.0,
        ..LOOK
    });
    let (gone, _) = draw(&mut open);
    assert!(gone.chunks(4).all(|p| p[0] < 8), "nothing without a size");

    let mut hidden = renderer(&LivingSun::new(LOOK), 0.1);
    let (_, at) = draw(&mut hidden);
    let middle = at(SIZE / 2, SIZE / 2);
    assert!(middle.iter().all(|&c| c < 8), "behind a wall: {middle:?}");
}

#[test]
fn the_picture_and_the_lamp_follow_one_curve() {
    let mut bowl = Bowl::new(Vec3::ZERO);
    let ember = SunLook::of(&bowl.sun(), Vec3::ZERO, [1000.0; 2], 9.0, 0.0);
    assert_eq!(ember.radius, 0.000_25);
    assert_eq!(ember.life, 0.0);
    bowl.toggle();
    bowl.animate(10.0);
    let open = SunLook::of(&bowl.sun(), Vec3::ZERO, [1000.0; 2], 9.0, 0.0);
    assert_eq!(open.radius, 0.025);
    assert_eq!(open.life, 1.0);
    assert!(open.luminance > ember.luminance);
}

#[test]
fn the_lamp_breathes_only_when_it_is_switched_on() {
    let mut moved = false;
    for step in 0..600 {
        let time = step as f32 * 0.05;
        assert_eq!(breath(time, false), 1.0);
        let light = breath(time, true);
        assert!((light - 1.0).abs() <= 0.04, "{light}");
        moved |= (light - 1.0).abs() > 0.02;
    }
    assert!(moved);
}
