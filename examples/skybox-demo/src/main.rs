//! Skybox Demo - Procedural Sky and Environment Demonstration.
//!
//! This example demonstrates skybox rendering and environment effects
//! for physically-based rendering (PBR).
//!
//! # Features Demonstrated
//!
//! - **Procedural sky** - Gradient sky with horizon
//! - **Reflective objects** - Chrome spheres reflecting the sky
//! - **Environment influence** - Sky color affecting scene lighting
//! - **Skybox as background** - Proper depth rendering
//!
//! # Scene Layout
//!
//! - Central chrome sphere showing perfect sky reflection
//! - Gold and copper spheres demonstrating colored metal reflections
//! - Row of spheres with increasing roughness (0.0 to 1.0)
//! - Pillars creating silhouettes against the sky
//! - Reflective dark ground surface

#![allow(unused_must_use)]

use std::f32::consts::TAU;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{AmbientLight, DirectionalLight, Material, Skybox};

fn main() {
    env_logger::init();
    log::info!("Skybox Demo - Procedural Sky and Environment");

    let scene = create_skybox_scene();

    Game::new()
        .title("Skybox Demo")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene demonstrating skybox rendering and reflective materials.
#[allow(clippy::too_many_lines)]
fn create_skybox_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Skybox Demo");

    // ===== CAMERA =====
    // Positioned to see sky and objects
    scene
        .spawn_camera()
        .position(0.0, 2.0, 8.0)
        .looking_at(Vec3::new(0.0, 1.5, 0.0))
        .build();

    // ===== SKYBOX =====
    // Procedural sky with configurable intensity
    let skybox = Skybox::procedural().with_intensity(1.0);
    scene.spawn("Skybox").component("Skybox", &skybox).build();

    // ===== GROUND =====
    // Reflective dark surface to show sky reflection
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .material(&Material {
            base_color: Vec4::new(0.1, 0.1, 0.12, 1.0),
            metallic: 0.8,
            roughness: 0.2,
            ..Default::default()
        })
        .build();

    // ===== REFLECTIVE OBJECTS =====

    // Central chrome sphere (perfect mirror of sky)
    scene
        .spawn("Chrome Sphere")
        .position(0.0, 1.5, 0.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
            metallic: 1.0,
            roughness: 0.0, // Perfect mirror
            ..Default::default()
        })
        .build();

    // Gold sphere (colored reflection)
    scene
        .spawn("Gold Sphere")
        .position(-3.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
            metallic: 1.0,
            roughness: 0.15,
            ..Default::default()
        })
        .build();

    // Copper sphere
    scene
        .spawn("Copper Sphere")
        .position(3.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.64, 0.54, 1.0),
            metallic: 1.0,
            roughness: 0.25,
            ..Default::default()
        })
        .build();

    // ===== ROUGH METAL COMPARISON =====
    // Row of spheres with increasing roughness
    for i in 0u8..5 {
        let i_f32 = f32::from(i);
        let roughness = i_f32 * 0.25;
        let x = (i_f32 - 2.0) * 1.5;

        scene
            .spawn(format!("Rough {i}"))
            .position(x, 1.0, -3.0)
            .scale(0.6, 0.6, 0.6)
            .mesh_sphere()
            .material(&Material {
                base_color: Vec4::new(0.9, 0.9, 0.9, 1.0),
                metallic: 1.0,
                roughness,
                ..Default::default()
            })
            .build();
    }

    // ===== PILLARS (silhouettes against sky) =====
    for i in 0u8..4 {
        let i_f32 = f32::from(i);
        let angle = (i_f32 / 4.0) * TAU;
        let x = angle.cos() * 6.0;
        let z = angle.sin() * 6.0;

        scene
            .spawn(format!("Pillar {i}"))
            .position(x, 2.0, z)
            .scale(0.3, 4.0, 0.3)
            .mesh_cube()
            .material(&Material {
                base_color: Vec4::new(0.4, 0.35, 0.3, 1.0),
                metallic: 0.0,
                roughness: 0.8,
                ..Default::default()
            })
            .build();
    }

    // ===== LIGHTING (matched to sky) =====

    // Sun - warm color like procedural sky
    let sun = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.5).normalize(),
        Vec3::new(1.0, 0.95, 0.85),
    )
    .with_intensity(1.5);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();

    // Sky ambient - slight blue tint from sky
    let ambient = AmbientLight::new(Vec3::new(0.4, 0.5, 0.7), 0.3);
    scene
        .spawn("Sky Ambient")
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Skybox scene: {} entities with procedural sky and reflective objects",
        scene.entities.len()
    );
    log::info!("Central chrome sphere with perfect mirror reflection");
    log::info!("Gold and copper spheres with colored metal reflections");
    log::info!("Row of 5 spheres with roughness 0.0 -> 1.0");
    log::info!("4 pillars creating silhouettes against the sky");

    scene
}
