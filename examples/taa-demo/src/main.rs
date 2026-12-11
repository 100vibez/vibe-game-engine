//! TAA Demo - Demonstrates Temporal Anti-Aliasing.
//!
//! This example showcases the TAA post-processing effect:
//!
//! # Features Demonstrated
//!
//! - Sub-pixel jitter smoothing aliased edges
//! - Temporal stability during camera movement
//! - Comparison geometry: thin poles, fine grids, high-contrast edges
//!
//! # Scene Elements
//!
//! - **Thin Poles** - Vertical rods that would normally have jagged edges
//! - **High Contrast Stripes** - Black/white alternating pattern for edge testing
//! - **Fine Grid** - Small spheres demonstrating sub-pixel stability
//! - **Diagonal Beam** - 45-degree geometry (worst case for aliasing)
//!
//! # Controls
//!
//! - **T** - Toggle TAA on/off to see the difference
//! - **F** - Toggle FXAA on/off (alternative AA when TAA is off)
//! - Move camera with mouse to see temporal stability

use vibe_engine::core::World;
use vibe_engine::prelude::*;
use vibe_engine::render::DebugOverlay;
use vibe_engine::renderer::{FxaaSettings, Material, Smoothing};

fn main() {
    env_logger::init();
    log::info!("TAA Demo - Temporal Anti-Aliasing");
    log::info!("Controls:");
    log::info!("  T - Toggle TAA on/off");
    log::info!("  F - Toggle FXAA on/off");

    let scene = create_taa_scene();
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };

    Game::new()
        .title("TAA Demo - [T] Toggle TAA | [F] Toggle FXAA")
        .window_size(1280, 720)
        .scene_document(scene)
        .render_pipeline_config(config)
        .plugin(TaaTogglePlugin)
        .run();
}

/// Plugin that handles TAA toggle via keyboard input.
struct TaaTogglePlugin;

impl Plugin for TaaTogglePlugin {
    fn build(&self, app: &mut App) {
        // Initialize debug overlay with default state
        app.insert_resource(DebugOverlay::new());
        app.add_system(taa_toggle_system);
        app.add_system(update_overlay_system);
    }
}

/// System that toggles TAA and FXAA based on keyboard input. Each changes the way edges are
/// smoothed in the configuration, which builds the passes of the other anew.
fn taa_toggle_system(world: &mut World) {
    // Check keyboard input
    let (t_pressed, f_pressed) = {
        let Some(keyboard) = world.get_resource::<Keyboard>() else {
            return;
        };
        (
            keyboard.just_pressed(KeyCode::T),
            keyboard.just_pressed(KeyCode::F),
        )
    };

    if !t_pressed && !f_pressed {
        return;
    }

    log::info!("Key press detected: T={t_pressed}, F={f_pressed}");

    // Get the configuration and toggle
    let Some(mut config_resource) = world.get_resource_mut::<RenderConfigResource>() else {
        log::warn!("Could not get RenderConfigResource!");
        return;
    };
    let mut config = config_resource.config().clone();

    if t_pressed {
        let new_taa = config.smoothing != Smoothing::Temporal;
        config.smoothing = if new_taa {
            Smoothing::Temporal
        } else {
            Smoothing::None
        };
        log::info!("TAA: {}", if new_taa { "ON" } else { "OFF" });
    }

    if f_pressed {
        let new_fxaa = !matches!(config.smoothing, Smoothing::Fast(_));
        config.smoothing = if new_fxaa {
            Smoothing::Fast(FxaaSettings::default())
        } else {
            Smoothing::None
        };
        log::info!("FXAA: {}", if new_fxaa { "ON" } else { "OFF" });
    }

    // Log current state
    let (taa, fxaa) = smoothing_state(&config);
    config_resource.set(config);
    log::info!(
        "Current AA: TAA={}, FXAA={}",
        if taa { "ON" } else { "OFF" },
        if fxaa { "ON" } else { "OFF" }
    );
}

