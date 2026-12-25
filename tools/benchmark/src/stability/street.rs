//! A small street in the evening: the scene of this repository for jumps and flicker.

use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{CameraExposure, Material, SpotLight};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// How far apart the lamps are along the street, in metres.
const APART: f32 = 7.0;
/// The brightness of the glass of a lamp, in cd/m².
const BULB: f32 = 8_000.0;

/// Houses on both sides and five lamps with bright bulbs, on alternating sides. The camera
/// looks along the street from its beginning.
pub fn street() -> SceneDocument {
    let mut scene = SceneDocument::new("street");
    let eye = Vec3::new(0.0, 1.7, 4.0);
    let _ = scene
        .spawn("Camera")
        .position_vec(eye)
        .looking_at(eye + Vec3::new(0.0, -0.1, -1.0))
        .camera_perspective(60.0)
        .component("CameraExposure", &CameraExposure::new(3.0))
        .build();
    let ground = scene.spawn_plane().position(0.0, 0.0, -15.0);
    let _ = ground.scale(40.0, 1.0, 60.0).material(matte(0.6)).build();
    for i in 0..5 {
        let along = -2.0 - APART * i as f32;
        for side in [-1.0, 1.0] {
            let height = if (i % 2 == 0) == (side > 0.0) {
                5.0
            } else {
                3.5
            };
            let house = scene.spawn_cube().scale(4.0, height, 5.5);
            let _ = house
                .position(side * 6.5, height / 2.0, along)
                .material(matte(0.4))
                .build();
        }
        lamp(
            &mut scene,
            Vec3::new(if i % 2 == 0 { 2.5 } else { -2.5 }, 4.0, along),
        );
    }
    scene
}

fn matte(tone: f32) -> Material {
    Material {
        base_color: Vec4::new(tone, tone, tone, 1.0),
        roughness: 0.9,
        metallic: 0.0,
        ..Default::default()
    }
}

fn lamp(scene: &mut SceneDocument, place: Vec3) {
    let warm = Vec3::new(1.0, 0.6, 0.25);
    let light = SpotLight {
        direction: Vec3::NEG_Y,
        color: warm,
        intensity: 800.0,
        range: 20.0,
        inner_angle: 0.5,
        outer_angle: 1.15,
        cast_shadows: true,
        ..Default::default()
    };
    let _ = scene
        .spawn("Lamp")
        .position_vec(place)
        .component("SpotLight", &light)
        .build();
    let glass = Material {
        emissive: warm,
        emissive_intensity: BULB,
        ..matte(0.0)
    };
    let bulb = scene.spawn_sphere().position_vec(place + Vec3::Y * 0.1);
    let _ = bulb.uniform_scale(0.15).material(glass).build();
}
