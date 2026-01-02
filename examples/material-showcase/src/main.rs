//! Material Showcase - Comprehensive PBR Material Demonstration.
//!
//! This example demonstrates the Vibe engine's Physically Based Rendering (PBR)
//! material system with a gallery of materials showing various properties.
//!
//! # Features Demonstrated
//!
//! - **Metallic/Roughness Matrix**: 7x7 grid showing the interaction between
//!   metallic (0.0 to 1.0) and roughness (0.0 to 1.0) parameters
//! - **Real-World Metals**: Gold, silver, copper, iron, aluminum, titanium, chrome
//! - **Dielectric Materials**: Plastic, rubber, ceramic, porcelain, wood, concrete, glass
//! - **Emissive Materials**: Self-illuminating surfaces with various glow colors
//!
//! # Scene Layout
//!
//! The scene is arranged in rows from back to front:
//! - Row 1-7 (back): 7x7 metallic/roughness parameter matrix
//! - Row 8: Real-world metallic materials
//! - Row 9: Dielectric (non-metallic) materials
//! - Row 10 (front): Emissive/glowing materials
//!
//! # Lighting
//!
//! - Main directional light (warm sunlight from above-right)
//! - Fill directional light (cool light from opposite side)
//! - Subtle blue-tinted ambient light

use vibe_engine::prelude::*;
use vibe_engine::renderer::Material;

fn main() {
    env_logger::init();
    log::info!("Material Showcase - PBR Material Gallery");

    let scene = create_material_showcase();

    Game::new()
        .title("Material Showcase - PBR Gallery")
        .window_size(1440, 900)
        .scene_document(scene)
        .run();
}

