//! Post-Processing Demo - Demonstrates HDR, Bloom, Tone Mapping, SSAO, and FXAA.
//!
//! This example showcases various post-processing effects in the Vibe engine:
//!
//! # Features Demonstrated
//!
//! - **HDR Rendering** - High dynamic range with bright emissive objects
//! - **Bloom** - Glowing lights and emissive materials that bleed light
//! - **Tone Mapping** - Scene with high dynamic range properly mapped to LDR display
//! - **SSAO** - Screen-space ambient occlusion darkening corners and crevices
//! - **FXAA** - Fast approximate anti-aliasing for smoother edges
//!
//! # Scene Layout
//!
//! - Emissive spheres in the center (bloom test)
//! - Corner geometry with walls and boxes (SSAO test)
//! - High-contrast black/white pillars (FXAA test)
//! - Multiple colored lights for HDR demonstration

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    Bloom, BloomSettings, FxaaSettings, Material, Occlusion, QualityTier, Smoothing,
};

fn main() {
    env_logger::init();
    log::info!("Post-Processing Demo - HDR, Bloom, Tone Mapping, SSAO, FXAA");

    let scene = create_postfx_scene();
    let config = RenderConfig {
        occlusion: Occlusion::ScreenSpace(QualityTier::Medium.ssao_settings()),
        bloom: Bloom::Glow(BloomSettings::default()),
        smoothing: Smoothing::Fast(FxaaSettings::default()),
        ..Default::default()
    };

    Game::new()
        .title("Post-Processing Demo")
        .window_size(1280, 720)
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}

