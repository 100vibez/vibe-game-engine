//! SSR Demo - Demonstrates Screen-Space Reflections.
//!
//! This example showcases Screen-Space Reflections (SSR) for real-time
//! reflections on metallic and glossy surfaces. SSR uses HiZ ray marching
//! to trace reflections in screen space.
//!
//! # Features Demonstrated
//!
//! - Real-time screen-space reflections
//! - HiZ (Hierarchical-Z) ray marching
//! - Roughness-based reflection blur
//! - IBL (Image-Based Lighting) fallback for ray misses
//! - Half-resolution rendering for performance
//!
//! # RenderSettings API
//!
//! SSR is configured through `RenderSettings`:
//! ```ignore
//! use vibe_engine::prelude::*;
//!
//! let mut settings = RenderSettings::default();
//! settings.effects.ssr = SsrSettings::high();
//! // Or customize:
//! settings.effects.ssr.enabled = true;
//! settings.effects.ssr.max_steps = 64;
//! settings.effects.ssr.roughness_threshold = 0.5;
//! ```

use std::f32::consts::PI;
use vibe_engine::advanced::ecs::Local;
use vibe_engine::advanced::render_settings::DebugVisualization;
use vibe_engine::prelude::*;
use vibe_engine::renderer::FeatureToggles;
use vibe_engine::renderer::Material;
use vibe_engine::RenderState;

fn main() {
    env_logger::init();
    log::info!("SSR Demo - Screen-Space Reflections Showcase");

    // Log available SSR quality presets
    log::info!("SSR Quality Presets:");
    log::info!("  - Disabled: No SSR");
    log::info!("  - Low: 32 steps, half-res, roughness < 0.3");
    log::info!("  - Medium: 64 steps, half-res, roughness < 0.5");
    log::info!("  - High: 96 steps, full-res, roughness < 0.6");
    log::info!("  - Ultra: 128 steps, full-res, roughness < 0.7");

    let scene = create_ssr_scene();
    let pipeline_config = ssr_pipeline_config();

    Game::new()
        .title("SSR Demo - Screen-Space Reflections")
        .window_size(1280, 720)
        .scene_document(scene)
        .render_pipeline_config(pipeline_config)
        .plugin(HizDebugPlugin)
        .run();
}