/// System that updates the debug overlay with current AA state.
fn update_overlay_system(world: &mut World) {
    // Get current AA state
    let (taa_enabled, fxaa_enabled) = {
        let Some(config_resource) = world.get_resource::<RenderConfigResource>() else {
            return;
        };
        smoothing_state(config_resource.config())
    };

    // Update debug overlay
    let Some(mut overlay) = world.get_resource_mut::<DebugOverlay>() else {
        return;
    };

    overlay.clear();
    overlay.add_line("TAA Demo - Anti-Aliasing Comparison");
    overlay.add_line("");
    overlay.add_line(format!(
        "TAA:  {} (Press T to toggle)",
        if taa_enabled { "ON " } else { "OFF" }
    ));
    overlay.add_line(format!(
        "FXAA: {} (Press F to toggle)",
        if fxaa_enabled { "ON " } else { "OFF" }
    ));
    overlay.add_line("");
    overlay.add_line("Look at thin poles and diagonal edges");
}

/// Whether TAA and FXAA are on in `config`.
fn smoothing_state(config: &RenderConfig) -> (bool, bool) {
    (
        config.smoothing == Smoothing::Temporal,
        matches!(config.smoothing, Smoothing::Fast(_)),
    )
}

/// Creates a scene specifically designed to demonstrate TAA anti-aliasing.
///
/// The scene contains geometry that typically exhibits aliasing artifacts:
/// - Thin vertical poles (sub-pixel width edges)
/// - High contrast black/white stripes (edge flickering)
/// - Small grid of spheres (sub-pixel stability)
/// - Diagonal beam (45-degree worst case)
#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
fn create_taa_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("TAA Demo");

    // ===== CAMERA =====
    // Position camera to view the entire scene at an angle
    scene
        .spawn_camera()
        .position(8.0, 4.0, 8.0)
        .looking_at(Vec3::new(0.0, 1.0, 0.0))
        .build();

    // ===== GROUND PLANE =====
    // Dark gray ground for contrast
    let ground = Material {
        base_color: Vec4::new(0.2, 0.2, 0.2, 1.0),
        metallic: 0.0,
        roughness: 0.8,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .material(ground)
        .build();

    // ===== THIN POLES (tests edge aliasing) =====
    // Very thin vertical poles that would have jagged edges without TAA
    let pole_material = Material {
        base_color: Vec4::new(0.8, 0.1, 0.1, 1.0),
        metallic: 0.3,
        roughness: 0.4,
        ..Default::default()
    };

    // Create a row of thin vertical poles
    for i in -5..=5 {
        scene
            .spawn(format!("Pole {i}"))
            .position(i as f32 * 1.5, 2.0, -3.0)
            .scale(0.05, 4.0, 0.05) // Very thin!
            .mesh_cube()
            .material(pole_material.clone())
            .build();
    }

    // ===== HIGH CONTRAST STRIPES (tests aliasing on edges) =====
    // Alternating black and white stripes - classic aliasing test pattern
    let black = Material {
        base_color: Vec4::new(0.02, 0.02, 0.02, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    let white = Material {
        base_color: Vec4::new(0.98, 0.98, 0.98, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };

    // Alternating black/white stripes
    for i in 0..8 {
        let material = if i % 2 == 0 {
            black.clone()
        } else {
            white.clone()
        };
        scene
            .spawn(format!("Stripe {i}"))
            .position(-6.0 + i as f32 * 0.3, 1.5, 0.0)
            .scale(0.12, 3.0, 0.5)
            .mesh_cube()
            .material(material)
            .build();
    }

    // ===== FINE GRID (tests sub-pixel details) =====
    // A grid of very small spheres that benefit from sub-pixel stability
    let grid_material = Material {
        base_color: Vec4::new(0.5, 0.5, 0.6, 1.0),
        metallic: 0.8,
        roughness: 0.2,
        ..Default::default()
    };

    // Create a grid of very small spheres
    for x in -3..=3 {
        for z in -3..=3 {
            scene
                .spawn(format!("Grid {x}_{z}"))
                .position(x as f32 * 0.5 + 4.0, 0.15, z as f32 * 0.5)
                .scale(0.1, 0.1, 0.1)
                .mesh_sphere()
                .material(grid_material.clone())
                .build();
        }
    }

    // ===== DIAGONAL LINES (worst case for aliasing) =====
    // 45-degree angles are the worst case for stair-stepping artifacts
    let diagonal_material = Material {
        base_color: Vec4::new(0.1, 0.5, 0.9, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };

    // Diagonal beam at 45 degrees - worst case for aliasing
    scene
        .spawn("Diagonal Beam")
        .position(0.0, 2.0, 3.0)
        .rotation_euler(0.0, 0.0, 0.785) // 45 degrees (PI/4 radians)
        .scale(0.08, 5.0, 0.08)
        .mesh_cube()
        .material(diagonal_material.clone())
        .build();

    // Additional diagonal beam at different angle
    scene
        .spawn("Diagonal Beam 2")
        .position(2.0, 2.0, 3.0)
        .rotation_euler(0.0, 0.0, 0.524) // 30 degrees
        .scale(0.08, 4.0, 0.08)
        .mesh_cube()
        .material(diagonal_material)
        .build();

    // ===== WIRE FRAME STRUCTURE (additional thin geometry) =====
    // Thin horizontal bars connecting vertical elements
    let wire_material = Material {
        base_color: Vec4::new(0.7, 0.7, 0.2, 1.0),
        metallic: 0.6,
        roughness: 0.3,
        ..Default::default()
    };

    // Horizontal thin bars
    for i in 0..3 {
        let height = 1.0 + i as f32 * 1.2;
        scene
            .spawn(format!("Wire H{i}"))
            .position(-4.0, height, -3.0)
            .scale(4.0, 0.03, 0.03) // Very thin horizontal
            .mesh_cube()
            .material(wire_material.clone())
            .build();
    }

    // ===== CHECKERBOARD PATTERN (additional aliasing test) =====
    // Small checkerboard cubes for pattern aliasing
    let checker_black = Material {
        base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };
    let checker_white = Material {
        base_color: Vec4::new(0.9, 0.9, 0.9, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };

    // Create a small checkerboard pattern
    for x in 0..4 {
        for z in 0..4 {
            let is_white = (x + z) % 2 == 0;
            let material = if is_white {
                checker_white.clone()
            } else {
                checker_black.clone()
            };
            scene
                .spawn(format!("Checker {x}_{z}"))
                .position(-3.0 + x as f32 * 0.25, 0.05, 4.0 + z as f32 * 0.25)
                .scale(0.24, 0.1, 0.24)
                .mesh_cube()
                .material(material)
                .build();
        }
    }

    // ===== LIGHTING =====
    // Good lighting to clearly show the geometry edges

    // Main directional light (sun)
    let sun = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.95, 0.9),
    )
    .with_intensity(1.5);
    scene
        .spawn("Sun")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &sun)
        .build();

    // Fill light from the opposite side
    let fill_light = PointLight::new(Vec3::new(0.8, 0.85, 1.0), 15.0).with_intensity(0.8);
    scene
        .spawn("Fill Light")
        .position(5.0, 3.0, 5.0)
        .component("PointLight", &fill_light)
        .build();

    // Ambient light for overall visibility
    let ambient = AmbientLight::new(Vec3::new(0.3, 0.35, 0.4), 0.3);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!("TAA scene created with {} entities", scene.entities.len());
    log::info!("TAA test elements:");
    log::info!("  - 11 thin vertical poles (edge aliasing)");
    log::info!("  - 8 high-contrast stripes (edge flickering)");
    log::info!("  - 49 small grid spheres (sub-pixel stability)");
    log::info!("  - 2 diagonal beams (45/30 degree worst case)");
    log::info!("  - 3 thin horizontal wires");
    log::info!("  - 16 checkerboard tiles (pattern aliasing)");
    log::info!("");
    log::info!("Press T to toggle TAA on/off");
    log::info!("Press F to toggle FXAA on/off");

    scene
}
