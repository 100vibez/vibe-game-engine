//! All Features Demo - Comprehensive Vibe Engine Rendering Showcase.
//!
//! This example demonstrates ALL rendering features of the Vibe engine in a
//! museum-style scene with different "exhibits" showcasing various capabilities.
//!
//! # Features Demonstrated
//!
//! - **PBR Materials** - Metallic/roughness variations, real-world metals, dielectrics
//! - **Multiple Light Types** - Directional (sun), point lights, spot lights, ambient
//! - **Shadows** - Directional light shadow mapping
//! - **Emissive/Bloom** - Self-illuminating materials with HDR bloom effects
//! - **Skybox** - Procedural sky providing environment reflections
//! - **Normal Mapping** - Surface detail through `normal_scale` variations
//! - **SSAO** - Screen-space ambient occlusion with corner/crevice geometry
//! - **FXAA** - Anti-aliasing test with high-contrast edges
//!
//! # Scene Layout
//!
//! The scene is organized as a museum with distinct exhibit areas:
//!
//! - **Left Area (Material Gallery)**: Metallic and dielectric material spheres
//! - **Center (Sculptural Piece)**: Multi-lit central display with various materials
//! - **Right Area (Architecture)**: Walls, corners, and crevices for SSAO demonstration
//! - **Background**: Reflective chrome spheres against the skybox
//! - **Foreground**: Emissive light sources for bloom testing
//! - **FXAA Test Zone**: High-contrast pillars for anti-aliasing evaluation
//!
//! # Lighting Setup
//!
//! - 1 Main directional light (sun with shadows)
//! - 4 Colored point lights
//! - 2 Spot lights highlighting key objects
//! - 1 Ambient light for fill

use std::f32::consts::{PI, TAU};
use vibe_engine::advanced::math::EulerRot;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{Bloom, ContactShadows, Exposure, IndirectLight, LampShadows};
use vibe_engine::renderer::{Material, Occlusion, QualityTier, Reflections, Skybox};
use vibe_engine::renderer::{Smoothing, SunShadows};

/// What gold reflects (linear). Without any blue, it would mirror a blue sky as green.
const GOLD: Vec4 = Vec4::new(1.0, 0.77, 0.34, 1.0);

fn main() {
    env_logger::init();
    log::info!("===========================================");
    log::info!("  ALL FEATURES DEMO - Vibe Engine Showcase");
    log::info!("===========================================");
    log::info!("");
    log::info!("Features demonstrated:");
    log::info!("  - PBR Materials (metallic, roughness, dielectrics)");
    log::info!("  - Multiple light types (directional, point, spot, ambient)");
    log::info!("  - Shadow mapping from directional light");
    log::info!("  - Emissive materials with bloom");
    log::info!("  - Procedural skybox with reflections");
    log::info!("  - Normal mapping with various scales");
    log::info!("  - SSAO-friendly geometry (corners, crevices)");
    log::info!("  - FXAA test (high-contrast edges)");
    log::info!("");

    let scene = create_museum_scene();
    let mut config = RenderConfig::default();
    config.sun_shadows = SunShadows::of(QualityTier::High);
    config.lamp_shadows = LampShadows::of(QualityTier::High);
    config.contact_shadows = ContactShadows::ScreenSpace(Default::default());
    config.occlusion = Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings());
    config.indirect_light = IndirectLight::Probes;
    config.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
    config.bloom = Bloom::Glow(Default::default());
    config.exposure = Exposure::Adapting(Default::default());
    config.smoothing = Smoothing::Temporal;

    Game::new()
        .title("All Features Demo - Vibe Engine Showcase")
        .window_size(1600, 900)
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}

