//! Lighting Demo - Demonstrates the PBR lighting system.
//!
//! This example showcases the physically-based rendering (PBR) lighting system
//! with various material types and multiple light sources.
//!
//! # Features Demonstrated
//!
//! - PBR materials with different metallic/roughness values
//! - Emissive materials with self-illumination
//! - `DirectionalLight` for sun-like illumination
//! - `PointLight`s with different colors and ranges
//! - `SpotLight` for focused illumination
//! - `AmbientLight` for global fill lighting

#![allow(
    unused_must_use,
    clippy::must_use_candidate,
    clippy::return_self_not_must_use
)]

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Material;

fn main() {
    env_logger::init();
    log::info!("Lighting Demo - PBR Materials and Multiple Light Sources");

    // Create a scene showcasing PBR lighting
    let scene = create_lighting_scene();

    // Use the Game builder to render the scene
    Game::new()
        .title("Lighting Demo - PBR Materials")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene demonstrating various PBR materials and lighting types.
#[allow(clippy::too_many_lines)]
fn create_lighting_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Lighting Demo");

    // ===== CAMERA =====
    // Position camera to view the entire scene
    scene
        .spawn_camera()
        .position(0.0, 4.0, 8.0)
        .looking_at(Vec3::new(0.0, 0.5, 0.0))
        .build();

    // ===== GROUND PLANE =====
    // Gray, non-metallic ground
    let ground_material = Material {
        base_color: Vec4::new(0.3, 0.3, 0.3, 1.0),
        metallic: 0.0,
        roughness: 0.8,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(12.0, 1.0, 12.0)
        .material(&ground_material)
        .build();

    // ===== PBR MATERIAL SPHERES =====

    // Red metallic sphere (metallic=1.0, roughness=0.3)
    let red_metallic = Material {
        base_color: Vec4::new(0.9, 0.1, 0.1, 1.0),
        metallic: 1.0,
        roughness: 0.3,
        ..Default::default()
    };
    scene
        .spawn("Red Metallic Sphere")
        .position(-3.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&red_metallic)
        .build();

    // Blue rough sphere (metallic=0.0, roughness=0.9)
    let blue_rough = Material {
        base_color: Vec4::new(0.1, 0.3, 0.9, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn("Blue Rough Sphere")
        .position(-1.5, 1.0, 0.0)
        .mesh_sphere()
        .material(&blue_rough)
        .build();

    // Gold metallic sphere (metallic=1.0, roughness=0.1)
    let gold_metallic = Material {
        base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
        metallic: 1.0,
        roughness: 0.1,
        ..Default::default()
    };
    scene
        .spawn("Gold Metallic Sphere")
        .position(0.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&gold_metallic)
        .build();

    // Green emissive sphere (self-illuminating glow)
    let green_emissive = Material {
        base_color: Vec4::new(0.1, 0.4, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(0.2, 1.0, 0.3),
        emissive_intensity: 2.0,
        ..Default::default()
    };
    scene
        .spawn("Green Emissive Sphere")
        .position(1.5, 1.0, 0.0)
        .mesh_sphere()
        .material(&green_emissive)
        .build();

    // White plastic sphere (metallic=0.0, roughness=0.5)
    let white_plastic = Material {
        base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("White Plastic Sphere")
        .position(3.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&white_plastic)
        .build();

    // ===== ADDITIONAL MATERIAL VARIATIONS (back row) =====

    // Copper metallic
    let copper = Material {
        base_color: Vec4::new(0.95, 0.64, 0.54, 1.0),
        metallic: 1.0,
        roughness: 0.4,
        ..Default::default()
    };
    scene
        .spawn("Copper Sphere")
        .position(-2.0, 1.0, -2.5)
        .mesh_sphere()
        .material(&copper)
        .build();

    // Brushed aluminum
    let aluminum = Material {
        base_color: Vec4::new(0.91, 0.92, 0.92, 1.0),
        metallic: 1.0,
        roughness: 0.6,
        ..Default::default()
    };
    scene
        .spawn("Aluminum Sphere")
        .position(0.0, 1.0, -2.5)
        .mesh_sphere()
        .material(&aluminum)
        .build();

    // Purple rubber (very rough, non-metallic)
    let purple_rubber = Material {
        base_color: Vec4::new(0.6, 0.2, 0.8, 1.0),
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };
    scene
        .spawn("Purple Rubber Sphere")
        .position(2.0, 1.0, -2.5)
        .mesh_sphere()
        .material(&purple_rubber)
        .build();

    // ===== LIGHTING SETUP =====

    // DirectionalLight (sun-like, from above-right)
    let sun_light = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.95, 0.85), // Warm white sunlight
    )
    .with_intensity(1.2);
    scene
        .spawn("Sun Light")
        .position(0.0, 10.0, 0.0) // Position doesn't affect direction, but useful for visualization
        .component("DirectionalLight", &sun_light)
        .build();

    // PointLight 1 - Red light on the left
    let red_point = PointLight::new(Vec3::new(1.0, 0.3, 0.2), 8.0).with_intensity(1.5);
    scene
        .spawn("Red Point Light")
        .position(-4.0, 2.5, 2.0)
        .component("PointLight", &red_point)
        .build();

    // PointLight 2 - Blue light on the right
    let blue_point = PointLight::new(Vec3::new(0.2, 0.4, 1.0), 8.0).with_intensity(1.5);
    scene
        .spawn("Blue Point Light")
        .position(4.0, 2.5, 2.0)
        .component("PointLight", &blue_point)
        .build();

    // PointLight 3 - White light in the center-back
    let white_point = PointLight::new(Vec3::new(1.0, 1.0, 0.9), 10.0).with_intensity(1.0);
    scene
        .spawn("White Point Light")
        .position(0.0, 3.0, -4.0)
        .component("PointLight", &white_point)
        .build();

    // SpotLight pointing at the gold sphere (center of the scene)
    let spotlight = SpotLight::new(
        Vec3::new(0.0, -1.0, 0.3).normalize(), // Pointing down and slightly forward
        Vec3::new(1.0, 0.9, 0.7),              // Warm spotlight
        12.0,                                  // Range
        PI / 8.0,                              // Outer angle (~22.5 degrees)
    )
    .with_intensity(2.0)
    .with_inner_angle(PI / 12.0); // Inner angle (~15 degrees)
    scene
        .spawn("Spotlight")
        .position(0.0, 5.0, 3.0)
        .component("SpotLight", &spotlight)
        .build();

    // AmbientLight for fill (stored as a resource, but we can add it as a component for spawning)
    let ambient = AmbientLight::new(Vec3::new(0.15, 0.15, 0.2), 0.3); // Slight blue tint
    scene
        .spawn("Ambient Light")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Lighting scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Materials: 8 PBR spheres with varying metallic/roughness values");
    log::info!("Lights: 1 DirectionalLight, 3 PointLights, 1 SpotLight, 1 AmbientLight");

    scene
}
