//! REQ-RND-168, criterion 2: level water looks straight up, so the ground changes no bit of
//! its picture.

use vibe_engine::renderer::LevelWater;

use super::*;

/// Where the cube stands, and where the water shows it to the camera.
const CUBE: Vec3 = Vec3::new(-1.4, 2.0, -2.0);
const MIRRORED: Vec3 = Vec3::new(-1.0, 0.0, 0.0);

/// Silty level water without ripples in a light, and a black cube over it that glows red.
/// Nothing in the scene has a matt face that looks down or to the side.
fn pond(grey: f32, glow: f32, light: Light) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 5.0, 5.0), Vec3::ZERO);
    let plane = scene.doc.spawn_plane().scale(40.0, 1.0, 40.0);
    let plane = plane.material(rough(grey));
    let water = LevelWater { ripples: 0.0 };
    plane.component("LevelWater", &water).build();
    scene.cube(CUBE, Vec3::splat(0.7), glowing(Vec3::X, glow));
    light.light(&mut scene);
    scene
}

// REQ-RND-168, criterion 2
#[test]
fn req_rnd_168_level_water_without_ripples_keeps_its_picture_to_the_last_bit() {
    for surface in BOTH_WAYS {
        let day = Light::DAY;
        let config = day.config(surface);
        let scene = pond(0.3, 24.0, day);
        let without = require_gpu!(picture(&scene, &config));
        let with = picture(&pond(0.3, 24.0, day.with_ground()), &config).expect("same GPU");
        let (differ, _) = differing(&without, &with, (0, 0));
        println!("{surface:?}: {differ} pixels of the water differ");
        assert_eq!(differ, 0, "{surface:?}: the picture of the water changed");

        // It is water, which mirrors the cube, and the scene lights its own colour.
        let seen = |grey, glow| {
            let scene = pond(grey, glow, day.with_ground());
            let picture = picture(&scene, &config).expect("same GPU");
            at(&picture, &scene, MIRRORED)
        };
        let own = at(&with, &scene, MIRRORED) - seen(0.0, 24.0);
        let mirrored = at(&with, &scene, MIRRORED) - seen(0.3, 0.0);
        println!("{surface:?}: its own colour shows {own}, the mirrored cube {mirrored}");
        assert!(
            mirrored.x > 0.2,
            "{surface:?}: no mirrored cube: {mirrored}"
        );
        assert!(
            own.min_element() > 0.05,
            "{surface:?}: no own colour: {own}"
        );
    }
}