/// Creates the comprehensive museum-style showcase scene.
#[allow(clippy::too_many_lines)]
fn create_museum_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("All Features Demo");

    // ===== CAMERA =====
    // Position camera to view the entire museum scene
    scene
        .spawn_camera()
        .position(0.0, 6.0, 16.0)
        .looking_at(Vec3::new(0.0, 2.0, 0.0))
        .build();

    // ===== SKYBOX =====
    // Procedural sky providing environment reflections and background
    let skybox = Skybox::procedural().with_intensity(1.0);
    scene.spawn("Skybox").component("Skybox", &skybox).build();

    // ===== GROUND PLANE =====
    // Large museum floor with slight reflectivity
    let floor_material = Material {
        base_color: Vec4::new(0.25, 0.25, 0.28, 1.0),
        metallic: 0.1,
        roughness: 0.6,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(30.0, 1.0, 30.0)
        .material(floor_material)
        .build();

    // =========================================================================
    // LEFT AREA: MATERIAL GALLERY
    // =========================================================================
    log::info!("Creating Material Gallery (left area)...");
    create_material_gallery(&mut scene);

    // =========================================================================
    // CENTER: SCULPTURAL PIECE WITH MULTI-LIGHTING
    // =========================================================================
    log::info!("Creating Central Sculptural Display...");
    create_central_sculpture(&mut scene);

    // =========================================================================
    // RIGHT AREA: ARCHITECTURAL ELEMENTS (SSAO TEST)
    // =========================================================================
    log::info!("Creating Architectural Elements (right area - SSAO test)...");
    create_architecture_exhibit(&mut scene);

    // =========================================================================
    // BACKGROUND: REFLECTIVE SPHERES AGAINST SKYBOX
    // =========================================================================
    log::info!("Creating Background Reflective Spheres...");
    create_background_reflections(&mut scene);

    // =========================================================================
    // FOREGROUND: EMISSIVE SOURCES FOR BLOOM
    // =========================================================================
    log::info!("Creating Foreground Emissive Sources (bloom test)...");
    create_emissive_sources(&mut scene);

    // =========================================================================
    // FXAA TEST: HIGH-CONTRAST PILLARS
    // =========================================================================
    log::info!("Creating FXAA Test Zone...");
    create_fxaa_test_zone(&mut scene);

    // =========================================================================
    // NORMAL MAPPING EXHIBIT
    // =========================================================================
    log::info!("Creating Normal Mapping Exhibit...");
    create_normal_mapping_exhibit(&mut scene);

    // =========================================================================
    // COMPREHENSIVE LIGHTING SETUP
    // =========================================================================
    log::info!("Setting up comprehensive lighting...");
    create_lighting_setup(&mut scene);

    log::info!("");
    log::info!(
        "Museum scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Scene Layout:");
    log::info!("  Left (-X):   Material Gallery (metals, dielectrics)");
    log::info!("  Center:      Sculptural piece with multi-lighting");
    log::info!("  Right (+X):  Architecture (walls, corners for AO)");
    log::info!("  Background:  Reflective spheres against skybox");
    log::info!("  Foreground:  Emissive bloom sources");
    log::info!("  Side:        FXAA test zone, Normal mapping exhibit");

    scene
}

// =============================================================================
// MATERIAL GALLERY (LEFT AREA)
// =============================================================================

/// Creates the material gallery exhibiting metallic and dielectric materials.
fn create_material_gallery(scene: &mut SceneDocument) {
    let base_x = -8.0;
    let spacing = 1.6;

    // --- Metallic Materials Row ---
    let metals: Vec<(&str, Vec4, f32)> = vec![
        ("Gold", GOLD, 0.1),
        ("Silver", Vec4::new(0.95, 0.93, 0.88, 1.0), 0.15),
        ("Copper", Vec4::new(0.95, 0.64, 0.54, 1.0), 0.2),
        ("Iron", Vec4::new(0.56, 0.57, 0.58, 1.0), 0.4),
        ("Chrome", Vec4::new(0.55, 0.55, 0.55, 1.0), 0.05),
    ];

    for (i, (name, color, roughness)) in metals.iter().enumerate() {
        let z = (i as f32 - 2.0) * spacing;
        scene
            .spawn(format!("Metal: {name}"))
            .position(base_x, 1.0, z)
            .mesh_sphere()
            .material(Material {
                base_color: *color,
                metallic: 1.0,
                roughness: *roughness,
                ..Default::default()
            })
            .build();
    }

    // --- Dielectric Materials Row ---
    let dielectrics: Vec<(&str, Vec4, f32)> = vec![
        ("Red Plastic", Vec4::new(0.9, 0.1, 0.1, 1.0), 0.4),
        ("Blue Rubber", Vec4::new(0.1, 0.2, 0.8, 1.0), 0.9),
        ("Ceramic", Vec4::new(0.2, 0.7, 0.3, 1.0), 0.2),
        ("Porcelain", Vec4::new(0.95, 0.95, 0.92, 1.0), 0.1),
        ("Concrete", Vec4::new(0.5, 0.5, 0.5, 1.0), 0.95),
    ];

    for (i, (name, color, roughness)) in dielectrics.iter().enumerate() {
        let z = (i as f32 - 2.0) * spacing;
        scene
            .spawn(format!("Dielectric: {name}"))
            .position(base_x - 2.0, 1.0, z)
            .mesh_sphere()
            .material(Material {
                base_color: *color,
                metallic: 0.0,
                roughness: *roughness,
                ..Default::default()
            })
            .build();
    }

    // --- Gallery Pedestal ---
    let pedestal_material = Material {
        base_color: Vec4::new(0.15, 0.15, 0.17, 1.0),
        metallic: 0.0,
        roughness: 0.8,
        ..Default::default()
    };
    scene
        .spawn("Gallery Pedestal")
        .position(base_x - 1.0, 0.15, 0.0)
        .scale(5.0, 0.3, 10.0)
        .mesh_cube()
        .material(pedestal_material)
        .build();
}