/// Creates a scene demonstrating various post-processing effects.
#[allow(clippy::too_many_lines)]
fn create_postfx_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Post-Processing Demo");

    // ===== CAMERA =====
    // Position camera to view the entire scene with good perspective
    scene
        .spawn_camera()
        .position(6.0, 4.0, 6.0)
        .looking_at(Vec3::new(0.0, 1.0, 0.0))
        .build();

    // ===== GROUND PLANE =====
    // Neutral gray ground for contrast
    let ground_material = Material {
        base_color: Vec4::new(0.3, 0.3, 0.35, 1.0),
        metallic: 0.0,
        roughness: 0.7,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(12.0, 1.0, 12.0)
        .material(ground_material)
        .build();

    // ===== BLOOM TEST: Emissive spheres =====
    // These bright emissive objects should create visible bloom halos

    // Bright red emissive (will bloom strongly)
    let red_glow = Material {
        base_color: Vec4::new(1.0, 0.1, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(5.0, 0.5, 0.5), // Very bright red
        emissive_intensity: 3.0,
        ..Default::default()
    };
    scene
        .spawn("Red Glow")
        .position(-2.0, 1.0, 0.0)
        .mesh_sphere()
        .material(red_glow)
        .build();

    // Bright cyan emissive
    let cyan_glow = Material {
        base_color: Vec4::new(0.1, 0.8, 1.0, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(0.5, 4.0, 5.0),
        emissive_intensity: 2.5,
        ..Default::default()
    };
    scene
        .spawn("Cyan Glow")
        .position(2.0, 1.0, 0.0)
        .mesh_sphere()
        .material(cyan_glow)
        .build();

    // White hot emissive (extremely bright, tests HDR clipping and bloom)
    let white_hot = Material {
        base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
        metallic: 0.0,
        roughness: 0.3,
        emissive: Vec3::new(10.0, 10.0, 10.0), // Extremely bright
        emissive_intensity: 5.0,
        ..Default::default()
    };
    scene
        .spawn("White Hot")
        .position(0.0, 2.5, 0.0)
        .scale(0.5, 0.5, 0.5)
        .mesh_sphere()
        .material(white_hot)
        .build();

    // ===== SSAO TEST: Corner geometry =====
    // Walls and boxes create corners where SSAO should darken the areas

    // Back wall
    let wall_material = Material {
        base_color: Vec4::new(0.6, 0.6, 0.65, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn("Back Wall")
        .position(0.0, 2.0, -4.0)
        .scale(6.0, 4.0, 0.2)
        .mesh_cube()
        .material(wall_material.clone())
        .build();

    // Side wall (creates corner for ambient occlusion)
    scene
        .spawn("Side Wall")
        .position(-3.0, 2.0, -1.0)
        .scale(0.2, 4.0, 6.0)
        .mesh_cube()
        .material(wall_material)
        .build();

    // Boxes in corner (SSAO will darken contact areas and crevices)
    let box_material_1 = Material {
        base_color: Vec4::new(0.7, 0.5, 0.3, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };
    scene
        .spawn("Corner Box 1")
        .position(-2.5, 0.5, -3.5)
        .mesh_cube()
        .material(box_material_1)
        .build();

    let box_material_2 = Material {
        base_color: Vec4::new(0.5, 0.7, 0.4, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };
    scene
        .spawn("Corner Box 2")
        .position(-2.0, 0.3, -2.8)
        .scale(0.6, 0.6, 0.6)
        .mesh_cube()
        .material(box_material_2)
        .build();

    // ===== FXAA TEST: High contrast edges =====
    // Thin black/white stripes will show aliasing without FXAA

    let black_material = Material {
        base_color: Vec4::new(0.05, 0.05, 0.05, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("Contrast Pillar")
        .position(3.0, 1.5, -2.0)
        .scale(0.15, 3.0, 0.15)
        .mesh_cube()
        .material(black_material)
        .build();

    let white_material = Material {
        base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("White Pillar")
        .position(3.3, 1.5, -2.0)
        .scale(0.15, 3.0, 0.15)
        .mesh_cube()
        .material(white_material)
        .build();

    // Additional contrast pillars for more visible FXAA effect
    let dark_gray = Material {
        base_color: Vec4::new(0.15, 0.15, 0.15, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("Dark Pillar")
        .position(3.6, 1.5, -2.0)
        .scale(0.15, 3.0, 0.15)
        .mesh_cube()
        .material(dark_gray)
        .build();

    let light_gray = Material {
        base_color: Vec4::new(0.85, 0.85, 0.85, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("Light Pillar")
        .position(3.9, 1.5, -2.0)
        .scale(0.15, 3.0, 0.15)
        .mesh_cube()
        .material(light_gray)
        .build();

    // ===== LIGHTS =====
    // Multiple bright lights to create HDR scenarios

    // Bright main point light (tests HDR + bloom)
    let bright_light = PointLight::new(Vec3::new(1.0, 0.9, 0.8), 15.0).with_intensity(3.0);
    scene
        .spawn("Bright Point")
        .position(0.0, 4.0, 2.0)
        .component("PointLight", &bright_light)
        .build();

    // Colored accent lights for visual interest and HDR testing
    let red_light = PointLight::new(Vec3::new(1.0, 0.2, 0.1), 8.0).with_intensity(2.0);
    scene
        .spawn("Red Light")
        .position(-3.0, 2.0, 2.0)
        .component("PointLight", &red_light)
        .build();

    let blue_light = PointLight::new(Vec3::new(0.1, 0.3, 1.0), 8.0).with_intensity(2.0);
    scene
        .spawn("Blue Light")
        .position(3.0, 2.0, 2.0)
        .component("PointLight", &blue_light)
        .build();

    // Spotlight to add focused illumination (tests HDR falloff)
    let spotlight = SpotLight::new(
        Vec3::new(0.0, -1.0, 0.2).normalize(), // Pointing down
        Vec3::new(1.0, 0.95, 0.9),             // Warm white
        12.0,                                  // Range
        PI / 6.0,                              // Outer angle (~30 degrees)
    )
    .with_intensity(2.5)
    .with_inner_angle(PI / 10.0);
    scene
        .spawn("Spot Light")
        .position(-1.0, 5.0, 1.0)
        .component("SpotLight", &spotlight)
        .build();

    // Low ambient light - lets the post-processing effects shine
    let ambient = AmbientLight::new(Vec3::new(0.05, 0.05, 0.08), 0.2);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Post-processing scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Bloom test: 3 emissive spheres (red, cyan, white-hot)");
    log::info!("SSAO test: Corner geometry with 2 walls and 2 boxes");
    log::info!("FXAA test: 4 high-contrast pillars");
    log::info!("HDR test: 4 bright lights with varying intensities");

    scene
}
