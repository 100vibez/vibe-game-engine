//! Shadow Demo - Demonstrates shadow mapping techniques.
//!
//! This example showcases shadow mapping with directional light casting
//! shadows across various objects in the scene.
//!
//! # Features Demonstrated
//!
//! - `DirectionalLight` shadows (sun casting shadows)
//! - Multiple shadow-casting objects (cubes, spheres at different heights)
//! - Shadow receivers (large ground plane)
//! - Dynamic objects (positioned for shadow movement visualization)
//! - Shadow quality at varying distances from the light source

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{LampShadows, Material, QualityTier, SunShadows};

fn main() {
    env_logger::init();
    log::info!("Shadow Demo - Shadow Mapping Showcase");

    let scene = create_shadow_scene();
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..Default::default()
    };

    Game::new()
        .title("Shadow Demo")
        .window_size(1280, 720)
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}

/// Creates a scene demonstrating shadow mapping with various objects.
#[allow(clippy::too_many_lines)]
fn create_shadow_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Shadow Demo");

    // ===== CAMERA =====
    // Position camera to view shadows well
    scene
        .spawn_camera()
        .position(8.0, 6.0, 8.0)
        .looking_at(Vec3::ZERO)
        .build();

    // ===== GROUND PLANE (Shadow Receiver) =====
    // Large ground plane to receive shadows
    let ground_material = Material {
        base_color: Vec4::new(0.4, 0.4, 0.4, 1.0),
        metallic: 0.0,
        roughness: 0.8,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .material(ground_material)
        .build();

    // ===== PILLAR ARRANGEMENT (Shadow Casters) =====
    // Create pillars in a circular arrangement to show shadow angles
    let pillar_material = Material {
        base_color: Vec4::new(0.8, 0.7, 0.6, 1.0),
        metallic: 0.1,
        roughness: 0.7,
        ..Default::default()
    };
    for i in 0..4 {
        let angle = (i as f32) * PI / 2.0;
        let x = angle.cos() * 3.0;
        let z = angle.sin() * 3.0;

        scene
            .spawn(format!("Pillar {}", i + 1))
            .position(x, 1.5, z)
            .scale(0.5, 3.0, 0.5)
            .mesh_cube()
            .material(pillar_material.clone())
            .build();
    }

    // ===== FLOATING CUBE (Shadow at Different Heights) =====
    // Shows shadow at different distances from the ground
    let floating_material = Material {
        base_color: Vec4::new(0.9, 0.2, 0.2, 1.0),
        metallic: 0.3,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("Floating Cube")
        .position(0.0, 3.0, 0.0)
        .mesh_cube()
        .material(floating_material)
        .build();

    // ===== ARCHWAY STRUCTURE (Complex Shadow Patterns) =====
    let arch_material = Material {
        base_color: Vec4::new(0.6, 0.6, 0.7, 1.0),
        metallic: 0.2,
        roughness: 0.6,
        ..Default::default()
    };

    // Left pillar of the arch
    scene
        .spawn("Arch Left")
        .position(-2.0, 1.0, -4.0)
        .scale(0.4, 2.0, 0.4)
        .mesh_cube()
        .material(arch_material.clone())
        .build();

    // Right pillar of the arch
    scene
        .spawn("Arch Right")
        .position(2.0, 1.0, -4.0)
        .scale(0.4, 2.0, 0.4)
        .mesh_cube()
        .material(arch_material.clone())
        .build();

    // Top beam of the arch
    scene
        .spawn("Arch Top")
        .position(0.0, 2.2, -4.0)
        .scale(2.4, 0.2, 0.4)
        .mesh_cube()
        .material(arch_material)
        .build();

    // ===== SPHERE (Soft Shadow Edges) =====
    // Spheres create interesting curved shadow patterns
    let sphere_material = Material {
        base_color: Vec4::new(0.2, 0.6, 0.9, 1.0),
        metallic: 0.3,
        roughness: 0.4,
        ..Default::default()
    };
    scene
        .spawn("Shadow Sphere")
        .position(-3.0, 0.5, 2.0)
        .mesh_sphere()
        .material(sphere_material)
        .build();

    // ===== ADDITIONAL SHADOW CASTERS =====

    // Tall tower (long shadow)
    let tower_material = Material {
        base_color: Vec4::new(0.7, 0.5, 0.3, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn("Tower")
        .position(5.0, 2.5, -2.0)
        .scale(0.6, 5.0, 0.6)
        .mesh_cube()
        .material(tower_material)
        .build();

    // Small cubes scattered (multiple small shadows)
    // Raised off ground to demonstrate shadow casting
    let small_cube_material = Material {
        base_color: Vec4::new(0.5, 0.8, 0.4, 1.0),
        metallic: 0.1,
        roughness: 0.7,
        ..Default::default()
    };
    for i in 0..3 {
        let x = -4.0 + (i as f32) * 0.8;
        let height = 1.0 + (i as f32) * 0.5; // Floating at different heights
        scene
            .spawn(format!("Small Cube {}", i + 1))
            .position(x, height, 4.0)
            .scale(0.5, 0.6, 0.5)
            .mesh_cube()
            .material(small_cube_material.clone())
            .build();
    }

    // Floating spheres at varying heights (shadow distance demonstration)
    let floating_sphere_material = Material {
        base_color: Vec4::new(0.9, 0.7, 0.2, 1.0),
        metallic: 0.5,
        roughness: 0.3,
        ..Default::default()
    };
    for (i, height) in [1.0, 2.0, 3.5].iter().enumerate() {
        scene
            .spawn(format!("Floating Sphere {}", i + 1))
            .position(4.0, *height, 3.0 - (i as f32))
            .scale(0.4, 0.4, 0.4)
            .mesh_sphere()
            .material(floating_sphere_material.clone())
            .build();
    }

    // ===== LIGHTING SETUP =====

    // DirectionalLight (sun) - angled to create interesting shadows
    // The direction is from the light source towards the scene
    //
    // Shadow settings are now configurable per-light:
    // - shadow_resolution: Higher = sharper shadows, more VRAM (512, 1024, 2048, 4096)
    // - shadow_bias: Prevents shadow acne (0.001 - 0.01)
    // - shadow_distance: How far shadows extend from origin (affects quality)
    let sun_light = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.98, 0.9), // Warm sunlight color
    )
    .with_intensity(1.5)
    .with_shadows(true)
    .with_shadow_resolution(2048) // High quality shadow map
    .with_shadow_bias(0.002) // Small bias to prevent acne
    .with_shadow_distance(25.0); // Tight bounds for this scene
    scene
        .spawn("Sun")
        .position(10.0, 20.0, 10.0)
        .component("DirectionalLight", &sun_light)
        .build();

    // AmbientLight for fill (prevents pitch-black shadows)
    let ambient = AmbientLight::new(Vec3::new(0.2, 0.25, 0.3), 0.3);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Shadow scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Scene includes:");
    log::info!("  - Ground plane (shadow receiver)");
    log::info!("  - 4 pillars in circular arrangement");
    log::info!("  - Archway structure (complex shadows)");
    log::info!("  - Floating objects at various heights");
    log::info!("  - Tower for long shadow demonstration");
    log::info!("  - Directional light for sun-like shadows");

    scene
}
