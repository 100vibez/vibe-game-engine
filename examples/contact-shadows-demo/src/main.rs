//! Contact Shadows Demo - Demonstrates screen-space contact shadows.
//!
//! This example showcases contact shadows which add fine shadow detail
//! that traditional shadow maps cannot capture.
//!
//! # Features Demonstrated
//!
//! - Fine shadow detail where objects touch surfaces
//! - Contact shadows in crevices and corners
//! - Short-range ray-marched shadows
//!
//! Look for subtle shadows where objects meet the ground!

use vibe_engine::prelude::*;
use vibe_engine::renderer::{
    ContactShadowSettings, ContactShadows, LampShadows, Material, QualityTier, SunShadows,
};

fn main() {
    env_logger::init();
    log::info!("Contact Shadows Demo - Fine Shadow Detail");

    let scene = create_contact_shadows_scene();
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        lamp_shadows: LampShadows::of(QualityTier::High),
        contact_shadows: ContactShadows::ScreenSpace(ContactShadowSettings::default()),
        ..Default::default()
    };

    Game::new()
        .title("Contact Shadows Demo")
        .window_size(1280, 720)
        .scene_document(scene)
        .render_pipeline_config(config)
        .run();
}

/// Creates a scene demonstrating contact shadows with objects touching surfaces.
#[allow(clippy::too_many_lines)]
fn create_contact_shadows_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Contact Shadows Demo");

    // ===== CAMERA =====
    // Position camera to see ground contact points clearly
    scene
        .spawn_camera()
        .position(6.0, 3.0, 6.0)
        .looking_at(Vec3::new(0.0, 0.5, 0.0))
        .build();

    // ===== GROUND PLANE =====
    // Light gray ground to show shadows clearly
    let ground = Material {
        base_color: Vec4::new(0.85, 0.85, 0.85, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(15.0, 1.0, 15.0)
        .material(ground)
        .build();

    // ===== SPHERES ON GROUND (classic contact shadow test) =====
    // Row of spheres touching the ground - demonstrates the most common
    // use case for contact shadows: objects resting on surfaces
    let red_sphere = Material {
        base_color: Vec4::new(0.9, 0.2, 0.15, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };

    for i in -2..=2 {
        scene
            .spawn(format!("Ground Sphere {}", i + 3))
            .position(i as f32 * 2.0, 0.5, -2.0)
            .scale(0.5, 0.5, 0.5)
            .mesh_sphere()
            .material(red_sphere.clone())
            .build();
    }

    // ===== STACKED CUBES (contact between objects) =====
    // Shows contact shadows where objects touch each other,
    // not just where they touch the ground
    let blue_cube = Material {
        base_color: Vec4::new(0.15, 0.3, 0.9, 1.0),
        metallic: 0.2,
        roughness: 0.4,
        ..Default::default()
    };

    // Base cube
    scene
        .spawn("Stack Base")
        .position(-3.0, 0.5, 1.0)
        .mesh_cube()
        .material(blue_cube.clone())
        .build();

    // Middle cube (slightly offset to show contact point)
    scene
        .spawn("Stack Middle")
        .position(-2.8, 1.5, 1.1)
        .scale(0.8, 0.8, 0.8)
        .mesh_cube()
        .material(blue_cube.clone())
        .build();

    // Top cube (more offset)
    scene
        .spawn("Stack Top")
        .position(-2.6, 2.3, 1.2)
        .scale(0.6, 0.6, 0.6)
        .mesh_cube()
        .material(blue_cube)
        .build();

    // ===== SMALL OBJECTS (fine detail test) =====
    // Tiny spheres scattered on ground - tests the fine detail
    // that contact shadows can capture but shadow maps miss
    let gold = Material {
        base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
        metallic: 1.0,
        roughness: 0.3,
        ..Default::default()
    };

    for i in 0..5 {
        for j in 0..3 {
            scene
                .spawn(format!("Tiny {i}_{j}"))
                .position(1.0 + i as f32 * 0.4, 0.1, 1.0 + j as f32 * 0.4)
                .scale(0.15, 0.15, 0.15)
                .mesh_sphere()
                .material(gold.clone())
                .build();
        }
    }

    // ===== OBJECTS AT VARIOUS HEIGHTS =====
    // Demonstrates how contact shadows fade with distance
    // Contact shadows are most visible when objects are close to surfaces
    let green = Material {
        base_color: Vec4::new(0.2, 0.8, 0.3, 1.0),
        metallic: 0.0,
        roughness: 0.6,
        ..Default::default()
    };

    // Object at 0.1m above ground (strong contact shadow)
    scene
        .spawn("Height 0.1m")
        .position(3.0, 0.6, -1.0)
        .scale(0.5, 0.5, 0.5)
        .mesh_sphere()
        .material(green.clone())
        .build();

    // Object at 0.3m above ground (medium contact shadow)
    scene
        .spawn("Height 0.3m")
        .position(4.0, 0.8, -1.0)
        .scale(0.5, 0.5, 0.5)
        .mesh_sphere()
        .material(green.clone())
        .build();

    // Object at 0.5m above ground (edge of contact shadow range)
    scene
        .spawn("Height 0.5m")
        .position(5.0, 1.0, -1.0)
        .scale(0.5, 0.5, 0.5)
        .mesh_sphere()
        .material(green)
        .build();

    // ===== WALL WITH OBJECTS (corner shadows) =====
    // Demonstrates contact shadows where objects meet vertical surfaces
    let wall = Material {
        base_color: Vec4::new(0.7, 0.7, 0.75, 1.0),
        metallic: 0.0,
        roughness: 0.8,
        ..Default::default()
    };

    scene
        .spawn("Back Wall")
        .position(0.0, 1.5, -4.0)
        .scale(8.0, 3.0, 0.2)
        .mesh_cube()
        .material(wall)
        .build();

    // Sphere against wall (shows contact shadow on vertical surface)
    let orange = Material {
        base_color: Vec4::new(1.0, 0.5, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        ..Default::default()
    };
    scene
        .spawn("Wall Sphere")
        .position(0.0, 1.0, -3.4)
        .mesh_sphere()
        .material(orange)
        .build();

    // ===== CORNER PIECE =====
    // L-shaped corner to show contact shadows in crevices
    let corner_mat = Material {
        base_color: Vec4::new(0.5, 0.5, 0.55, 1.0),
        metallic: 0.1,
        roughness: 0.7,
        ..Default::default()
    };

    // Horizontal part of L
    scene
        .spawn("Corner Base")
        .position(4.5, 0.25, 2.0)
        .scale(2.0, 0.5, 1.0)
        .mesh_cube()
        .material(corner_mat.clone())
        .build();

    // Vertical part of L
    scene
        .spawn("Corner Wall")
        .position(5.25, 0.75, 2.0)
        .scale(0.5, 1.0, 1.0)
        .mesh_cube()
        .material(corner_mat)
        .build();

    // Small sphere in the corner (to demonstrate crevice shadows)
    let cyan = Material {
        base_color: Vec4::new(0.2, 0.8, 0.9, 1.0),
        metallic: 0.3,
        roughness: 0.4,
        ..Default::default()
    };
    scene
        .spawn("Corner Sphere")
        .position(4.7, 0.65, 2.0)
        .scale(0.3, 0.3, 0.3)
        .mesh_sphere()
        .material(cyan)
        .build();

    // ===== LIGHTING SETUP =====

    // Directional light from above-left for clear shadows
    // Angled to create interesting contact shadow patterns
    let sun_light = DirectionalLight::new(
        Vec3::new(-0.4, -1.0, -0.3).normalize(),
        Vec3::new(1.0, 0.98, 0.95), // Slightly warm white
    )
    .with_intensity(2.0)
    .with_shadows(true)
    .with_shadow_resolution(2048)
    .with_shadow_bias(0.002)
    .with_shadow_distance(20.0);
    scene
        .spawn("Sun")
        .position(10.0, 15.0, 10.0)
        .component("DirectionalLight", &sun_light)
        .build();

    // Soft ambient light (prevents pitch-black areas)
    let ambient = AmbientLight::new(Vec3::new(0.4, 0.42, 0.45), 0.25);
    scene
        .spawn("Ambient")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "Contact Shadows scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Scene includes:");
    log::info!("  - Light gray ground (shows shadows clearly)");
    log::info!("  - 5 red spheres touching the ground");
    log::info!("  - 3 stacked blue cubes (contact between objects)");
    log::info!("  - 15 tiny gold spheres (fine detail test)");
    log::info!("  - 3 green spheres at varying heights");
    log::info!("  - Back wall with orange sphere (vertical contact)");
    log::info!("  - Corner piece with cyan sphere (crevice shadows)");
    log::info!("");
    log::info!("Look for fine shadows where objects touch the ground!");
    log::info!("Stacked cubes show contact between objects");
    log::info!("Tiny spheres demonstrate fine detail shadows");

    scene
}
