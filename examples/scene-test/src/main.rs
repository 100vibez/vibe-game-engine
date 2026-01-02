//! Scene Serialization Test - Comprehensive test of the SceneDocument API.
//!
//! This example demonstrates and validates all features of the scene serialization system:
//! - Entity creation with all component types
//! - Entity hierarchy (parent/child relationships)
//! - All primitive mesh types (cube, sphere, plane, cylinder, capsule)
//! - Full PBR material properties
//! - All light types (directional, point, spot, ambient)
//! - Camera setup with perspective and orthographic projections
//! - Scene serialization to JSON
//!
//! Run with: `cargo run -p scene-test`

use serde::Serialize;
use std::f32::consts::PI;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{Camera, Material, Projection};

fn main() {
    env_logger::init();
    log::info!("Scene Serialization Test");
    log::info!("========================");

    // Build a comprehensive test scene
    let scene = build_test_scene();

    // Test serialization
    test_serialization(&scene);

    // Run the game with the scene
    Game::new()
        .title("Scene Serialization Test")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Builds a comprehensive test scene demonstrating all SceneDocument API features.
fn build_test_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Scene API Test");
    scene.description = Some("Comprehensive test of all SceneDocument features".to_string());

    log::info!("Building test scene...");

    // ===== CAMERA TESTS =====
    test_cameras(&mut scene);

    // ===== HIERARCHY TESTS =====
    test_hierarchy(&mut scene);

    // ===== MESH PRIMITIVE TESTS =====
    test_mesh_primitives(&mut scene);

    // ===== MATERIAL TESTS =====
    test_materials(&mut scene);

    // ===== LIGHT TESTS =====
    test_lights(&mut scene);

    // ===== PHYSICS TESTS =====
    test_physics(&mut scene);

    // ===== TAG AND CUSTOM COMPONENT TESTS =====
    test_tags_and_custom_components(&mut scene);

    log::info!("Scene built with {} entities", scene.entities.len());

    scene
}

/// Tests camera setup with different projections.
fn test_cameras(scene: &mut SceneDocument) {
    log::info!("Testing cameras...");

    // Main perspective camera
    let camera_id = scene
        .spawn_camera()
        .position(0.0, 5.0, 12.0)
        .looking_at(Vec3::ZERO)
        .build();
    log::info!("  Perspective camera: {}", camera_id);

    // Test custom camera with explicit projection
    let custom_camera = Camera {
        projection: Projection::Perspective {
            fov: 75.0_f32.to_radians(),
            aspect: 16.0 / 9.0,
            near: 0.01,
            far: 2000.0,
        },
        ..Default::default()
    };
    let custom_cam_id = scene
        .spawn("Custom Perspective Camera")
        .position(10.0, 5.0, 10.0)
        .looking_at(Vec3::ZERO)
        .camera(custom_camera)
        .build();
    log::info!("  Custom perspective camera: {}", custom_cam_id);

    // Test orthographic camera
    let ortho_cam_id = scene
        .spawn("Orthographic Camera")
        .position(0.0, 20.0, 0.0)
        .rotation_degrees(-90.0, 0.0, 0.0) // Looking down
        .camera_orthographic(20.0)
        .build();
    log::info!("  Orthographic camera: {}", ortho_cam_id);
}

/// Tests entity hierarchy with parent/child relationships.
fn test_hierarchy(scene: &mut SceneDocument) {
    log::info!("Testing hierarchy...");

    // Create a parent entity
    let parent_id = scene
        .spawn("Hierarchy Parent")
        .position(-5.0, 1.0, -3.0)
        .mesh_cube()
        .color(Color::rgba(0.8, 0.2, 0.2, 1.0))
        .build();
    log::info!("  Parent: {}", parent_id);

    // Create child entities with parent reference
    let child1_id = scene
        .spawn("Child 1 - Sphere")
        .position(2.0, 0.0, 0.0) // Relative to parent
        .parent(parent_id)
        .mesh_sphere()
        .color(Color::rgba(0.2, 0.8, 0.2, 1.0))
        .build();
    log::info!("  Child 1: {}", child1_id);

    let child2_id = scene
        .spawn("Child 2 - Cube")
        .position(0.0, 2.0, 0.0) // Above parent
        .parent(parent_id)
        .mesh_cube()
        .uniform_scale(0.5)
        .color(Color::rgba(0.2, 0.2, 0.8, 1.0))
        .build();
    log::info!("  Child 2: {}", child2_id);

    // Nested hierarchy - grandchild
    let grandchild_id = scene
        .spawn("Grandchild")
        .position(1.0, 0.0, 0.0)
        .parent(child1_id)
        .mesh_cube()
        .uniform_scale(0.3)
        .color(Color::YELLOW)
        .build();
    log::info!("  Grandchild: {}", grandchild_id);
}

