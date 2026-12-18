//! The same geometry and lighting for the interactive viewer and manual.
use std::f32::consts::TAU;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{CameraExposure, FogMode, FogSettings, Material, Skybox};

/// Builds Relay with the terrain path relative to the asset root.
pub(super) fn ridge(terrain: &str) -> SceneDocument {
    let mut scene = SceneDocument::new("Relay");
    scene
        .spawn_camera()
        .camera_perspective(43.0)
        .position(0.0, 2.1, 16.0)
        .looking_at(Vec3::new(0.0, 3.95, 0.0))
        .component("CameraExposure", &CameraExposure::new(3.0))
        .build();
    let sun = DirectionalLight::new(Vec3::new(-0.9, -0.45, 0.38), Vec3::new(0.38, 0.72, 1.0))
        .with_intensity(62.0)
        .with_shadows(true);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    scene
        .spawn("Sky")
        .component("Skybox", &Skybox::procedural())
        .build();
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::ExponentialSquared,
        color: [0.037, 0.138, 0.245],
        density: 0.024,
        height_falloff: 0.018,
        lit: false,
        ..Default::default()
    };
    scene.spawn("Mist").component("FogSettings", &fog).build();
    scene.spawn("Shore").mesh_asset(terrain).build();
    let lake = Material {
        base_color: Vec4::new(0.025, 0.048, 0.08, 1.0),
        metallic: 0.62,
        roughness: 0.14,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .scale(200.0, 1.0, 200.0)
        .material(lake)
        .build();
    halo(&mut scene);
    explorer(&mut scene);
    scene
}

fn halo(scene: &mut SceneDocument) {
    let amber = Vec3::new(1.0, 0.095, 0.006);
    let lamp = Material {
        emissive: amber,
        emissive_intensity: 140.0,
        ..Default::default()
    };
    for n in 0..144 {
        let angle = n as f32 * TAU / 144.0;
        let x = angle.cos() * 3.5;
        let y = angle.sin() * 3.5 + 4.0;
        scene
            .spawn_cube()
            .position(x, y, 0.0)
            .scale(0.09, 0.16, 0.16)
            .rotation_degrees(0.0, 0.0, angle.to_degrees())
            .material(lamp.clone())
            .build();
        if n % 6 == 0 {
            let light = PointLight::new(amber, 12.0).with_intensity(65.0);
            scene
                .spawn("Glow")
                .position(x, y, 0.1)
                .component("PointLight", &light)
                .build();
        }
    }
}

fn explorer(scene: &mut SceneDocument) {
    let suit = Material {
        base_color: Vec4::new(0.014, 0.02, 0.03, 1.0),
        metallic: 0.34,
        roughness: 0.26,
        ..Default::default()
    };
    let light = Material {
        emissive: Vec3::new(0.88, 0.09, 0.003),
        emissive_intensity: 24.0,
        ..Default::default()
    };
    suit_parts(scene, &suit, &light);
    scene
        .spawn_sphere()
        .position(0.0, 1.92, 5.4)
        .scale(0.19, 0.215, 0.19)
        .material(suit)
        .build();
    for i in 0..165 {
        let n = i as f32;
        let x = (n * 36.3).sin() * 7.0;
        let y = (n * 357.17).cos() * 3.5 + 3.45;
        let z = (n * 77.39).sin() * 7.0;
        let size = 0.005 + 0.012 * (n * 123.0).sin().abs();
        scene
            .spawn_cube()
            .position(x, y, z)
            .scale(size, size * 1.7, size)
            .rotation_degrees(0.0, 0.0, -25.0)
            .material(light.clone())
            .build();
    }
}

fn suit_parts(scene: &mut SceneDocument, suit: &Material, light: &Material) {
    let base = 1.02;
    let mut add = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, rot: f32, mat: &Material| {
        scene
            .spawn_cube()
            .position(x, y + base, z + 5.4)
            .scale(w, h, d)
            .rotation_degrees(0.0, 0.0, rot)
            .material(mat.clone())
            .build();
    };
    for side in [-1.0, 1.0] {
        add(side * 0.095, 0.2, 0.0, 0.078, 0.5, 0.12, side * 7.0, suit);
        add(side * 0.065, 0.4, 0.0, 0.112, 0.24, 0.13, side * 5.0, suit);
        add(side * 0.16, 0.62, 0.0, 0.09, 0.32, 0.115, side * 12.0, suit);
        add(side * 0.14, 0.756, 0.0, 0.09, 0.11, 0.13, side * 12.0, suit);
    }
    add(0.0, 0.62, 0.0, 0.25, 0.39, 0.16, 0.0, suit);
    add(0.0, 0.675, 0.09, 0.16, 0.236, 0.14, 0.0, suit);
    add(0.0, 0.72, 0.17, 0.10, 0.018, 0.01, 0.0, light);
    add(-0.09, 0.865, 0.13, 0.012, 0.34, 0.01, 0.0, suit);
}
