//! Normal Mapping Demo - Surface Detail Without Extra Geometry.
//!
//! This example demonstrates how normal mapping adds realistic surface detail
//! to objects without requiring additional geometry. Normal maps perturb the
//! surface normals used in lighting calculations, creating the illusion of
//! bumps, grooves, and other surface features.
//!
//! # Features Demonstrated
//!
//! - **Comparison objects** - Side-by-side flat vs normal-mapped surfaces
//! - **Different surfaces** - Brick, stone, metal panel, and tile patterns
//! - **Lighting interaction** - How normal maps respond to different light angles
//! - **Normal scale variations** - Shows effect of `normal_scale` from 0.0 to 2.0
//!
//! # Scene Layout
//!
//! - Left: Flat surface (`normal_scale` = 0.0, no detail)
//! - Right: Normal-mapped surface (`normal_scale` = 1.0, full detail)
//! - Back wall: Various material types with normal mapping
//! - Front row: Spheres with varying `normal_scale` values

#![allow(unused_must_use)]

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Material;

fn main() {
    env_logger::init();
    log::info!("Normal Mapping Demo - Surface Detail Without Extra Geometry");

    let scene = create_normal_demo();

    Game::new()
        .title("Normal Mapping Demo")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene demonstrating normal mapping with various surfaces and scales.
#[allow(clippy::too_many_lines)]
fn create_normal_demo() -> SceneDocument {
    let mut scene = SceneDocument::new("Normal Mapping Demo");

    // ===== CAMERA =====
    scene
        .spawn_camera()
        .position(0.0, 3.0, 6.0)
        .looking_at(Vec3::new(0.0, 1.0, 0.0))
        .build();

    // ===== GROUND PLANE =====
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(12.0, 1.0, 12.0)
        .material(&Material {
            base_color: Vec4::new(0.3, 0.3, 0.3, 1.0),
            roughness: 0.8,
            ..Default::default()
        })
        .build();

    // ===== FLAT VS NORMAL-MAPPED COMPARISON =====
    // These demonstrate the dramatic difference normal mapping makes.
    // Using actual rock textures from assets/textures/

    // Left: Rock with color texture but NO normal map (flat shading)
    scene
        .spawn("Flat Rock")
        .position(-2.0, 1.0, 0.0)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0), // White (texture provides color)
            metallic: 0.0,
            roughness: 0.8,
            normal_scale: 1.0,
            base_color_texture: Some("assets/textures/Rock051_1K-PNG_Color.png".to_string()),
            // No normal_texture - flat shading
            ..Default::default()
        })
        .build();

    // Right: Rock with color AND normal map (detailed surface)
    scene
        .spawn("Normal-Mapped Rock")
        .position(2.0, 1.0, 0.0)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0), // White (texture provides color)
            metallic: 0.0,
            roughness: 0.8,
            normal_scale: 1.0, // Full normal mapping
            base_color_texture: Some("assets/textures/Rock051_1K-PNG_Color.png".to_string()),
            normal_texture: Some("assets/textures/Rock051_1K-PNG_NormalGL.png".to_string()),
            ..Default::default()
        })
        .build();

    // ===== VARIOUS MATERIAL TYPES WITH NORMALS =====
    // Different surface types showing how normal_scale affects various materials

    // Stone wall with rock texture and normal map
    scene
        .spawn("Stone Wall")
        .position(-3.0, 1.5, -3.0)
        .scale(2.0, 3.0, 0.2)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.9,
            normal_scale: 1.5, // Strong normals for stone texture
            base_color_texture: Some("assets/textures/Rock051_1K-PNG_Color.png".to_string()),
            normal_texture: Some("assets/textures/Rock051_1K-PNG_NormalGL.png".to_string()),
            ..Default::default()
        })
        .build();

    // Wood panel with wood texture and normal map
    scene
        .spawn("Wood Panel")
        .position(0.0, 1.5, -3.0)
        .scale(2.0, 3.0, 0.2)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.6,
            normal_scale: 1.0, // Medium normals for wood grain
            base_color_texture: Some("assets/textures/Wood051_1K-PNG_Color.png".to_string()),
            normal_texture: Some("assets/textures/Wood051_1K-PNG_NormalGL.png".to_string()),
            ..Default::default()
        })
        .build();

    // Tile floor section (ceramic, no texture)
    scene
        .spawn("Tile Floor")
        .position(3.0, 0.02, -3.0)
        .scale(2.0, 0.04, 2.0)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(0.85, 0.82, 0.78, 1.0),
            metallic: 0.0,
            roughness: 0.2,
            normal_scale: 0.8, // Medium normals for tile pattern
            ..Default::default()
        })
        .build();

    // ===== SPHERES WITH DIFFERENT NORMAL SCALES =====
    // Shows how normal_scale affects the intensity of surface detail
    let normal_scales = [0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0];
    log::info!(
        "Creating {} spheres with varying normal_scale values...",
        normal_scales.len()
    );

    #[allow(clippy::cast_precision_loss)]
    for (i, scale) in normal_scales.iter().enumerate() {
        let x = (i as f32 - 3.0) * 1.2;
        scene
            .spawn(format!("Normal Scale {scale:.2}"))
            .position(x, 0.6, 3.0)
            .scale(0.5, 0.5, 0.5)
            .mesh_sphere()
            .material(&Material {
                base_color: Vec4::new(0.6, 0.55, 0.5, 1.0),
                metallic: 0.0,
                roughness: 0.5,
                normal_scale: *scale,
                ..Default::default()
            })
            .build();
    }

    // ===== ADDITIONAL COMPARISON - METALLIC SURFACES =====
    // Normal mapping on metallic vs dielectric materials

    // Metallic sphere without normal detail
    scene
        .spawn("Metal Flat")
        .position(-3.0, 1.0, 1.5)
        .scale(0.6, 0.6, 0.6)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.64, 0.54, 1.0), // Copper color
            metallic: 1.0,
            roughness: 0.2,
            normal_scale: 0.0, // Flat
            ..Default::default()
        })
        .build();

    // Metallic sphere with normal detail
    scene
        .spawn("Metal Detailed")
        .position(-1.5, 1.0, 1.5)
        .scale(0.6, 0.6, 0.6)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.64, 0.54, 1.0), // Same copper color
            metallic: 1.0,
            roughness: 0.2,
            normal_scale: 1.0, // Full normal mapping
            ..Default::default()
        })
        .build();

    // Rough material without normal detail
    scene
        .spawn("Rough Flat")
        .position(1.5, 1.0, 1.5)
        .scale(0.6, 0.6, 0.6)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.4, 0.35, 0.3, 1.0), // Clay color
            metallic: 0.0,
            roughness: 0.95,
            normal_scale: 0.0, // Flat
            ..Default::default()
        })
        .build();

    // Rough material with normal detail
    scene
        .spawn("Rough Detailed")
        .position(3.0, 1.0, 1.5)
        .scale(0.6, 0.6, 0.6)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.4, 0.35, 0.3, 1.0), // Same clay color
            metallic: 0.0,
            roughness: 0.95,
            normal_scale: 1.0, // Full normal mapping
            ..Default::default()
        })
        .build();

    // ===== LIGHTING SETUP =====
    // Multiple lights to show normal map response from different angles

    // Key light (main directional light to show normal response)
    let key_light = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.95, 0.9), // Warm white
    )
    .with_intensity(1.5);
    scene
        .spawn("Key Light")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &key_light)
        .build();

    // Point light (closer, to emphasize normal detail)
    let point = PointLight::new(Vec3::new(1.0, 0.9, 0.8), 10.0).with_intensity(2.0);
    scene
        .spawn("Point Light")
        .position(0.0, 3.0, 2.0)
        .component("PointLight", &point)
        .build();

    // Fill light from opposite side (cooler tone)
    let fill = DirectionalLight::new(
        Vec3::new(0.5, -0.5, 0.3).normalize(),
        Vec3::new(0.4, 0.5, 0.6), // Cool blue fill
    )
    .with_intensity(0.4);
    scene
        .spawn("Fill Light")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &fill)
        .build();

    // Spot light to highlight the comparison cubes
    let spotlight = SpotLight::new(
        Vec3::new(0.0, -1.0, 0.2).normalize(), // Pointing down
        Vec3::new(1.0, 0.95, 0.85),            // Warm white
        15.0,                                  // Range
        PI / 6.0,                              // Outer angle (~30 degrees)
    )
    .with_intensity(1.5)
    .with_inner_angle(PI / 10.0); // Inner angle (~18 degrees)
    scene
        .spawn("Spotlight")
        .position(0.0, 5.0, 1.0)
        .component("SpotLight", &spotlight)
        .build();

    // Ambient light for fill
    let ambient = AmbientLight::new(Vec3::new(0.1, 0.12, 0.15), 0.25);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Normal mapping demo scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Layout:");
    log::info!("  - Comparison cubes: flat (left) vs normal-mapped (right)");
    log::info!("  - Back wall: stone, metal panel, and tile surfaces");
    log::info!("  - Front row: 7 spheres with normal_scale 0.0 to 2.0");
    log::info!("  - Middle row: metallic and rough material comparisons");
    log::info!("  - Lights: 2 directional, 1 point, 1 spot, 1 ambient");
    log::info!("");
    log::info!("Normal scale values demonstrate intensity of surface detail:");
    log::info!("  0.0  = Flat (no normal perturbation)");
    log::info!("  0.5  = Subtle detail");
    log::info!("  1.0  = Standard/full effect");
    log::info!("  1.5+ = Exaggerated detail");

    scene
}
