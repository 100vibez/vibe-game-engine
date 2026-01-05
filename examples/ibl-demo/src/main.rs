//! IBL Demo - Image-Based Lighting Showcase.
//!
//! This example demonstrates Image-Based Lighting (IBL) and environment mapping
//! techniques for physically-based rendering (PBR).
//!
//! # Features Demonstrated
//!
//! - **Skybox** - Procedural sky background providing ambient lighting
//! - **Reflective materials** - Highly metallic spheres showing environment reflections
//! - **Roughness variation** - Row of spheres from mirror (roughness=0) to matte (roughness=1)
//! - **Diffuse IBL** - Non-metallic objects lit by environment
//! - **Metallic variation** - Row showing metallic=0 to metallic=1
//!
//! # Scene Layout
//!
//! - Front row: 5 metallic spheres with varying roughness (0.0 to 1.0)
//! - Back row: 5 spheres with varying metallic values (0.0 to 1.0)
//! - Sides: Gold, copper, and chrome spheres demonstrating colored metals

#![allow(unused_must_use)]

use vibe_engine::prelude::*;
use vibe_engine::renderer::{AmbientLight, Material, Skybox};

fn main() {
    env_logger::init();
    log::info!("IBL Demo - Image-Based Lighting Showcase");

    let scene = create_ibl_scene();

    Game::new()
        .title("IBL Demo - Environment Lighting")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene demonstrating IBL and environment mapping.
fn create_ibl_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("IBL Demo");

    // ===== CAMERA =====
    // Camera positioned to view the material spheres
    scene
        .spawn_camera()
        .position(0.0, 2.0, 8.0)
        .looking_at(Vec3::new(0.0, 1.0, 0.0))
        .build();

    // ===== SKYBOX =====
    // Procedural sky providing environment lighting
    let skybox = Skybox::procedural().with_intensity(1.0);
    scene.spawn("Skybox").component("Skybox", &skybox).build();

    // ===== GROUND PLANE =====
    // Slightly reflective ground surface
    let ground_material = Material {
        base_color: Vec4::new(0.2, 0.2, 0.2, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(15.0, 1.0, 15.0)
        .material(&ground_material)
        .build();

    // ===== ROUGHNESS ROW (front) =====
    // 5 spheres showing roughness from 0.0 to 1.0 (metallic=1.0)
    // This demonstrates how roughness affects environment reflections
    for i in 0..5 {
        let roughness = i as f32 / 4.0;
        let x = (i as f32 - 2.0) * 1.5;

        scene
            .spawn(format!("Metal Roughness {i}"))
            .position(x, 1.0, 2.0)
            .mesh_sphere()
            .material(&Material {
                base_color: Vec4::new(0.95, 0.93, 0.88, 1.0), // Silver
                metallic: 1.0,
                roughness,
                ..Default::default()
            })
            .build();
    }

    // ===== METALLIC ROW (back) =====
    // 5 spheres showing metallic from 0.0 to 1.0 (roughness=0.3)
    // This demonstrates the difference between dielectric and metallic surfaces
    for i in 0..5 {
        let metallic = i as f32 / 4.0;
        let x = (i as f32 - 2.0) * 1.5;

        scene
            .spawn(format!("Metallic {i}"))
            .position(x, 1.0, -1.0)
            .mesh_sphere()
            .material(&Material {
                base_color: Vec4::new(0.8, 0.1, 0.1, 1.0), // Red
                metallic,
                roughness: 0.3,
                ..Default::default()
            })
            .build();
    }

    // ===== COLORED METALS (sides) =====

    // Gold sphere - warm metallic color
    scene
        .spawn("Gold Sphere")
        .position(-4.0, 1.0, 0.5)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
            metallic: 1.0,
            roughness: 0.1,
            ..Default::default()
        })
        .build();

    // Copper sphere - reddish metallic color
    scene
        .spawn("Copper Sphere")
        .position(4.0, 1.0, 0.5)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.64, 0.54, 1.0),
            metallic: 1.0,
            roughness: 0.2,
            ..Default::default()
        })
        .build();

    // Chrome sphere - perfect mirror reflection
    scene
        .spawn("Chrome Sphere")
        .position(0.0, 2.5, 0.5)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
            metallic: 1.0,
            roughness: 0.0, // Perfect mirror
            ..Default::default()
        })
        .build();

    // ===== AMBIENT LIGHT =====
    // Low ambient light for fill (IBL provides most lighting)
    let ambient = AmbientLight::new(Vec3::new(0.1, 0.1, 0.15), 0.2);
    scene
        .spawn("Ambient")
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "IBL scene: {} entities demonstrating environment reflections",
        scene.entities.len()
    );
    log::info!("Front row: 5 metallic spheres with roughness 0.0 -> 1.0");
    log::info!("Back row: 5 spheres with metallic 0.0 -> 1.0");
    log::info!("Special: Gold, Copper, and Chrome spheres");

    scene
}