/// Tests all primitive mesh types.
fn test_mesh_primitives(scene: &mut SceneDocument) {
    log::info!("Testing mesh primitives...");

    // Ground plane
    let ground_id = scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .color(Color::rgba(0.4, 0.4, 0.4, 1.0))
        .build();
    log::info!("  Plane (ground): {}", ground_id);

    // Cube
    let cube_id = scene
        .spawn_cube()
        .position(-6.0, 0.5, 3.0)
        .color(Color::RED)
        .build();
    log::info!("  Cube: {}", cube_id);

    // Sphere
    let sphere_id = scene
        .spawn_sphere()
        .position(-3.0, 0.5, 3.0)
        .color(Color::GREEN)
        .build();
    log::info!("  Sphere: {}", sphere_id);

    // Cylinder
    let cylinder_id = scene
        .spawn("Cylinder")
        .position(0.0, 0.75, 3.0)
        .mesh_cylinder(0.5, 1.5)
        .color(Color::BLUE)
        .build();
    log::info!("  Cylinder: {}", cylinder_id);

    // Capsule
    let capsule_id = scene
        .spawn("Capsule")
        .position(3.0, 1.0, 3.0)
        .mesh_capsule(0.4, 1.0)
        .color(Color::rgba(1.0, 0.5, 0.0, 1.0)) // Orange
        .build();
    log::info!("  Capsule: {}", capsule_id);

    // Rotated cube to test rotation
    let rotated_cube_id = scene
        .spawn("Rotated Cube")
        .position(6.0, 0.5, 3.0)
        .rotation_degrees(0.0, 45.0, 0.0)
        .mesh_cube()
        .color(Color::rgba(0.8, 0.0, 0.8, 1.0)) // Magenta
        .build();
    log::info!("  Rotated Cube: {}", rotated_cube_id);

    // Scaled non-uniformly
    let scaled_cube_id = scene
        .spawn("Non-Uniform Scaled Cube")
        .position(0.0, 1.0, 6.0)
        .scale(2.0, 0.5, 1.0)
        .mesh_cube()
        .color(Color::rgba(0.0, 0.8, 0.8, 1.0)) // Cyan
        .build();
    log::info!("  Non-uniform scaled cube: {}", scaled_cube_id);
}

