//! REQ-RND-093, criterion 6: where level water stands in the frame (ADR-0231, issue #1711).
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, QualityTier, Reflections, RenderConfig, Surface,
};
use vibe_engine::scene::SceneBuilderExt;

/// A place on the front of a low mirror that stands in still water, and the place on the water
/// that the camera sees in it there.
const ON_THE_MIRROR: Vec3 = Vec3::new(0., 0.6, -3.);
const ON_THE_WATER: Vec3 = Vec3::ZERO;

/// Behind the mirror a cube glows. The water shows it at [`ON_THE_WATER`], and the mirror looks
/// away from it.
fn mirror_in_the_water(glow: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::new(0., 0.5, 0.));
    let dark = Material {
        roughness: 0.1,
        ..matte(0.01, 0.01, 0.01)
    };
    let plane = scene.doc.spawn_plane().scale(40., 1., 40.).material(dark);
    let still = LevelWater { ripples: 0. };
    plane.component("LevelWater", &still).build();
    scene.cube(
        Vec3::new(0., 0.5, -3.5),
        Vec3::new(6., 1., 1.),
        mirror(Vec3::ONE),
    );
    scene.cube(
        Vec3::new(0., 3., -6.5),
        Vec3::new(2., 1.6, 1.),
        glowing(Vec3::X, glow),
    );
    let light = DirectionalLight::new(Vec3::new(-0.3, -1., -0.4).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(1.));
    scene
}

// The reflections on the screen take the picture that is there. Water that came after them was
// missing in it, and other surfaces mirrored what was drawn under it.
#[test]
fn req_rnd_093_a_mirror_beside_the_water_shows_the_finished_water() {
    for surface in [Surface::Deferred, Surface::Forward] {
        let config = RenderConfig {
            surface,
            reflections: Reflections::ScreenSpace(QualityTier::High.ssr_settings()),
            ..Default::default()
        };
        let light = |glow| {
            let scene = mirror_in_the_water(glow);
            let mut renderer = scene.renderer(&config)?;
            let picture = renderer.render_hdr(8).expect("a picture");
            Some([ON_THE_WATER, ON_THE_MIRROR].map(|place| {
                let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
                let light = Vec3::from_slice(&picture.get_pixel(x, y).0[..3]);
                assert!(light.is_finite(), "a light of {light} at {place}");
                light
            }))
        };
        let dark = require_gpu!(light(0.));
        let lit = light(24.).expect("same GPU");
        let [water, mirrored] = [0, 1].map(|i| (lit[i] - dark[i]).x);
        println!(
            "{surface:?}: the cube adds {water:.3} to the water and {mirrored:.3} to the mirror"
        );
        assert!(water > 0.2, "the water does not show the cube");
        assert!(
            (mirrored / water - 1.).abs() < 0.25,
            "the mirror shows {mirrored} of the water's {water}"
        );
    }
}