/// Creates a scene designed to showcase SSR with various reflective surfaces.
#[allow(clippy::too_many_lines)]
fn create_ssr_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("SSR Demo");

    // ===== CAMERA =====
    // Low angle to emphasize reflections
    scene
        .spawn_camera()
        .position(5.0, 2.0, 8.0)
        .looking_at(Vec3::new(0.0, 0.5, 0.0))
        .build();

    // ===== REFLECTIVE FLOOR =====
    // Highly reflective floor to demonstrate SSR
    let floor_material = Material {
        base_color: Vec4::new(0.1, 0.1, 0.12, 1.0),
        metallic: 0.9,  // High metallic for strong reflections
        roughness: 0.1, // Low roughness for sharp reflections
        ..Default::default()
    };
    scene
        .spawn("Reflective Floor")
        .position(0.0, 0.0, 0.0)
        .scale(15.0, 0.1, 15.0)
        .mesh_cube()
        .material(floor_material)
        .build();

    // ===== GLOSSY FLOOR SECTION =====
    // Medium roughness floor showing blurred reflections
    let glossy_floor = Material {
        base_color: Vec4::new(0.15, 0.1, 0.1, 1.0),
        metallic: 0.8,
        roughness: 0.35, // More roughness = blurrier reflections
        ..Default::default()
    };
    scene
        .spawn("Glossy Floor")
        .position(-5.0, 0.01, 0.0)
        .scale(5.0, 0.1, 15.0)
        .mesh_cube()
        .material(glossy_floor)
        .build();

    // ===== MIRROR WALL =====
    // Vertical reflective surface
    let mirror_material = Material {
        base_color: Vec4::new(0.8, 0.8, 0.85, 1.0),
        metallic: 1.0,
        roughness: 0.05,
        ..Default::default()
    };
    scene
        .spawn("Mirror Wall")
        .position(-6.0, 2.0, 0.0)
        .rotation(Quat::from_rotation_z(PI / 2.0))
        .scale(4.0, 0.1, 8.0)
        .mesh_cube()
        .material(mirror_material)
        .build();

    // ===== COLORFUL OBJECTS TO REFLECT =====

    // Red sphere (shiny)
    let red_sphere = Material {
        base_color: Vec4::new(0.9, 0.2, 0.15, 1.0),
        metallic: 0.3,
        roughness: 0.3,
        ..Default::default()
    };
    scene
        .spawn("Red Sphere")
        .position(-1.0, 0.7, -1.0)
        .scale(0.7, 0.7, 0.7)
        .mesh_sphere()
        .material(red_sphere)
        .build();

    // Blue sphere (metallic)
    let blue_sphere = Material {
        base_color: Vec4::new(0.2, 0.4, 0.9, 1.0),
        metallic: 0.8,
        roughness: 0.2,
        ..Default::default()
    };
    scene
        .spawn("Blue Sphere")
        .position(1.5, 0.5, -0.5)
        .scale(0.5, 0.5, 0.5)
        .mesh_sphere()
        .material(blue_sphere)
        .build();

    // Green cube (rough)
    let green_cube = Material {
        base_color: Vec4::new(0.2, 0.8, 0.3, 1.0),
        metallic: 0.1,
        roughness: 0.7,
        ..Default::default()
    };
    scene
        .spawn("Green Cube")
        .position(2.5, 0.5, -2.0)
        .scale(1.0, 1.0, 1.0)
        .mesh_cube()
        .material(green_cube)
        .build();

    // Gold cube (highly metallic)
    let gold_cube = Material {
        base_color: Vec4::new(1.0, 0.85, 0.4, 1.0),
        metallic: 1.0,
        roughness: 0.15,
        ..Default::default()
    };
    scene
        .spawn("Gold Cube")
        .position(0.0, 0.75, 1.5)
        .rotation(Quat::from_rotation_y(PI / 6.0))
        .scale(1.5, 1.5, 1.5)
        .mesh_cube()
        .material(gold_cube)
        .build();

    // ===== CHROME SPHERES =====
    // Perfect chrome for strong reflections
    let chrome = Material {
        base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
        metallic: 1.0,
        roughness: 0.02,
        ..Default::default()
    };
    scene
        .spawn("Chrome Sphere Large")
        .position(-2.5, 1.0, 0.5)
        .scale(1.0, 1.0, 1.0)
        .mesh_sphere()
        .material(chrome.clone())
        .build();

    scene
        .spawn("Chrome Sphere Small")
        .position(3.0, 0.4, 1.0)
        .scale(0.4, 0.4, 0.4)
        .mesh_sphere()
        .material(chrome)
        .build();

    // ===== ROUGHNESS GRADIENT =====
    // Row of spheres showing roughness from smooth to rough
    for i in 0..5 {
        let roughness = (i as f32) * 0.2;
        let mat = Material {
            base_color: Vec4::new(0.8, 0.8, 0.85, 1.0),
            metallic: 0.9,
            roughness,
            ..Default::default()
        };
        scene
            .spawn(&format!("Roughness Sphere {}", i + 1))
            .position(-3.0 + (i as f32) * 1.5, 0.35, 4.0)
            .scale(0.35, 0.35, 0.35)
            .mesh_sphere()
            .material(mat)
            .build();
    }

    // ===== LIGHTING =====
    // Directional light for clear reflections
    let sun = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.98, 0.95),
    )
    .with_intensity(1.8)
    .with_shadows(true)
    .with_shadow_resolution(2048);
    scene
        .spawn("Sun")
        .position(10.0, 20.0, 10.0)
        .component("DirectionalLight", &sun)
        .build();

    // Point light for additional highlights
    let point_light = PointLight::new(Vec3::new(1.0, 0.9, 0.8), 15.0).with_intensity(2.0);
    scene
        .spawn("Point Light")
        .position(0.0, 4.0, 2.0)
        .component("PointLight", &point_light)
        .build();

    // Ambient fill
    let ambient = AmbientLight::new(Vec3::new(0.2, 0.25, 0.35), 0.3);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!("SSR scene created with {} entities", scene.entities.len());
    log::info!("Reflective surfaces:");
    log::info!("  - Mirror floor (roughness 0.1)");
    log::info!("  - Glossy floor section (roughness 0.35)");
    log::info!("  - Vertical mirror wall");
    log::info!("  - Chrome spheres (roughness 0.02)");
    log::info!("  - Roughness gradient spheres (0.0 to 0.8)");

    scene
}

fn ssr_pipeline_config() -> RenderPipelineConfig {
    let mut config = RenderPipelineConfig::default();
    config.features = FeatureToggles {
        ssr: true,
        ..FeatureToggles::default()
    };
    config
}

struct HizDebugPlugin;

impl Plugin for HizDebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(enable_hiz_debug);
    }
}

fn enable_hiz_debug(state: Option<ResMut<RenderState>>, mut done: Local<bool>) {
    if *done {
        return;
    }
    let Some(mut state) = state else {
        return;
    };

    let mut settings = state.settings.clone();
    settings.debug_mode = Some(DebugVisualization::HiZ);
    settings.debug_hiz_mip = 0;
    state.update_settings(settings);
    *done = true;
}