/// Tests all material properties.
fn test_materials(scene: &mut SceneDocument) {
    log::info!("Testing materials...");

    // Full PBR material with all properties
    let full_pbr = Material {
        base_color: Vec4::new(0.9, 0.4, 0.1, 1.0), // Orange
        metallic: 0.8,
        roughness: 0.2,
        emissive: Vec3::new(0.1, 0.05, 0.0),
        emissive_intensity: 1.5,
        normal_scale: 1.0,
        ao_strength: 1.0,
        alpha_cutoff: None,
        ..Default::default()
    };
    let full_pbr_id = scene
        .spawn("Full PBR Material")
        .position(-4.0, 1.0, 0.0)
        .mesh_sphere()
        .material(full_pbr)
        .build();
    log::info!("  Full PBR: {}", full_pbr_id);

    // Highly metallic (polished metal)
    let metallic = Material {
        base_color: Vec4::new(0.95, 0.93, 0.88, 1.0), // Silver
        metallic: 1.0,
        roughness: 0.05,
        ..Default::default()
    };
    let metallic_id = scene
        .spawn("Polished Metal")
        .position(-2.0, 1.0, 0.0)
        .mesh_sphere()
        .material(metallic)
        .build();
    log::info!("  Polished metal: {}", metallic_id);

    // Rough non-metallic (matte plastic)
    let matte = Material {
        base_color: Vec4::new(0.2, 0.5, 0.8, 1.0), // Blue
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };
    let matte_id = scene
        .spawn("Matte Plastic")
        .position(0.0, 1.0, 0.0)
        .mesh_sphere()
        .material(matte)
        .build();
    log::info!("  Matte plastic: {}", matte_id);

    // Emissive material (glowing)
    let emissive = Material {
        base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(0.0, 1.0, 0.5), // Green glow
        emissive_intensity: 3.0,
        ..Default::default()
    };
    let emissive_id = scene
        .spawn("Emissive Glow")
        .position(2.0, 1.0, 0.0)
        .mesh_sphere()
        .material(emissive)
        .build();
    log::info!("  Emissive: {}", emissive_id);

    // Transparent material (with alpha)
    let transparent = Material {
        base_color: Vec4::new(0.8, 0.2, 0.2, 0.5), // Semi-transparent red
        metallic: 0.0,
        roughness: 0.3,
        ..Default::default()
    };
    let transparent_id = scene
        .spawn("Transparent")
        .position(4.0, 1.0, 0.0)
        .mesh_sphere()
        .material(transparent)
        .build();
    log::info!("  Transparent: {}", transparent_id);

    // Material with texture paths (textures won't load, but tests serialization)
    let textured = Material {
        base_color: Vec4::ONE,
        base_color_texture: Some("textures/albedo.png".to_string()),
        normal_texture: Some("textures/normal.png".to_string()),
        metallic_roughness_texture: Some("textures/metallic_roughness.png".to_string()),
        emissive_texture: Some("textures/emissive.png".to_string()),
        ao_texture: Some("textures/ao.png".to_string()),
        ..Default::default()
    };
    let textured_id = scene
        .spawn("Textured Material (paths only)")
        .position(6.0, 1.0, 0.0)
        .mesh_cube()
        .material(textured)
        .build();
    log::info!("  Textured (paths): {}", textured_id);
}

/// Tests all light types.
fn test_lights(scene: &mut SceneDocument) {
    log::info!("Testing lights...");

    // Directional light (sun)
    let sun = DirectionalLight::new(
        Vec3::new(-0.5, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.95, 0.9), // Warm white
    )
    .with_intensity(1.0);
    let sun_id = scene
        .spawn("Directional Light (Sun)")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &sun)
        .build();
    log::info!("  Directional (sun): {}", sun_id);

    // Point light - Red
    let red_point = PointLight::new(Vec3::new(1.0, 0.2, 0.2), 10.0).with_intensity(2.0);
    let red_point_id = scene
        .spawn("Red Point Light")
        .position(-6.0, 3.0, 0.0)
        .component("PointLight", &red_point)
        .build();
    log::info!("  Point (red): {}", red_point_id);

    // Point light - Blue
    let blue_point = PointLight::new(Vec3::new(0.2, 0.2, 1.0), 10.0).with_intensity(2.0);
    let blue_point_id = scene
        .spawn("Blue Point Light")
        .position(6.0, 3.0, 0.0)
        .component("PointLight", &blue_point)
        .build();
    log::info!("  Point (blue): {}", blue_point_id);

    // Point light - Green
    let green_point = PointLight::new(Vec3::new(0.2, 1.0, 0.2), 8.0).with_intensity(1.5);
    let green_point_id = scene
        .spawn("Green Point Light")
        .position(0.0, 4.0, -5.0)
        .component("PointLight", &green_point)
        .build();
    log::info!("  Point (green): {}", green_point_id);

    // Spot light
    let spotlight = SpotLight::new(
        Vec3::new(0.0, -1.0, 0.2).normalize(), // Pointing down
        Vec3::new(1.0, 1.0, 0.8),              // Warm white
        15.0,                                  // Range
        PI / 6.0,                              // Outer angle (30 degrees)
    )
    .with_intensity(3.0)
    .with_inner_angle(PI / 10.0); // Inner angle (18 degrees)
    let spotlight_id = scene
        .spawn("Spotlight")
        .position(0.0, 6.0, 5.0)
        .component("SpotLight", &spotlight)
        .build();
    log::info!("  Spotlight: {}", spotlight_id);

    // Ambient light
    let ambient = AmbientLight::new(Vec3::new(0.1, 0.1, 0.15), 0.4); // Slight blue tint
    let ambient_id = scene
        .spawn("Ambient Light")
        .component("AmbientLight", &ambient)
        .build();
    log::info!("  Ambient: {}", ambient_id);
}