/// Creates the material showcase scene with various PBR material demonstrations.
#[allow(clippy::too_many_lines)]
fn create_material_showcase() -> SceneDocument {
    let mut scene = SceneDocument::new("Material Showcase");

    // ===== CAMERA =====
    // Position camera to see the full grid (including emissive spheres at z=9)
    scene
        .spawn_camera()
        .position(0.0, 12.0, 18.0)
        .looking_at(Vec3::new(0.0, 0.0, 2.0))
        .build();

    // ===== GROUND PLANE =====
    // Dark ground to make materials stand out
    let ground_material = Material {
        base_color: Vec4::new(0.15, 0.15, 0.15, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, -0.5, 0.0)
        .scale(20.0, 1.0, 20.0)
        .material(ground_material)
        .build();

    // ===== METALLIC/ROUGHNESS MATRIX =====
    // 7x7 grid: X = roughness (0.0 to 1.0), Z = metallic (0.0 to 1.0)
    let grid_size = 7;
    let spacing = 1.4;
    let offset = (grid_size as f32 - 1.0) * spacing / 2.0;

    log::info!(
        "Creating {}x{} metallic/roughness matrix...",
        grid_size,
        grid_size
    );

    for row in 0..grid_size {
        for col in 0..grid_size {
            let metallic = row as f32 / (grid_size - 1) as f32;
            let roughness = col as f32 / (grid_size - 1) as f32;

            let x = col as f32 * spacing - offset;
            let z = row as f32 * spacing - offset - 2.0;

            scene
                .spawn(&format!("M{:.1}_R{:.1}", metallic, roughness))
                .position(x, 0.0, z)
                .uniform_scale(0.5)
                .mesh_sphere()
                .material(Material {
                    base_color: Vec4::new(0.9, 0.9, 0.9, 1.0),
                    metallic,
                    roughness,
                    ..Default::default()
                })
                .build();
        }
    }

    // ===== REAL-WORLD METALLIC MATERIALS =====
    // Row of spheres demonstrating realistic metal appearances
    let real_materials: Vec<(&str, Vec4, f32, f32)> = vec![
        ("Gold", Vec4::new(1.0, 0.84, 0.0, 1.0), 1.0, 0.1),
        ("Silver", Vec4::new(0.95, 0.93, 0.88, 1.0), 1.0, 0.15),
        ("Copper", Vec4::new(0.95, 0.64, 0.54, 1.0), 1.0, 0.2),
        ("Iron", Vec4::new(0.56, 0.57, 0.58, 1.0), 1.0, 0.4),
        ("Aluminum", Vec4::new(0.91, 0.92, 0.92, 1.0), 1.0, 0.5),
        ("Titanium", Vec4::new(0.54, 0.50, 0.47, 1.0), 1.0, 0.35),
        ("Chrome", Vec4::new(0.55, 0.55, 0.55, 1.0), 1.0, 0.05),
    ];

    log::info!(
        "Creating {} real-world metallic materials...",
        real_materials.len()
    );

    for (i, (name, color, metallic, roughness)) in real_materials.iter().enumerate() {
        let x = (i as f32 - 3.0) * spacing;
        scene
            .spawn(*name)
            .position(x, 0.0, 5.0)
            .uniform_scale(0.5)
            .mesh_sphere()
            .material(Material {
                base_color: *color,
                metallic: *metallic,
                roughness: *roughness,
                ..Default::default()
            })
            .build();
    }

    // ===== DIELECTRIC (NON-METALLIC) MATERIALS =====
    // Row of spheres demonstrating non-metallic material appearances
    let dielectric_materials: Vec<(&str, Vec4, f32, f32)> = vec![
        ("Red Plastic", Vec4::new(0.9, 0.1, 0.1, 1.0), 0.0, 0.4),
        ("Blue Rubber", Vec4::new(0.1, 0.2, 0.8, 1.0), 0.0, 0.9),
        ("Green Ceramic", Vec4::new(0.2, 0.7, 0.3, 1.0), 0.0, 0.2),
        (
            "White Porcelain",
            Vec4::new(0.95, 0.95, 0.92, 1.0),
            0.0,
            0.1,
        ),
        ("Wood", Vec4::new(0.6, 0.4, 0.2, 1.0), 0.0, 0.7),
        ("Concrete", Vec4::new(0.5, 0.5, 0.5, 1.0), 0.0, 0.95),
        ("Glass", Vec4::new(0.95, 0.95, 0.95, 1.0), 0.0, 0.05),
    ];

    log::info!(
        "Creating {} dielectric (non-metallic) materials...",
        dielectric_materials.len()
    );

    for (i, (name, color, metallic, roughness)) in dielectric_materials.iter().enumerate() {
        let x = (i as f32 - 3.0) * spacing;
        scene
            .spawn(*name)
            .position(x, 0.0, 7.0)
            .uniform_scale(0.5)
            .mesh_sphere()
            .material(Material {
                base_color: *color,
                metallic: *metallic,
                roughness: *roughness,
                ..Default::default()
            })
            .build();
    }

    // ===== EMISSIVE MATERIALS =====
    // Row of spheres demonstrating self-illuminating materials
    let emissive_colors: Vec<(&str, Vec3)> = vec![
        ("Lava", Vec3::new(3.0, 0.5, 0.1)),
        ("Neon Green", Vec3::new(0.3, 3.0, 0.3)),
        ("Electric Blue", Vec3::new(0.2, 0.5, 4.0)),
        ("Hot Pink", Vec3::new(3.0, 0.2, 2.0)),
        ("Sun Yellow", Vec3::new(4.0, 3.5, 0.5)),
    ];

    log::info!("Creating {} emissive materials...", emissive_colors.len());

    for (i, (name, emissive)) in emissive_colors.iter().enumerate() {
        let x = (i as f32 - 2.0) * spacing;
        scene
            .spawn(*name)
            .position(x, 0.0, 9.0)
            .uniform_scale(0.4)
            .mesh_sphere()
            .material(Material {
                base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
                emissive: *emissive,
                emissive_intensity: 2.0,
                ..Default::default()
            })
            .build();
    }

    // ===== LIGHTING SETUP =====

    // Main directional light (sun-like, from above-right)
    let sun = DirectionalLight::new(
        Vec3::new(-0.3, -1.0, -0.5).normalize(),
        Vec3::new(1.0, 0.98, 0.95),
    )
    .with_intensity(1.5);
    scene
        .spawn("Sun")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &sun)
        .build();

    // Fill light from opposite side (cooler tone)
    let fill = DirectionalLight::new(
        Vec3::new(0.5, -0.5, 0.3).normalize(),
        Vec3::new(0.4, 0.5, 0.6),
    )
    .with_intensity(0.5);
    scene
        .spawn("Fill Light")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &fill)
        .build();

    // Ambient light for fill (slight blue tint)
    let ambient = AmbientLight::new(Vec3::new(0.15, 0.15, 0.2), 0.3);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Material showcase scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Layout:");
    log::info!("  - 7x7 metallic/roughness matrix (49 spheres)");
    log::info!("  - 7 real-world metallic materials");
    log::info!("  - 7 dielectric (non-metallic) materials");
    log::info!("  - 5 emissive materials");
    log::info!("  - 1 ground plane");
    log::info!("  - 3 lights (sun, fill, ambient)");

    scene
}
