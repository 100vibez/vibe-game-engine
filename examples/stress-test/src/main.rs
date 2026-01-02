//! Stress Test - Rendering Performance Benchmark.
//!
//! This example stress-tests the Vibe engine's rendering pipeline with:
//!
//! - **Many objects**: 400 cubes and spheres in a 20x20 grid
//! - **Many lights**: 64 point lights, 16 spot lights, 4 directional lights
//! - **Complex materials**: Various PBR materials with different metallic/roughness values
//! - **Draw call batching**: Tests the renderer's ability to handle many draw calls
//!
//! # Scene Layout
//!
//! - Ground plane at y=0
//! - 20x20 grid of alternating cubes and spheres
//! - 8x8 grid of colorful point lights above the objects
//! - 16 spot lights arranged in a circle around the perimeter
//! - 4 directional lights from different angles
//! - Ambient light for fill
//!
//! # Performance Notes
//!
//! This stress test helps identify bottlenecks in:
//! - Draw call overhead
//! - Light calculation performance
//! - Material binding overhead
//! - GPU vertex processing

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Material;

fn main() {
    env_logger::init();
    log::info!("Stress Test - Rendering Performance Benchmark");

    let scene = create_stress_scene();

    Game::new()
        .title("Stress Test - Performance Benchmark")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a stress test scene with many objects and lights.
#[allow(clippy::too_many_lines)]
fn create_stress_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Stress Test");

    // ===== CAMERA =====
    scene
        .spawn_camera()
        .position(0.0, 15.0, 25.0)
        .looking_at(Vec3::ZERO)
        .build();

    // ===== GROUND PLANE =====
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(50.0, 1.0, 50.0)
        .material(Material {
            base_color: Vec4::new(0.25, 0.25, 0.25, 1.0),
            roughness: 0.8,
            ..Default::default()
        })
        .build();

    // ===== OBJECT GRID (400 objects) =====
    let grid_size = 20;
    let spacing = 2.0;
    let offset = (grid_size as f32 - 1.0) * spacing / 2.0;
    let mut obj_count = 0;

    for row in 0..grid_size {
        for col in 0..grid_size {
            let x = col as f32 * spacing - offset;
            let z = row as f32 * spacing - offset;

            // Alternate between cubes and spheres
            let is_sphere = (row + col) % 2 == 0;

            // Vary colors based on position
            let r = (col as f32) / (grid_size as f32);
            let g = 0.5;
            let b = (row as f32) / (grid_size as f32);

            // Vary metallic/roughness
            let metallic = if (row + col) % 4 < 2 { 1.0 } else { 0.0 };
            let roughness = ((row * col) % 10) as f32 / 10.0;

            let material = Material {
                base_color: Vec4::new(r, g, b, 1.0),
                metallic,
                roughness,
                ..Default::default()
            };

            if is_sphere {
                scene
                    .spawn(&format!("Sphere_{}", obj_count))
                    .position(x, 0.5, z)
                    .uniform_scale(0.4)
                    .mesh_sphere()
                    .material(material)
                    .build();
            } else {
                scene
                    .spawn(&format!("Cube_{}", obj_count))
                    .position(x, 0.5, z)
                    .uniform_scale(0.4)
                    .mesh_cube()
                    .material(material)
                    .build();
            }
            obj_count += 1;
        }
    }

    // ===== POINT LIGHTS (64 max) =====
    // Arrange in a grid above the objects
    let light_grid = 8; // 8x8 = 64 lights
    let light_spacing = 5.0;
    let light_offset = (light_grid as f32 - 1.0) * light_spacing / 2.0;
    let mut light_count = 0;

    for row in 0..light_grid {
        for col in 0..light_grid {
            let x = col as f32 * light_spacing - light_offset;
            let z = row as f32 * light_spacing - light_offset;

            // Colorful lights
            let hue = (row * light_grid + col) as f32 / (light_grid * light_grid) as f32;
            let (r, g, b) = hue_to_rgb(hue);

            let point = PointLight::new(Vec3::new(r, g, b), 8.0).with_intensity(0.8);

            scene
                .spawn(&format!("PointLight_{}", light_count))
                .position(x, 3.0, z)
                .component("PointLight", &point)
                .build();

            light_count += 1;
        }
    }

    // ===== SPOT LIGHTS (16 around the perimeter) =====
    for i in 0..16 {
        let angle = (i as f32 / 16.0) * 2.0 * PI;
        let x = angle.cos() * 20.0;
        let z = angle.sin() * 20.0;

        let dir = Vec3::new(-x, -5.0, -z).normalize();
        let hue = i as f32 / 16.0;
        let (r, g, b) = hue_to_rgb(hue);

        let spot = SpotLight::new(dir, Vec3::new(r, g, b), 25.0, PI / 6.0).with_intensity(1.5);

        scene
            .spawn(&format!("SpotLight_{}", i))
            .position(x, 8.0, z)
            .component("SpotLight", &spot)
            .build();
    }

    // ===== DIRECTIONAL LIGHTS (4 from different angles) =====
    let directions = [
        Vec3::new(-1.0, -1.0, -1.0),
        Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(-1.0, -1.0, 1.0),
        Vec3::new(1.0, -1.0, 1.0),
    ];
    let colors = [
        Vec3::new(1.0, 0.9, 0.8),
        Vec3::new(0.8, 0.9, 1.0),
        Vec3::new(0.9, 1.0, 0.8),
        Vec3::new(0.8, 0.8, 1.0),
    ];

    for (i, (dir, color)) in directions.iter().zip(colors.iter()).enumerate() {
        let light = DirectionalLight::new(dir.normalize(), *color).with_intensity(0.3);
        scene
            .spawn(&format!("DirLight_{}", i))
            .position(0.0, 10.0, 0.0)
            .component("DirectionalLight", &light)
            .build();
    }

    // ===== AMBIENT LIGHT =====
    let ambient = AmbientLight::new(Vec3::new(0.1, 0.1, 0.12), 0.2);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Stress test scene created with {} objects, {} point lights, 16 spot lights, 4 directional lights",
        obj_count,
        light_count
    );
    log::info!("Total entities: {}", scene.entities.len());

    scene
}

/// Convert hue (0-1) to RGB.
///
/// Uses a simple HSV to RGB conversion with S=1.0 and V=1.0.
fn hue_to_rgb(h: f32) -> (f32, f32, f32) {
    let h = h * 6.0;
    let i = h.floor();
    let f = h - i;

    let (r, g, b) = match i as i32 % 6 {
        0 => (1.0, f, 0.0),
        1 => (1.0 - f, 1.0, 0.0),
        2 => (0.0, 1.0, f),
        3 => (0.0, 1.0 - f, 1.0),
        4 => (f, 0.0, 1.0),
        _ => (1.0, 0.0, 1.0 - f),
    };
    (r, g, b)
}
