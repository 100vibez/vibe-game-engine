//! The glow of the disc of the sun at the edge of the picture.

use super::*;

/// The disc is 9 pixels wide with these lines.
pub(super) const SUN: Way = Way {
    lines: 1080,
    size: 9.0,
    step: 2.0,
    ..WAY
};

/// A sun straight ahead over nothing. It is weak, so that the sky stays far below white.
pub(super) fn scene() -> TestScene {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.sun(DirectionalLight::new(Vec3::Z, Vec3::ONE).with_intensity(0.02));
    scene
}

pub(super) fn view(scene: &TestScene) -> Option<HeadlessRenderer> {
    SUN.renderer_with(scene, only_glow(), |config| {
        config.debug.uniform_sky = None;
    })
}

// REQ-RND-111, criteria 1 and 2
#[test]
fn req_rnd_111_the_sun_goes_over_the_edge_evenly() {
    let mut view = require_gpu!(view(&scene()));
    let light = glow(SUN, &mut view, &SUN.places());
    let step = largest_step(&light);
    let place = |outside| at(&SUN.places(), &light, outside);
    let (inside, just_out, far) = (place(-10.0), place(10.0), place(1e6));
    println!("the sun, at once: {step:.3}, just out {just_out:.1} of {inside:.1}, far {far:.1}");
    assert!(step <= MOST_AT_ONCE, "{step} of the glow at once");
    assert!(just_out >= 0.3 * inside, "{just_out} of {inside}");
}

// REQ-RND-111, criterion 3
#[test]
fn req_rnd_111_a_wall_hides_the_sun_beside_the_picture() {
    let glow_at = |scene: &TestScene, outside: f32| {
        let mut view = view(scene)?;
        Some(glow(SUN, &mut view, &[outside])[0])
    };
    let mut hidden = scene();
    let wall = Vec3::new(4.0, 4.0, 0.1);
    hidden.cube(Vec3::NEG_Z * DISTANCE, wall, matte(0.0, 0.0, 0.0));
    let seen = require_gpu!(glow_at(&scene(), 10.0));
    let [hidden, none] = [(&hidden, 10.0), (&scene(), 137.0)]
        .map(|(scene, outside)| glow_at(scene, outside).expect("a GPU"));
    println!("the sun beside the picture {seen:.1}, behind a wall {hidden:.1}, far {none:.1}");
    assert!(seen > 2.0 * none, "it glows: {seen}, and {none} without it");
    assert!(hidden < none + 0.02 * (seen - none), "{hidden}");
}