// =============================================================================
// CENTRAL SCULPTURAL PIECE
// =============================================================================

/// Creates the central sculptural display with multi-lighting.
fn create_central_sculpture(scene: &mut SceneDocument) {
    // --- Central Pedestal ---
    let pedestal_material = Material {
        base_color: Vec4::new(0.2, 0.18, 0.16, 1.0),
        metallic: 0.0,
        roughness: 0.7,
        ..Default::default()
    };
    scene
        .spawn("Central Pedestal")
        .position(0.0, 0.5, 0.0)
        .scale(4.0, 1.0, 4.0)
        .mesh_cube()
        .material(pedestal_material)
        .build();

    // --- Main Sculpture: Large Gold Sphere ---
    scene
        .spawn("Main Sculpture - Gold")
        .position(0.0, 2.5, 0.0)
        .scale(1.5, 1.5, 1.5)
        .mesh_sphere()
        .material(Material {
            base_color: GOLD,
            metallic: 1.0,
            roughness: 0.1,
            ..Default::default()
        })
        .build();

    // --- Orbiting Spheres Around Main Sculpture ---
    let orbit_radius = 2.5;
    let orbit_materials: Vec<(Vec4, f32, f32)> = vec![
        (Vec4::new(0.95, 0.64, 0.54, 1.0), 1.0, 0.15), // Copper
        (Vec4::new(0.91, 0.92, 0.92, 1.0), 1.0, 0.3),  // Aluminum
        (Vec4::new(0.8, 0.1, 0.1, 1.0), 0.0, 0.4),     // Red plastic
        (Vec4::new(0.1, 0.5, 0.9, 1.0), 0.0, 0.5),     // Blue plastic
    ];

    for (i, (color, metallic, roughness)) in orbit_materials.iter().enumerate() {
        let angle = (i as f32 / 4.0) * TAU;
        let x = angle.cos() * orbit_radius;
        let z = angle.sin() * orbit_radius;

        scene
            .spawn(format!("Orbiting Sphere {i}"))
            .position(x, 2.0, z)
            .scale(0.5, 0.5, 0.5)
            .mesh_sphere()
            .material(Material {
                base_color: *color,
                metallic: *metallic,
                roughness: *roughness,
                ..Default::default()
            })
            .build();
    }

    // --- Decorative Cubes ---
    for i in 0..4 {
        let angle = (i as f32 / 4.0) * TAU + PI / 4.0;
        let x = angle.cos() * 1.5;
        let z = angle.sin() * 1.5;

        scene
            .spawn(format!("Decorative Cube {i}"))
            .position(x, 1.3, z)
            .scale(0.4, 0.4, 0.4)
            .rotation(Quat::from_euler(EulerRot::XYZ, 0.0, angle, PI / 6.0))
            .mesh_cube()
            .material(Material {
                base_color: Vec4::new(0.3, 0.3, 0.35, 1.0),
                metallic: 0.8,
                roughness: 0.2,
                ..Default::default()
            })
            .build();
    }
}

// =============================================================================
// ARCHITECTURAL ELEMENTS (SSAO TEST)
// =============================================================================

