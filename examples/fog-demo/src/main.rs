//! Fog Demo - Demonstrates the atmospheric fog system.
//!
//! This example showcases the fog rendering system with various fog modes
//! and height-based fog effects.
//!
//! # Features Demonstrated
//!
//! - Exponential squared fog with configurable density
//! - Height-based fog for ground mist effects
//! - Objects at various distances to show fog falloff
//! - Tall structures to demonstrate height fog

use vibe_engine::prelude::*;
use vibe_engine::renderer::{FogMode, FogSettings, Material};

fn main() {
    env_logger::init();
    log::info!("Fog Demo - Atmospheric Effects");

    // Create a scene showcasing fog effects
    let scene = create_fog_scene();

    // Use the Game builder to render the scene
    Game::new()
        .title("Fog Demo - Atmospheric Effects")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene demonstrating fog effects with objects at various distances.
#[allow(clippy::too_many_lines)]
fn create_fog_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Fog Demo");

    // ===== CAMERA =====
    // Position camera to view objects at various distances
    scene
        .spawn_camera()
        .position(0.0, 3.0, 15.0)
        .looking_at(Vec3::new(0.0, 1.0, -20.0))
        .build();

    // ===== GROUND PLANE =====
    // Large ground plane to show fog rolling across terrain
    let ground_material = Material {
        base_color: Vec4::new(0.25, 0.35, 0.2, 1.0), // Grass-like green
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(100.0, 1.0, 100.0)
        .material(ground_material)
        .build();

    // ===== OBJECTS AT VARIOUS DISTANCES =====
    // Create rows of objects at different distances to show fog falloff

    // Material for objects
    let red_material = Material {
        base_color: Vec4::new(0.8, 0.2, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };

    let blue_material = Material {
        base_color: Vec4::new(0.1, 0.3, 0.8, 1.0),
        metallic: 0.3,
        roughness: 0.4,
        ..Default::default()
    };

    let gold_material = Material {
        base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
        metallic: 1.0,
        roughness: 0.2,
        ..Default::default()
    };

    let white_material = Material {
        base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };

    // Row 1: Near objects (z = 5)
    for i in -3..=3 {
        let x = i as f32 * 4.0;
        let material = if i % 2 == 0 {
            red_material.clone()
        } else {
            blue_material.clone()
        };
        scene
            .spawn(format!("Near Sphere {i}"))
            .position(x, 1.0, 5.0)
            .mesh_sphere()
            .material(material)
            .build();
    }

    // Row 2: Medium distance objects (z = -10)
    for i in -4..=4 {
        let x = i as f32 * 4.0;
        let material = if i % 2 == 0 {
            gold_material.clone()
        } else {
            white_material.clone()
        };
        scene
            .spawn(format!("Medium Sphere {i}"))
            .position(x, 1.0, -10.0)
            .mesh_sphere()
            .material(material)
            .build();
    }

    // Row 3: Far objects (z = -25)
    for i in -5..=5 {
        let x = i as f32 * 4.0;
        let material = if i % 2 == 0 {
            blue_material.clone()
        } else {
            red_material.clone()
        };
        scene
            .spawn(format!("Far Sphere {i}"))
            .position(x, 1.0, -25.0)
            .mesh_sphere()
            .material(material)
            .build();
    }

    // Row 4: Very far objects (z = -40)
    for i in -6..=6 {
        let x = i as f32 * 4.0;
        scene
            .spawn(format!("Very Far Sphere {i}"))
            .position(x, 1.0, -40.0)
            .mesh_sphere()
            .material(white_material.clone())
            .build();
    }

    // Cubes at various heights to demonstrate height fog
    let tall_material = Material {
        base_color: Vec4::new(0.6, 0.4, 0.3, 1.0), // Brown
        metallic: 0.0,
        roughness: 0.7,
        ..Default::default()
    };

    // Left column
    scene
        .spawn("Left Column")
        .position(-12.0, 4.0, 0.0)
        .scale(2.0, 8.0, 2.0)
        .mesh_cube()
        .material(tall_material.clone())
        .build();

    // Right column
    scene
        .spawn("Right Column")
        .position(12.0, 4.0, 0.0)
        .scale(2.0, 8.0, 2.0)
        .mesh_cube()
        .material(tall_material.clone())
        .build();

    // Center archway
    scene
        .spawn("Center Arch Left")
        .position(-3.0, 3.0, -5.0)
        .scale(1.5, 6.0, 1.5)
        .mesh_cube()
        .material(tall_material.clone())
        .build();

    scene
        .spawn("Center Arch Right")
        .position(3.0, 3.0, -5.0)
        .scale(1.5, 6.0, 1.5)
        .mesh_cube()
        .material(tall_material.clone())
        .build();

    scene
        .spawn("Center Arch Top")
        .position(0.0, 6.5, -5.0)
        .scale(7.5, 1.0, 1.5)
        .mesh_cube()
        .material(tall_material)
        .build();

    // ===== LIGHTING =====

    // Main directional light (sun)
    let sun_light = DirectionalLight::new(
        Vec3::new(-0.3, -1.0, -0.5).normalize(),
        Vec3::new(1.0, 0.95, 0.85),
    )
    .with_intensity(1.5);
    scene
        .spawn("Sun Light")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &sun_light)
        .build();

    // Ambient light
    let ambient = AmbientLight::new(Vec3::new(0.4, 0.45, 0.5), 0.4);
    scene
        .spawn("Ambient Light")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    // ===== FOG SETTINGS =====
    // Exponential squared fog with height falloff
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::ExponentialSquared,
        color: [0.6, 0.65, 0.75], // Blue-gray fog
        density: 0.015,
        start: 10.0, // For linear mode
        end: 60.0,   // For linear mode
        height_falloff: 0.05,
        base_height: 0.0,
        // The colour of the fog itself: the lights of this scene are not in physical units.
        lit: false,
        ..FogSettings::default()
    };
    scene.spawn("Fog").component("FogSettings", &fog).build();

    // ===== SKYBOX =====
    // Add a skybox for proper atmospheric rendering
    use vibe_engine::renderer::Skybox;
    let skybox = Skybox::default();
    scene.spawn("Skybox").component("Skybox", &skybox).build();

    log::info!("Fog scene created with {} entities", scene.entities.len());
    log::info!("Fog settings: ExponentialSquared, density=0.015, height_falloff=0.05");
    log::info!("Objects at distances: 5m, 10m, 25m, 40m to show fog falloff");

    scene
}
