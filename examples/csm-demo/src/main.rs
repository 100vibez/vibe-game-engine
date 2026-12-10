//! CSM Demo - Demonstrates Cascaded Shadow Maps.
//!
//! This example showcases Cascaded Shadow Maps (CSM) for high-quality shadows
//! across large distances. CSM splits the view frustum into multiple cascades,
//! each with its own shadow map, providing better quality near the camera.
//!
//! # Features Demonstrated
//!
//! - Multiple shadow cascades (1-4 configurable)
//! - Quality presets (Low, Medium, High, Ultra)
//! - Cascade split visualization (different colors per cascade)
//! - Shadow distance configuration
//! - Shadow quality at varying distances
//!
//! # Configuration
//!
//! The cascades are the settings of the shadows of the sun in the configuration:
//! ```ignore
//! use vibe_engine::prelude::*;
//! use vibe_engine::renderer::{QualityTier, SunShadows};
//!
//! let mut config = RenderConfig::default();
//! config.sun_shadows = SunShadows::of(QualityTier::High);
//! ```

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{LampShadows, Material, QualityTier, SunShadows};

fn main() {
    env_logger::init();
    log::info!("CSM Demo - Cascaded Shadow Maps Showcase");

    // Log available CSM quality presets
    log::info!("CSM Quality Presets:");
    log::info!("  - Low: 1 cascade, 50m distance, 1024px");
    log::info!("  - Medium: 2 cascades, 100m distance, 2048px");
    log::info!("  - High: 3 cascades, 200m distance, 2048px");
    log::info!("  - Ultra: 4 cascades, 500m distance, 4096px");

    let scene = create_csm_scene();
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        ..Default::default()
    };

    Game::new()
        .title("CSM Demo - Cascaded Shadow Maps")
        .window_size(1280, 720)
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}

/// Creates a scene designed to show CSM features across multiple distance ranges.
#[allow(clippy::too_many_lines)]
fn create_csm_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("CSM Demo");

    // ===== CAMERA =====
    // Position camera to see objects at various distances
    scene
        .spawn_camera()
        .position(0.0, 5.0, 15.0)
        .looking_at(Vec3::new(0.0, 0.0, -20.0))
        .build();

    // ===== GROUND PLANE (Shadow Receiver) =====
    // Large ground plane extending far into the distance
    let ground_material = Material {
        base_color: Vec4::new(0.35, 0.4, 0.35, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn("Ground")
        .position(0.0, 0.0, 0.0)
        .scale(200.0, 1.0, 200.0)
        .mesh_cube()
        .material(ground_material)
        .build();

    // ===== NEAR OBJECTS (Cascade 0 - Highest detail) =====
    // Objects within ~10m of camera
    let near_material = Material {
        base_color: Vec4::new(0.9, 0.3, 0.3, 1.0), // Red = near
        metallic: 0.2,
        roughness: 0.5,
        ..Default::default()
    };

    for i in 0..4 {
        let angle = (i as f32) * PI / 2.0;
        let x = angle.cos() * 5.0;
        let z = angle.sin() * 5.0;
        scene
            .spawn(&format!("Near Pillar {}", i + 1))
            .position(x, 1.5, z)
            .scale(0.5, 3.0, 0.5)
            .mesh_cube()
            .material(near_material.clone())
            .build();
    }

    // ===== MID-RANGE OBJECTS (Cascade 1 - Medium detail) =====
    // Objects at ~20-50m
    let mid_material = Material {
        base_color: Vec4::new(0.3, 0.9, 0.3, 1.0), // Green = mid-range
        metallic: 0.2,
        roughness: 0.5,
        ..Default::default()
    };

    for i in 0..6 {
        let angle = (i as f32) * PI / 3.0;
        let radius = 25.0 + (i as f32) * 5.0;
        let x = angle.cos() * radius;
        let z = -angle.sin() * radius;
        scene
            .spawn(&format!("Mid Pillar {}", i + 1))
            .position(x, 2.0, z)
            .scale(1.0, 4.0, 1.0)
            .mesh_cube()
            .material(mid_material.clone())
            .build();
    }

    // ===== FAR OBJECTS (Cascade 2 - Lower detail) =====
    // Objects at ~50-100m
    let far_material = Material {
        base_color: Vec4::new(0.3, 0.3, 0.9, 1.0), // Blue = far
        metallic: 0.2,
        roughness: 0.5,
        ..Default::default()
    };

    for i in 0..8 {
        let angle = (i as f32) * PI / 4.0;
        let radius = 70.0;
        let x = angle.cos() * radius;
        let z = -angle.sin() * radius;
        scene
            .spawn(&format!("Far Tower {}", i + 1))
            .position(x, 4.0, z)
            .scale(2.0, 8.0, 2.0)
            .mesh_cube()
            .material(far_material.clone())
            .build();
    }

    // ===== DISTANT OBJECTS (Cascade 3 - Lowest detail) =====
    // Objects at 100m+
    let distant_material = Material {
        base_color: Vec4::new(0.8, 0.8, 0.3, 1.0), // Yellow = distant
        metallic: 0.1,
        roughness: 0.6,
        ..Default::default()
    };

    for i in 0..4 {
        let angle = (i as f32) * PI / 2.0 + PI / 4.0;
        let radius = 150.0;
        let x = angle.cos() * radius;
        let z = -angle.sin() * radius;
        scene
            .spawn(&format!("Distant Structure {}", i + 1))
            .position(x, 10.0, z)
            .scale(5.0, 20.0, 5.0)
            .mesh_cube()
            .material(distant_material.clone())
            .build();
    }

    // ===== REFERENCE LINE =====
    // Line of objects stretching into the distance to show cascade transitions
    let marker_material = Material {
        base_color: Vec4::new(0.9, 0.9, 0.9, 1.0),
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };

    for i in 0..20 {
        let z = -(i as f32) * 10.0;
        scene
            .spawn(&format!("Distance Marker {}", i + 1))
            .position(0.0, 0.5, z)
            .scale(0.3, 1.0, 0.3)
            .mesh_cube()
            .material(marker_material.clone())
            .build();
    }

    // ===== LIGHTING =====
    // Sun-like directional light creating long shadows
    let sun = DirectionalLight::new(
        Vec3::new(-0.4, -1.0, -0.6).normalize(),
        Vec3::new(1.0, 0.95, 0.85),
    )
    .with_intensity(1.5)
    .with_shadows(true)
    .with_shadow_resolution(2048)
    .with_shadow_distance(200.0);
    scene
        .spawn("Sun")
        .position(100.0, 200.0, 100.0)
        .component("DirectionalLight", &sun)
        .build();

    // Ambient fill
    let ambient = AmbientLight::new(Vec3::new(0.3, 0.35, 0.4), 0.4);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!("CSM scene created with {} entities", scene.entities.len());
    log::info!("Color coding:");
    log::info!("  - RED: Near objects (Cascade 0)");
    log::info!("  - GREEN: Mid-range objects (Cascade 1)");
    log::info!("  - BLUE: Far objects (Cascade 2)");
    log::info!("  - YELLOW: Distant objects (Cascade 3)");

    scene
}