/// Creates architectural elements with corners and crevices for SSAO testing.
fn create_architecture_exhibit(scene: &mut SceneDocument) {
    let base_x = 8.0;
    let wall_material = Material {
        base_color: Vec4::new(0.6, 0.58, 0.55, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };

    // --- Back Wall ---
    scene
        .spawn("Architecture Back Wall")
        .position(base_x, 3.0, -4.0)
        .scale(6.0, 6.0, 0.3)
        .mesh_cube()
        .material(wall_material.clone())
        .build();

    // --- Side Wall (creates corner) ---
    scene
        .spawn("Architecture Side Wall")
        .position(base_x + 3.0, 3.0, -1.0)
        .scale(0.3, 6.0, 6.0)
        .mesh_cube()
        .material(wall_material.clone())
        .build();

    // --- Floor Section ---
    scene
        .spawn("Architecture Floor")
        .position(base_x, 0.05, -1.0)
        .scale(6.0, 0.1, 6.0)
        .mesh_cube()
        .material(Material {
            base_color: Vec4::new(0.4, 0.38, 0.35, 1.0),
            metallic: 0.0,
            roughness: 0.85,
            ..Default::default()
        })
        .build();

    // --- Corner Boxes (SSAO will darken contact areas) ---
    let box_positions = [
        (base_x + 2.0, 0.5, -3.0, 1.0, 1.0, 1.0),
        (base_x + 1.5, 0.3, -2.0, 0.6, 0.6, 0.6),
        (base_x + 2.5, 0.4, -2.5, 0.8, 0.8, 0.8),
        (base_x + 2.2, 1.2, -3.2, 0.5, 0.5, 0.5),
    ];

    let box_colors = [
        Vec4::new(0.7, 0.5, 0.3, 1.0),
        Vec4::new(0.5, 0.7, 0.4, 1.0),
        Vec4::new(0.4, 0.5, 0.7, 1.0),
        Vec4::new(0.6, 0.4, 0.5, 1.0),
    ];

    for (i, (x, y, z, sx, sy, sz)) in box_positions.iter().enumerate() {
        scene
            .spawn(format!("SSAO Corner Box {i}"))
            .position(*x, *y, *z)
            .scale(*sx, *sy, *sz)
            .mesh_cube()
            .material(Material {
                base_color: box_colors[i],
                metallic: 0.0,
                roughness: 0.7,
                ..Default::default()
            })
            .build();
    }

    // --- Crevice-Creating Pillars ---
    for i in 0..3 {
        let z = -3.0 + i as f32 * 1.5;
        scene
            .spawn(format!("Wall Pillar {i}"))
            .position(base_x - 2.5, 1.5, z)
            .scale(0.3, 3.0, 0.3)
            .mesh_cube()
            .material(wall_material.clone())
            .build();
    }
}

// =============================================================================
// BACKGROUND REFLECTIVE SPHERES
// =============================================================================

/// Creates reflective spheres against the skybox background.
fn create_background_reflections(scene: &mut SceneDocument) {
    let base_z = -8.0;

    // --- Perfect Mirror Spheres ---
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 3.0;
        let roughness = i as f32 * 0.1; // 0.0 to 0.4

        scene
            .spawn(format!("Background Mirror {i}"))
            .position(x, 2.0, base_z)
            .scale(1.2, 1.2, 1.2)
            .mesh_sphere()
            .material(Material {
                base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
                metallic: 1.0,
                roughness,
                ..Default::default()
            })
            .build();
    }

    // --- Colored Metal Reflectors ---
    let colored_metals = [
        (GOLD, -5.0),                            // Gold
        (Vec4::new(0.95, 0.64, 0.54, 1.0), 5.0), // Copper
    ];

    for (color, x) in colored_metals {
        scene
            .spawn(format!("Colored Reflector at {x}"))
            .position(x, 3.5, base_z - 2.0)
            .scale(1.5, 1.5, 1.5)
            .mesh_sphere()
            .material(Material {
                base_color: color,
                metallic: 1.0,
                roughness: 0.05,
                ..Default::default()
            })
            .build();
    }
}

// =============================================================================
// EMISSIVE SOURCES FOR BLOOM
// =============================================================================