/// Tests physics components.
fn test_physics(scene: &mut SceneDocument) {
    log::info!("Testing physics components...");

    // Dynamic rigid body with box collider
    let dynamic_box_id = scene
        .spawn("Dynamic Box")
        .position(-3.0, 5.0, -5.0)
        .mesh_cube()
        .color(Color::rgba(0.9, 0.3, 0.3, 1.0))
        .rigid_body(SceneRigidBodyType::Dynamic)
        .collider_box(0.5, 0.5, 0.5)
        .build();
    log::info!("  Dynamic box: {}", dynamic_box_id);

    // Dynamic sphere with sphere collider
    let dynamic_sphere_id = scene
        .spawn("Dynamic Sphere")
        .position(0.0, 5.0, -5.0)
        .mesh_sphere()
        .color(Color::rgba(0.3, 0.9, 0.3, 1.0))
        .rigid_body(SceneRigidBodyType::Dynamic)
        .collider_sphere(0.5)
        .build();
    log::info!("  Dynamic sphere: {}", dynamic_sphere_id);

    // Static platform with box collider
    let static_platform_id = scene
        .spawn("Static Platform")
        .position(0.0, 3.0, -5.0)
        .scale(5.0, 0.2, 2.0)
        .mesh_cube()
        .color(Color::rgba(0.5, 0.5, 0.5, 1.0))
        .rigid_body(SceneRigidBodyType::Static)
        .collider_box(2.5, 0.1, 1.0)
        .build();
    log::info!("  Static platform: {}", static_platform_id);

    // Kinematic body
    let kinematic_id = scene
        .spawn("Kinematic Mover")
        .position(3.0, 5.0, -5.0)
        .mesh_cube()
        .color(Color::rgba(0.3, 0.3, 0.9, 1.0))
        .rigid_body(SceneRigidBodyType::KinematicPositionBased)
        .collider_box(0.5, 0.5, 0.5)
        .build();
    log::info!("  Kinematic: {}", kinematic_id);

    // Capsule collider
    let capsule_collider_id = scene
        .spawn("Capsule Collider Test")
        .position(-6.0, 5.0, -5.0)
        .mesh_capsule(0.4, 1.0)
        .color(Color::rgba(0.9, 0.9, 0.3, 1.0))
        .rigid_body(SceneRigidBodyType::Dynamic)
        .collider_capsule(0.4, 0.5)
        .build();
    log::info!("  Capsule collider: {}", capsule_collider_id);

    // Cylinder collider
    let cylinder_collider_id = scene
        .spawn("Cylinder Collider Test")
        .position(6.0, 5.0, -5.0)
        .mesh_cylinder(0.5, 1.0)
        .color(Color::rgba(0.9, 0.3, 0.9, 1.0))
        .rigid_body(SceneRigidBodyType::Dynamic)
        .collider_cylinder(0.5, 0.5)
        .build();
    log::info!("  Cylinder collider: {}", cylinder_collider_id);
}

