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
//! # Configuration
//!
//! Reflections follow their quality in the configuration:
//! ```ignore
//! use vibe_engine::prelude::*;
//! use vibe_engine::renderer::{QualityTier, Reflections};
//!
//! let mut config = RenderConfig::default();
//! config.reflections = Reflections::ScreenSpace(QualityTier::High.ssr_settings());
//! ```

use std::f32::consts::PI;
use vibe_engine::advanced::render_settings::DebugVisualization;
use vibe_engine::core::World;
use vibe_engine::prelude::*;
use vibe_engine::render::{DebugOverlay, RenderConfigResource};
use vibe_engine::renderer::Material;
use vibe_engine::renderer::{
    FxaaSettings, LampShadows, QualityTier, Reflections, Smoothing, SunShadows,
};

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
        .resource(FlyCameraSettings::with_arrow_keys())
        .plugin(FlyCameraPlugin)
        .plugin(SsrDebugTogglePlugin)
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

fn ssr_pipeline_config() -> RenderConfig {
    RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        reflections: ssr_on(),
        // No TAA, for debugging: its jitter can interfere with SSR position reconstruction.
        smoothing: Smoothing::None,
        ..Default::default()
    }
}

/// Reflections on the screen of high quality (full resolution), to debug stretching.
fn ssr_on() -> Reflections {
    Reflections::ScreenSpace(QualityTier::High.ssr_settings())
}

/// Plugin that toggles SSR/HiZ/TAA at runtime.
struct SsrDebugTogglePlugin;

impl Plugin for SsrDebugTogglePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DebugOverlay::new());
        app.add_system(ssr_toggle_system);
        app.add_system(update_overlay_system);
    }
}

fn ssr_toggle_system(world: &mut World) {
    let (h_pressed, r_pressed, a_pressed, d_pressed) = {
        let Some(keyboard) = world.get_resource::<Keyboard>() else {
            return;
        };
        (
            keyboard.just_pressed(KeyCode::H),
            keyboard.just_pressed(KeyCode::R),
            keyboard.just_pressed(KeyCode::A),
            keyboard.just_pressed(KeyCode::D),
        )
    };

    if !h_pressed && !r_pressed && !a_pressed && !d_pressed {
        return;
    }

    let Some(mut config_resource) = world.get_resource_mut::<RenderConfigResource>() else {
        log::warn!("Could not get RenderConfigResource!");
        return;
    };
    let mut config = config_resource.config().clone();
    let mut rebuild = false;

    if a_pressed {
        let (next, next_label) = match config.smoothing {
            Smoothing::Temporal => (Smoothing::Fast(FxaaSettings::default()), "FXAA"),
            Smoothing::Fast(_) => (Smoothing::None, "Off"),
            Smoothing::None | Smoothing::FixedView(_) => (Smoothing::Temporal, "TAA"),
        };
        config.smoothing = next;
        rebuild = true;
        log::info!("AA mode: {}", next_label);
    }

    if r_pressed {
        let on = config.reflections == Reflections::SkyOnly;
        config.reflections = if on { ssr_on() } else { Reflections::SkyOnly };
        rebuild = true;
        log::info!("SSR: {}", if on { "ON" } else { "OFF" });
    }

    if h_pressed {
        config.debug.mode = if matches!(config.debug.mode, Some(DebugVisualization::HiZ)) {
            None
        } else {
            Some(DebugVisualization::HiZ)
        };
        config.debug.hiz_mip = 0;
        rebuild = true;
        log::info!(
            "HiZ Debug: {}",
            if config.debug.mode.is_some() {
                "ON"
            } else {
                "OFF"
            }
        );
    }

    if rebuild {
        config_resource.set(config);
    }
    if d_pressed {
        let mut config = config_resource.config().clone();
        config.debug.ssr_debug_mode = (config.debug.ssr_debug_mode + 1) % 4;
        log::info!("SSR Debug Mode: {}", config.debug.ssr_debug_mode);
        config_resource.set(config);
    }
}

fn update_overlay_system(world: &mut World) {
    let (aa_mode, ssr_enabled, hiz_enabled, ssr_debug_mode) = {
        let Some(config_resource) = world.get_resource::<RenderConfigResource>() else {
            return;
        };
        let config = config_resource.config();
        let aa_mode = match config.smoothing {
            Smoothing::Temporal => "TAA",
            Smoothing::Fast(_) => "FXAA",
            Smoothing::None | Smoothing::FixedView(_) => "Off",
        };
        (
            aa_mode,
            matches!(config.reflections, Reflections::ScreenSpace(_)),
            matches!(config.debug.mode, Some(DebugVisualization::HiZ)),
            config.debug.ssr_debug_mode,
        )
    };

    let Some(mut overlay) = world.get_resource_mut::<DebugOverlay>() else {
        return;
    };

    overlay.clear();
    overlay.add_line("SSR Demo - Debug Toggles");
    overlay.add_line("");
    overlay.add_line(format!(
        "SSR: {} (Press R)",
        if ssr_enabled { "ON " } else { "OFF" }
    ));
    overlay.add_line(format!(
        "HiZ Debug: {} (Press H)",
        if hiz_enabled { "ON " } else { "OFF" }
    ));
    overlay.add_line(format!("AA: {} (Press A)", aa_mode));
    overlay.add_line(format!("SSR Debug: {} (Press D)", ssr_debug_mode));
}