/// Creates emissive light sources for bloom testing.
fn create_emissive_sources(scene: &mut SceneDocument) {
    let base_z = 6.0;

    let emissive_sources: Vec<(&str, Vec3, Vec3, f32)> = vec![
        (
            "Lava Orb",
            Vec3::new(-4.0, 1.5, base_z),
            Vec3::new(5.0, 0.5, 0.1),
            3.0,
        ),
        (
            "Neon Green",
            Vec3::new(-2.0, 1.5, base_z),
            Vec3::new(0.3, 5.0, 0.3),
            2.5,
        ),
        (
            "Electric Blue",
            Vec3::new(0.0, 1.5, base_z),
            Vec3::new(0.2, 0.5, 6.0),
            3.0,
        ),
        (
            "Hot Pink",
            Vec3::new(2.0, 1.5, base_z),
            Vec3::new(5.0, 0.2, 3.0),
            2.5,
        ),
        (
            "Sun Yellow",
            Vec3::new(4.0, 1.5, base_z),
            Vec3::new(6.0, 5.0, 0.5),
            3.5,
        ),
    ];

    for (name, position, emissive, intensity) in emissive_sources {
        scene
            .spawn(format!("Bloom: {name}"))
            .position(position.x, position.y, position.z)
            .scale(0.6, 0.6, 0.6)
            .mesh_sphere()
            .material(Material {
                base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
                metallic: 0.0,
                roughness: 0.5,
                emissive,
                emissive_intensity: intensity,
                ..Default::default()
            })
            .build();
    }

    // --- Ultra-bright central bloom source ---
    scene
        .spawn("White Hot Core")
        .position(0.0, 4.0, base_z + 2.0)
        .scale(0.4, 0.4, 0.4)
        .mesh_sphere()
        .material(Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.3,
            emissive: Vec3::new(15.0, 15.0, 15.0),
            emissive_intensity: 5.0,
            ..Default::default()
        })
        .build();
}

// =============================================================================
// FXAA TEST ZONE
// =============================================================================

/// Creates high-contrast pillars for FXAA anti-aliasing testing.
fn create_fxaa_test_zone(scene: &mut SceneDocument) {
    let base_x = -5.0;
    let base_z = 4.0;

    let contrasts = [
        (0.05, "Black"),
        (0.95, "White"),
        (0.15, "Dark"),
        (0.85, "Light"),
        (0.05, "Black"),
        (0.95, "White"),
    ];

    for (i, (brightness, name)) in contrasts.iter().enumerate() {
        let x = base_x + i as f32 * 0.25;

        scene
            .spawn(format!("FXAA Pillar {name} {i}"))
            .position(x, 2.0, base_z)
            .scale(0.12, 4.0, 0.12)
            .mesh_cube()
            .material(Material {
                base_color: Vec4::new(*brightness, *brightness, *brightness, 1.0),
                metallic: 0.0,
                roughness: 0.5,
                ..Default::default()
            })
            .build();
    }

    // --- Diagonal edge test ---
    scene
        .spawn("FXAA Diagonal Edge")
        .position(base_x + 2.0, 1.5, base_z)
        .scale(2.0, 0.1, 0.1)
        .rotation(Quat::from_euler(EulerRot::XYZ, 0.0, 0.0, PI / 6.0))
        .mesh_cube()
        .material(Material {
            base_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
            metallic: 0.0,
            roughness: 0.5,
            ..Default::default()
        })
        .build();

    // White background for diagonal
    scene
        .spawn("FXAA Diagonal Background")
        .position(base_x + 2.0, 1.5, base_z + 0.2)
        .scale(3.0, 2.0, 0.1)
        .mesh_cube()
        .material(Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.5,
            ..Default::default()
        })
        .build();
}

// =============================================================================
// NORMAL MAPPING EXHIBIT
// =============================================================================

/// Creates normal mapping exhibit with various `normal_scale` values.
fn create_normal_mapping_exhibit(scene: &mut SceneDocument) {
    let base_x = 5.0;
    let base_z = 5.0;

    // --- Row of spheres with varying normal_scale ---
    let normal_scales = [0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0];

    for (i, scale) in normal_scales.iter().enumerate() {
        let x = base_x + (i as f32 - 3.0) * 0.9;

        scene
            .spawn(format!("Normal Scale {scale:.2}"))
            .position(x, 0.8, base_z)
            .scale(0.4, 0.4, 0.4)
            .mesh_sphere()
            .material(Material {
                base_color: Vec4::new(0.6, 0.55, 0.5, 1.0),
                metallic: 0.0,
                roughness: 0.5,
                normal_scale: *scale,
                ..Default::default()
            })
            .build();
    }

    // --- Wall panels with different surface textures ---
    let surfaces = [
        ("Stone", Vec4::new(0.5, 0.5, 0.48, 1.0), 0.9, 1.2),
        ("Metal", Vec4::new(0.7, 0.72, 0.75, 1.0), 0.3, 0.5),
        ("Wood", Vec4::new(0.6, 0.4, 0.2, 1.0), 0.7, 0.8),
    ];

    for (i, (name, color, roughness, normal_scale)) in surfaces.iter().enumerate() {
        let x = base_x - 2.0 + i as f32 * 2.5;

        scene
            .spawn(format!("Surface: {name}"))
            .position(x, 2.0, base_z + 2.0)
            .scale(1.5, 2.0, 0.15)
            .mesh_cube()
            .material(Material {
                base_color: *color,
                metallic: if *name == "Metal" { 1.0 } else { 0.0 },
                roughness: *roughness,
                normal_scale: *normal_scale,
                ..Default::default()
            })
            .build();
    }
}