/// Tests tags and custom components.
fn test_tags_and_custom_components(scene: &mut SceneDocument) {
    log::info!("Testing tags and custom components...");

    // Entity with multiple tags
    let tagged_id = scene
        .spawn("Tagged Entity")
        .position(5.0, 1.0, -3.0)
        .mesh_cube()
        .color(Color::WHITE)
        .tag("player")
        .tag("controllable")
        .tag("persistent")
        .build();
    log::info!("  Tagged entity: {}", tagged_id);

    // Entity with tags array
    let multi_tagged_id = scene
        .spawn("Multi-Tagged Entity")
        .position(7.0, 1.0, -3.0)
        .mesh_sphere()
        .color(Color::rgba(0.5, 0.5, 1.0, 1.0))
        .tags(["enemy", "ai-controlled", "damageable"])
        .build();
    log::info!("  Multi-tagged entity: {}", multi_tagged_id);

    // Custom component via serialization
    #[derive(Serialize)]
    struct Health {
        current: u32,
        max: u32,
        regeneration_rate: f32,
    }

    #[derive(Serialize)]
    struct Inventory {
        slots: u32,
        items: Vec<String>,
    }

    let custom_components_id = scene
        .spawn("Entity With Custom Components")
        .position(9.0, 1.0, -3.0)
        .mesh_cube()
        .uniform_scale(0.8)
        .color(Color::rgba(1.0, 0.8, 0.0, 1.0)) // Gold
        .component(
            "Health",
            &Health {
                current: 100,
                max: 100,
                regeneration_rate: 0.5,
            },
        )
        .component(
            "Inventory",
            &Inventory {
                slots: 20,
                items: vec![
                    "Sword".to_string(),
                    "Shield".to_string(),
                    "Potion".to_string(),
                ],
            },
        )
        .tag("player")
        .build();
    log::info!("  Custom components entity: {}", custom_components_id);
}

/// Tests scene serialization and validates output.
fn test_serialization(scene: &SceneDocument) {
    log::info!("");
    log::info!("Testing serialization...");

    // Serialize to JSON
    match scene.to_json() {
        Ok(json) => {
            log::info!("  JSON serialization successful!");
            log::info!("  JSON length: {} bytes", json.len());
            log::info!("  Entity count: {}", scene.entities.len());

            // Count components
            let total_components: usize = scene.entities.iter().map(|e| e.components.len()).sum();
            log::info!("  Total components: {}", total_components);

            // Count entities by type
            let cameras = scene
                .entities
                .iter()
                .filter(|e| e.has_component("Camera"))
                .count();
            let meshes = scene
                .entities
                .iter()
                .filter(|e| e.has_component("Mesh"))
                .count();
            let lights = scene
                .entities
                .iter()
                .filter(|e| {
                    e.has_component("DirectionalLight")
                        || e.has_component("PointLight")
                        || e.has_component("SpotLight")
                        || e.has_component("AmbientLight")
                })
                .count();
            let physics_bodies = scene
                .entities
                .iter()
                .filter(|e| e.has_component("RigidBody"))
                .count();
            let with_parents = scene.entities.iter().filter(|e| e.parent.is_some()).count();

            log::info!("  - Cameras: {}", cameras);
            log::info!("  - Meshes: {}", meshes);
            log::info!("  - Lights: {}", lights);
            log::info!("  - Physics bodies: {}", physics_bodies);
            log::info!("  - Child entities: {}", with_parents);

            // Test round-trip
            match SceneDocument::from_json(&json) {
                Ok(loaded) => {
                    log::info!("  Round-trip deserialization successful!");
                    assert_eq!(loaded.entities.len(), scene.entities.len());
                    assert_eq!(loaded.name, scene.name);
                    log::info!("  All assertions passed!");
                }
                Err(e) => {
                    log::error!("  Round-trip deserialization FAILED: {}", e);
                }
            }

            // Print a sample of the JSON (first 2000 chars)
            log::info!("");
            log::info!("Sample JSON output (first 2000 chars):");
            log::info!("--------------------------------------");
            let sample: String = json.chars().take(2000).collect();
            println!("{}", sample);
            if json.len() > 2000 {
                log::info!("... (truncated)");
            }
        }
        Err(e) => {
            log::error!("  JSON serialization FAILED: {}", e);
        }
    }

    // Test compact serialization
    match scene.to_json_compact() {
        Ok(compact) => {
            log::info!("");
            log::info!("  Compact JSON length: {} bytes", compact.len());
            log::info!(
                "  Compression ratio: {:.1}%",
                (compact.len() as f64 / scene.to_json().unwrap().len() as f64) * 100.0
            );
        }
        Err(e) => {
            log::error!("  Compact serialization FAILED: {}", e);
        }
    }

    log::info!("");
    log::info!("Serialization tests complete!");
    log::info!("");
}
