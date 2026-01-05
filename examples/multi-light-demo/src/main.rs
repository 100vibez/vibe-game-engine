//! Multi-Light Demo - Showcases all light types working together.
//!
#![allow(unused_must_use)]
#![allow(clippy::cast_precision_loss)] // Safe for small loop indices
//!
//! This example demonstrates the full lighting capabilities of the Vibe engine
//! by combining multiple instances of each light type in a single scene.
//!
//! # Light Types Demonstrated
//!
//! - **Directional Lights** (up to 4): Sun and moon simulation with multiple
//!   parallel light sources combining to create realistic outdoor lighting
//! - **Point Lights** (many): Chandelier arrangement, street lamps, and
//!   colorful accent lights showing omnidirectional illumination
//! - **Spot Lights**: Stage spotlights and flashlight-style beams with
//!   visible inner/outer angle falloff
//! - **Ambient Light**: Low-level global illumination with subtle color tint
//!
//! # Scene Objects
//!
//! - Central statue (sphere stack) as the focal point for all lights
//! - Ground plane showing light pools and color mixing
//! - Corner pillars showing light bounce areas
//! - Distributed spheres demonstrating light contribution at various positions

use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Material;

fn main() {
    env_logger::init();
    log::info!("Multi-Light Demo - All Light Types Showcase");

    let scene = create_multi_light_scene();

    Game::new()
        .title("Multi-Light Demo - All Light Types")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a comprehensive scene demonstrating all light types.
#[allow(clippy::too_many_lines)]
fn create_multi_light_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Multi-Light Demo");

    // ===== CAMERA =====
    scene
        .spawn_camera()
        .position(0.0, 6.0, 12.0)
        .looking_at(Vec3::new(0.0, 1.5, 0.0))
        .build();

    // ===== GROUND PLANE =====
    // Large ground to show light pools
    let ground_material = Material {
        base_color: Vec4::new(0.25, 0.25, 0.25, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn("Ground")
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .mesh_plane()
        .material(&ground_material)
        .build();

    // ===== CENTRAL STATUE (sphere stack) =====
    create_central_statue(&mut scene);

    // ===== CORNER PILLARS =====
    create_corner_pillars(&mut scene);

    // ===== DISTRIBUTED SPHERES =====
    create_distributed_spheres(&mut scene);

    // ===== BACK WALLS =====
    create_back_walls(&mut scene);

    // =========================================================================
    // LIGHTING SETUP
    // =========================================================================

    // ===== AMBIENT LIGHT =====
    // Very low ambient to make other lights visible, with slight warm tint
    let ambient = AmbientLight::new(
        Vec3::new(0.95, 0.90, 0.85), // Warm white tint
        0.08,                        // Very low intensity
    );
    scene
        .spawn("Ambient Light")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    // ===== DIRECTIONAL LIGHTS (up to 4) =====
    create_directional_lights(&mut scene);

    // ===== POINT LIGHTS =====
    create_chandelier_lights(&mut scene);
    create_street_lamp_lights(&mut scene);
    create_colorful_accent_lights(&mut scene);

    // ===== SPOT LIGHTS =====
    create_stage_spotlights(&mut scene);
    create_flashlight_beam(&mut scene);

    log::info!(
        "Multi-light scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Directional Lights: 2 (sun + moon)");
    log::info!("Point Lights: 16 (8 chandelier + 4 street lamps + 4 accents)");
    log::info!("Spot Lights: 4 (3 stage + 1 flashlight)");
    log::info!("Ambient Light: 1 (warm tint, low intensity)");

    scene
}

/// Creates the central statue - a stack of spheres as the focal point.
fn create_central_statue(scene: &mut SceneDocument) {
    // Base sphere - large, rough stone
    let stone_material = Material {
        base_color: Vec4::new(0.5, 0.48, 0.45, 1.0),
        metallic: 0.0,
        roughness: 0.85,
        ..Default::default()
    };
    scene
        .spawn("Statue Base")
        .position(0.0, 0.6, 0.0)
        .scale(1.2, 1.2, 1.2)
        .mesh_sphere()
        .material(&stone_material.clone())
        .build();

    // Middle sphere - polished metal
    let metal_material = Material {
        base_color: Vec4::new(0.9, 0.85, 0.7, 1.0),
        metallic: 1.0,
        roughness: 0.15,
        ..Default::default()
    };
    scene
        .spawn("Statue Middle")
        .position(0.0, 1.8, 0.0)
        .scale(0.9, 0.9, 0.9)
        .mesh_sphere()
        .material(&metal_material)
        .build();

    // Top sphere - glowing crystal
    let crystal_material = Material {
        base_color: Vec4::new(0.8, 0.9, 1.0, 1.0),
        metallic: 0.3,
        roughness: 0.1,
        emissive: Vec3::new(0.3, 0.5, 0.8),
        emissive_intensity: 1.5,
        ..Default::default()
    };
    scene
        .spawn("Statue Top Crystal")
        .position(0.0, 2.8, 0.0)
        .scale(0.6, 0.6, 0.6)
        .mesh_sphere()
        .material(&crystal_material)
        .build();

    // Pedestal cube
    scene
        .spawn("Statue Pedestal")
        .position(0.0, 0.15, 0.0)
        .scale(1.5, 0.3, 1.5)
        .mesh_cube()
        .material(&stone_material)
        .build();
}

/// Creates corner pillars to show light bounce and shadows.
fn create_corner_pillars(scene: &mut SceneDocument) {
    let pillar_material = Material {
        base_color: Vec4::new(0.6, 0.55, 0.5, 1.0),
        metallic: 0.0,
        roughness: 0.7,
        ..Default::default()
    };

    let positions = [
        (-5.0, 0.0, -5.0),
        (5.0, 0.0, -5.0),
        (-5.0, 0.0, 5.0),
        (5.0, 0.0, 5.0),
    ];

    for (i, &(x, _, z)) in positions.iter().enumerate() {
        scene
            .spawn(format!("Pillar {}", i + 1))
            .position(x, 1.5, z)
            .scale(0.5, 3.0, 0.5)
            .mesh_cube()
            .material(&pillar_material.clone())
            .build();
    }
}

/// Creates distributed spheres to show light contribution at various positions.
fn create_distributed_spheres(scene: &mut SceneDocument) {
    let sphere_material = Material {
        base_color: Vec4::new(0.9, 0.9, 0.9, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };

    // Ring of spheres around the statue
    let radius = 3.5;
    for i in 0..8 {
        let angle = (i as f32) * PI / 4.0;
        let x = angle.cos() * radius;
        let z = angle.sin() * radius;
        scene
            .spawn(format!("Ring Sphere {}", i + 1))
            .position(x, 0.4, z)
            .scale(0.4, 0.4, 0.4)
            .mesh_sphere()
            .material(&sphere_material.clone())
            .build();
    }

    // Outer spheres at varying heights
    let outer_positions = [
        (-4.0, 0.5, 0.0),
        (4.0, 0.5, 0.0),
        (0.0, 0.5, -4.0),
        (0.0, 0.5, 4.0),
        (-3.0, 1.0, -3.0),
        (3.0, 1.0, -3.0),
    ];

    for (i, &(x, y, z)) in outer_positions.iter().enumerate() {
        scene
            .spawn(format!("Outer Sphere {}", i + 1))
            .position(x, y, z)
            .scale(0.5, 0.5, 0.5)
            .mesh_sphere()
            .material(&sphere_material.clone())
            .build();
    }
}

/// Creates back walls to show light projection.
fn create_back_walls(scene: &mut SceneDocument) {
    let wall_material = Material {
        base_color: Vec4::new(0.4, 0.4, 0.42, 1.0),
        metallic: 0.0,
        roughness: 0.95,
        ..Default::default()
    };

    // Back wall
    scene
        .spawn("Back Wall")
        .position(0.0, 2.0, -8.0)
        .scale(16.0, 4.0, 0.2)
        .mesh_cube()
        .material(&wall_material.clone())
        .build();

    // Side walls
    scene
        .spawn("Left Wall")
        .position(-8.0, 2.0, 0.0)
        .scale(0.2, 4.0, 16.0)
        .mesh_cube()
        .material(&wall_material.clone())
        .build();

    scene
        .spawn("Right Wall")
        .position(8.0, 2.0, 0.0)
        .scale(0.2, 4.0, 16.0)
        .mesh_cube()
        .material(&wall_material)
        .build();
}

/// Creates directional lights - sun and moon.
fn create_directional_lights(scene: &mut SceneDocument) {
    // Main sun - warm white from upper-left
    let sun = DirectionalLight::new(
        Vec3::new(-0.6, -0.8, -0.3).normalize(),
        Vec3::new(1.0, 0.95, 0.85), // Warm white sunlight
    )
    .with_intensity(0.9);
    scene
        .spawn("Sun Light")
        .position(10.0, 15.0, 5.0)
        .component("DirectionalLight", &sun)
        .build();

    // Moon fill - cool blue from opposite side, lower intensity
    let moon = DirectionalLight::new(
        Vec3::new(0.5, -0.6, 0.4).normalize(),
        Vec3::new(0.6, 0.7, 1.0), // Cool blue moonlight
    )
    .with_intensity(0.25);
    scene
        .spawn("Moon Light")
        .position(-10.0, 12.0, -5.0)
        .component("DirectionalLight", &moon)
        .build();

    log::info!("Created 2 directional lights: Sun (warm white) + Moon (cool blue)");
}

/// Creates a chandelier-like arrangement of point lights in a circle.
fn create_chandelier_lights(scene: &mut SceneDocument) {
    let chandelier_height = 5.0;
    let chandelier_radius = 2.5;

    for i in 0..8 {
        let angle = (i as f32) * PI / 4.0;
        let x = angle.cos() * chandelier_radius;
        let z = angle.sin() * chandelier_radius;

        // Alternate between warm and slightly cooler tones
        let color = if i % 2 == 0 {
            Vec3::new(1.0, 0.9, 0.7) // Warm
        } else {
            Vec3::new(0.95, 0.95, 0.85) // Neutral warm
        };

        let chandelier_light = PointLight::new(color, 6.0).with_intensity(0.8);

        scene
            .spawn(format!("Chandelier Light {}", i + 1))
            .position(x, chandelier_height, z)
            .component("PointLight", &chandelier_light)
            .build();

        // Small emissive sphere to visualize the light source
        let bulb_material = Material {
            base_color: Vec4::new(color.x, color.y, color.z, 1.0),
            metallic: 0.0,
            roughness: 1.0,
            emissive: color,
            emissive_intensity: 3.0,
            ..Default::default()
        };
        scene
            .spawn(format!("Chandelier Bulb {}", i + 1))
            .position(x, chandelier_height, z)
            .scale(0.1, 0.1, 0.1)
            .mesh_sphere()
            .material(&bulb_material)
            .build();
    }

    log::info!("Created 8 chandelier point lights in circular arrangement");
}

/// Creates street lamp post lights at corners.
fn create_street_lamp_lights(scene: &mut SceneDocument) {
    let lamp_positions = [
        (-6.0, 3.5, -6.0),
        (6.0, 3.5, -6.0),
        (-6.0, 3.5, 6.0),
        (6.0, 3.5, 6.0),
    ];

    // Warm sodium vapor lamp color
    let lamp_color = Vec3::new(1.0, 0.8, 0.4);

    for (i, &(x, y, z)) in lamp_positions.iter().enumerate() {
        let street_lamp = PointLight::new(lamp_color, 8.0).with_intensity(1.2);

        scene
            .spawn(format!("Street Lamp {}", i + 1))
            .position(x, y, z)
            .component("PointLight", &street_lamp)
            .build();

        // Lamp post visualization
        let post_material = Material {
            base_color: Vec4::new(0.2, 0.2, 0.2, 1.0),
            metallic: 0.8,
            roughness: 0.4,
            ..Default::default()
        };
        scene
            .spawn(format!("Lamp Post {}", i + 1))
            .position(x, 1.75, z)
            .scale(0.1, 3.5, 0.1)
            .mesh_cube()
            .material(&post_material)
            .build();

        // Lamp head
        let lamp_material = Material {
            base_color: Vec4::new(lamp_color.x, lamp_color.y, lamp_color.z, 1.0),
            metallic: 0.0,
            roughness: 1.0,
            emissive: lamp_color,
            emissive_intensity: 4.0,
            ..Default::default()
        };
        scene
            .spawn(format!("Lamp Head {}", i + 1))
            .position(x, y, z)
            .scale(0.2, 0.15, 0.2)
            .mesh_sphere()
            .material(&lamp_material)
            .build();
    }

    log::info!("Created 4 street lamp point lights at corners");
}

/// Creates colorful accent lights demonstrating different colors.
fn create_colorful_accent_lights(scene: &mut SceneDocument) {
    let accent_lights = [
        ((-3.0, 0.5, 3.0), Vec3::new(1.0, 0.2, 0.2), "Red"), // Red
        ((3.0, 0.5, 3.0), Vec3::new(0.2, 1.0, 0.2), "Green"), // Green
        ((-3.0, 0.5, -3.0), Vec3::new(0.2, 0.4, 1.0), "Blue"), // Blue
        ((3.0, 0.5, -3.0), Vec3::new(1.0, 1.0, 0.2), "Yellow"), // Yellow
    ];

    for ((x, y, z), color, name) in accent_lights {
        let accent_light = PointLight::new(color, 4.0).with_intensity(1.5);

        scene
            .spawn(format!("{name} Accent Light"))
            .position(x, y, z)
            .component("PointLight", &accent_light)
            .build();

        // Small glowing orb to visualize
        let orb_material = Material {
            base_color: Vec4::new(color.x, color.y, color.z, 1.0),
            metallic: 0.0,
            roughness: 1.0,
            emissive: color,
            emissive_intensity: 5.0,
            ..Default::default()
        };
        scene
            .spawn(format!("{name} Orb"))
            .position(x, y, z)
            .scale(0.15, 0.15, 0.15)
            .mesh_sphere()
            .material(&orb_material)
            .build();
    }

    log::info!("Created 4 colorful accent point lights (red, green, blue, yellow)");
}

/// Creates stage spotlights pointing at the central statue.
fn create_stage_spotlights(scene: &mut SceneDocument) {
    // Three spotlights from different angles pointing at center
    let spotlight_configs = [
        // (position, target, color, name)
        (
            Vec3::new(-4.0, 6.0, 4.0),
            Vec3::new(0.0, 1.5, 0.0),
            Vec3::new(1.0, 0.95, 0.9),
            "Stage Spot Left",
        ),
        (
            Vec3::new(4.0, 6.0, 4.0),
            Vec3::new(0.0, 1.5, 0.0),
            Vec3::new(0.9, 0.95, 1.0),
            "Stage Spot Right",
        ),
        (
            Vec3::new(0.0, 7.0, 6.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(1.0, 1.0, 0.95),
            "Stage Spot Center",
        ),
    ];

    for (position, target, color, name) in spotlight_configs {
        let direction = (target - position).normalize();

        // Wide outer angle, narrow inner angle for visible falloff
        let spotlight = SpotLight::new(
            direction,
            color,
            12.0,     // Range
            PI / 6.0, // Outer angle (~30 degrees)
        )
        .with_inner_angle(PI / 10.0) // Inner angle (~18 degrees)
        .with_intensity(2.5);

        scene
            .spawn(name)
            .position(position.x, position.y, position.z)
            .component("SpotLight", &spotlight)
            .build();

        // Spotlight housing visualization
        let housing_material = Material {
            base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
            metallic: 0.9,
            roughness: 0.3,
            ..Default::default()
        };
        scene
            .spawn(format!("{name} Housing"))
            .position(position.x, position.y, position.z)
            .scale(0.3, 0.2, 0.3)
            .mesh_cube()
            .material(&housing_material)
            .build();
    }

    log::info!("Created 3 stage spotlights pointing at central statue");
}

/// Creates a flashlight-style focused beam spotlight.
fn create_flashlight_beam(scene: &mut SceneDocument) {
    // Flashlight from the front, pointing at statue with narrow beam
    let position = Vec3::new(0.0, 2.0, 8.0);
    let target = Vec3::new(0.0, 1.5, 0.0);
    let direction = (target - position).normalize();

    let flashlight = SpotLight::new(
        direction,
        Vec3::new(1.0, 1.0, 0.98), // Slightly cool white
        15.0,                      // Long range
        PI / 12.0,                 // Narrow outer angle (~15 degrees)
    )
    .with_inner_angle(PI / 20.0) // Very narrow inner (~9 degrees)
    .with_intensity(3.0);

    scene
        .spawn("Flashlight Beam")
        .position(position.x, position.y, position.z)
        .component("SpotLight", &flashlight)
        .build();

    // Flashlight body visualization
    let flashlight_material = Material {
        base_color: Vec4::new(0.15, 0.15, 0.15, 1.0),
        metallic: 0.7,
        roughness: 0.4,
        ..Default::default()
    };
    scene
        .spawn("Flashlight Body")
        .position(position.x, position.y, position.z + 0.3)
        .scale(0.15, 0.15, 0.4)
        .mesh_cube()
        .material(&flashlight_material)
        .build();

    // Flashlight lens (glowing)
    let lens_material = Material {
        base_color: Vec4::new(1.0, 1.0, 0.98, 1.0),
        metallic: 0.0,
        roughness: 0.1,
        emissive: Vec3::new(1.0, 1.0, 0.98),
        emissive_intensity: 2.0,
        ..Default::default()
    };
    scene
        .spawn("Flashlight Lens")
        .position(position.x, position.y, position.z)
        .scale(0.1, 0.1, 0.05)
        .mesh_sphere()
        .material(&lens_material)
        .build();

    log::info!("Created flashlight-style spotlight with narrow focused beam");
}