// =============================================================================
// COMPREHENSIVE LIGHTING SETUP
// =============================================================================

/// Creates the comprehensive lighting setup for the museum scene.
fn create_lighting_setup(scene: &mut SceneDocument) {
    // ===== 1. MAIN DIRECTIONAL LIGHT (SUN WITH SHADOWS) =====
    let sun = DirectionalLight::new(
        Vec3::new(-0.4, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.95, 0.85), // Warm sunlight
    )
    .with_intensity(1.5)
    .with_shadows(true);
    scene
        .spawn("Sun (Main Directional)")
        .position(0.0, 20.0, 0.0)
        .component("DirectionalLight", &sun)
        .build();

    // ===== 2. FOUR COLORED POINT LIGHTS =====

    // Red point light (left side, illuminating material gallery)
    let red_point = PointLight::new(Vec3::new(1.0, 0.3, 0.2), 12.0).with_intensity(1.5);
    scene
        .spawn("Red Point Light")
        .position(-10.0, 4.0, 0.0)
        .component("PointLight", &red_point)
        .build();

    // Blue point light (right side, illuminating architecture)
    let blue_point = PointLight::new(Vec3::new(0.2, 0.4, 1.0), 12.0).with_intensity(1.5);
    scene
        .spawn("Blue Point Light")
        .position(10.0, 4.0, -2.0)
        .component("PointLight", &blue_point)
        .build();

    // Green point light (center-back, for background reflections)
    let green_point = PointLight::new(Vec3::new(0.3, 1.0, 0.4), 15.0).with_intensity(1.2);
    scene
        .spawn("Green Point Light")
        .position(0.0, 5.0, -10.0)
        .component("PointLight", &green_point)
        .build();

    // Warm white point light (center, illuminating sculpture)
    let warm_point = PointLight::new(Vec3::new(1.0, 0.9, 0.7), 10.0).with_intensity(2.0);
    scene
        .spawn("Warm Point Light")
        .position(0.0, 6.0, 0.0)
        .component("PointLight", &warm_point)
        .build();

    // ===== 3. TWO SPOT LIGHTS HIGHLIGHTING KEY OBJECTS =====

    // Spot light 1: Highlighting the central sculpture
    let spotlight_sculpture = SpotLight::new(
        Vec3::new(0.0, -1.0, 0.2).normalize(), // Pointing down
        Vec3::new(1.0, 0.95, 0.85),            // Warm white
        15.0,                                  // Range
        PI / 6.0,                              // Outer angle (~30 degrees)
    )
    .with_intensity(2.5)
    .with_inner_angle(PI / 10.0);
    scene
        .spawn("Spotlight - Sculpture")
        .position(0.0, 8.0, 2.0)
        .component("SpotLight", &spotlight_sculpture)
        .build();

    // Spot light 2: Highlighting the material gallery
    let spotlight_gallery = SpotLight::new(
        Vec3::new(0.3, -1.0, 0.0).normalize(), // Pointing down-left
        Vec3::new(0.9, 0.85, 1.0),             // Cool white
        12.0,                                  // Range
        PI / 5.0,                              // Outer angle (~36 degrees)
    )
    .with_intensity(2.0)
    .with_inner_angle(PI / 8.0);
    scene
        .spawn("Spotlight - Gallery")
        .position(-6.0, 7.0, 0.0)
        .component("SpotLight", &spotlight_gallery)
        .build();

    // ===== 4. AMBIENT LIGHT FOR FILL =====
    let ambient = AmbientLight::new(
        Vec3::new(0.12, 0.14, 0.18), // Slight blue tint for cool shadows
        0.3,
    );
    scene
        .spawn("Ambient Light")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!("Lighting setup complete:");
    log::info!("  - 1 Main directional light (sun with shadows)");
    log::info!("  - 4 Colored point lights (red, blue, green, warm)");
    log::info!("  - 2 Spot lights (sculpture, gallery)");
    log::info!("  - 1 Ambient light (blue-tinted fill)");
}
