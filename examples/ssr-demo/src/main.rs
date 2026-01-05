//! SSR Demo - Screen-Space Reflections Showcase.
//!
//! This example demonstrates Screen-Space Reflections (SSR) for dynamic
//! reflections of objects in the scene.
//!
//! # Features Demonstrated
//!
//! - **Reflective floor** - Highly polished surface showing SSR reflections
//! - **Metallic spheres** - Various metallic objects that reflect the environment
//! - **Dynamic reflections** - Objects reflecting other objects in real-time
//! - **IBL fallback** - When SSR misses, IBL provides fallback reflections
//!
//! # Scene Layout
//!
//! - Reflective floor plane with low roughness
//! - Various metallic spheres positioned above the floor
//! - Colored cubes to provide interesting reflection targets
//! - Emissive spheres to test bright reflection handling
//!
//! # SSR Settings
//!
//! SSR is configured with:
//! - Half-resolution rendering for performance
//! - 64 ray march steps
//! - 100 unit maximum ray distance
//! - Edge and distance fading for smooth transitions
//!
//! # Controls
//!
//! - **R** - Toggle SSR on/off to see the difference
//!
//! # Note
//!
//! SSR complements IBL (Image-Based Lighting) reflections:
//! - SSR provides dynamic, local reflections of scene objects
//! - IBL provides environment reflections when SSR rays miss
//! - Rougher surfaces use more IBL, smoother surfaces use more SSR

#![allow(unused_must_use)]

use std::sync::atomic::{AtomicBool, Ordering};

use vibe_engine::auto_render::{AutoRenderState, DebugOverlay};
use vibe_engine::core::World;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{AmbientLight, DirectionalLight, Material, Skybox};

/// Tracks whether SSR has been initialized (static to avoid Resource derive).
static SSR_INITIALIZED: AtomicBool = AtomicBool::new(false);

fn main() {
    env_logger::init();
    log::info!("SSR Demo - Screen-Space Reflections Showcase");
    log::info!("Controls:");
    log::info!("  R - Toggle SSR on/off");

    let scene = create_ssr_scene();

    Game::new()
        .title("SSR Demo - [R] Toggle SSR")
        .window_size(1280, 720)
        .scene_document(scene)
        .plugin(SsrTogglePlugin)
        .run();
}

/// Plugin that enables SSR on startup and handles toggle via keyboard.
struct SsrTogglePlugin;

impl Plugin for SsrTogglePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DebugOverlay::new());
        app.add_system(ssr_init_system);
        app.add_system(ssr_toggle_system);
        app.add_system(update_overlay_system);
    }
}

/// System that enables SSR on startup.
fn ssr_init_system(world: &mut World) {
    // Check if already initialized
    if SSR_INITIALIZED.load(Ordering::Relaxed) {
        return;
    }

    // Try to enable SSR
    let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() else {
        return; // Not ready yet
    };

    // Enable SSR with quality settings
    render_state.post_process.set_ssr_enabled(true);
    log::info!("SSR enabled!");

    SSR_INITIALIZED.store(true, Ordering::Relaxed);
}

/// System that toggles SSR based on keyboard input.
fn ssr_toggle_system(world: &mut World) {
    // Check keyboard input
    let r_pressed = {
        let Some(keyboard) = world.get_resource::<Keyboard>() else {
            return;
        };
        keyboard.just_pressed(KeyCode::R)
    };

    if !r_pressed {
        return;
    }

    // Get render state and toggle
    let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() else {
        return;
    };

    let ssr_enabled = render_state.post_process.is_ssr_enabled();
    let new_ssr = !ssr_enabled;
    render_state.post_process.set_ssr_enabled(new_ssr);
    log::info!("SSR: {}", if new_ssr { "ON" } else { "OFF" });
}

/// System that updates the debug overlay with current SSR state.
fn update_overlay_system(world: &mut World) {
    let ssr_enabled = {
        let Some(render_state) = world.get_resource::<AutoRenderState>() else {
            return;
        };
        render_state.post_process.is_ssr_enabled()
    };

    let Some(mut overlay) = world.get_resource_mut::<DebugOverlay>() else {
        return;
    };

    overlay.clear();
    overlay.add_line(format!(
        "SSR: {} (Press R to toggle)",
        if ssr_enabled { "ON" } else { "OFF" }
    ));
    overlay.add_line("Reflective floor demonstrates SSR");
    overlay.add_line("Compare IBL-only (OFF) vs SSR+IBL (ON)");
}

/// Creates a scene demonstrating screen-space reflections.
fn create_ssr_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("SSR Demo");

    // ===== CAMERA =====
    // Position camera to view the reflective floor and objects
    scene
        .spawn_camera()
        .position(0.0, 3.0, 8.0)
        .looking_at(Vec3::new(0.0, 0.5, 0.0))
        .build();

    // ===== SKYBOX =====
    // Procedural sky for environment lighting and IBL fallback
    let skybox = Skybox::procedural().with_intensity(1.0);
    scene.spawn("Skybox").component("Skybox", &skybox).build();

    // ===== REFLECTIVE FLOOR =====
    // Highly polished floor to showcase SSR reflections
    let floor_material = Material {
        base_color: Vec4::new(0.1, 0.1, 0.12, 1.0), // Dark gray
        metallic: 0.9,                              // Highly metallic for strong reflections
        roughness: 0.05,                            // Very smooth for clear reflections
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .material(&floor_material)
        .build();

    // ===== REFLECTION TARGETS =====
    // Objects that will be reflected on the floor

    // Red sphere - bright reflection target
    scene
        .spawn("Red Sphere")
        .position(-2.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.9, 0.1, 0.1, 1.0),
            metallic: 0.0,
            roughness: 0.3,
            ..Default::default()
        })
        .build();

    // Green sphere
    scene
        .spawn("Green Sphere")
        .position(0.0, 1.0, -2.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.1, 0.9, 0.2, 1.0),
            metallic: 0.0,
            roughness: 0.4,
            ..Default::default()
        })
        .build();

    // Blue sphere
    scene
        .spawn("Blue Sphere")
        .position(2.0, 1.0, 0.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.1, 0.3, 0.9, 1.0),
            metallic: 0.0,
            roughness: 0.3,
            ..Default::default()
        })
        .build();

    // ===== METALLIC SPHERES (varying roughness) =====
    // These show how SSR looks on different roughness levels

    // Mirror sphere (perfect reflection)
    scene
        .spawn("Mirror Sphere")
        .position(-3.0, 1.0, -3.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
            metallic: 1.0,
            roughness: 0.0, // Perfect mirror
            ..Default::default()
        })
        .build();

    // Gold sphere (slightly rough)
    scene
        .spawn("Gold Sphere")
        .position(3.0, 1.0, -3.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(1.0, 0.84, 0.0, 1.0),
            metallic: 1.0,
            roughness: 0.15,
            ..Default::default()
        })
        .build();

    // Chrome sphere (medium roughness)
    scene
        .spawn("Chrome Sphere")
        .position(0.0, 1.5, 0.0)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(0.9, 0.9, 0.92, 1.0),
            metallic: 1.0,
            roughness: 0.25,
            ..Default::default()
        })
        .build();

    // ===== CUBES (reflection targets) =====
    // Colorful cubes positioned to create interesting reflections

    scene
        .spawn("Orange Cube")
        .position(-1.5, 0.5, 2.0)
        .scale(1.0, 1.0, 1.0)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(1.0, 0.5, 0.0, 1.0),
            metallic: 0.0,
            roughness: 0.5,
            ..Default::default()
        })
        .build();

    scene
        .spawn("Purple Cube")
        .position(1.5, 0.5, 2.0)
        .scale(1.0, 1.0, 1.0)
        .mesh_cube()
        .material(&Material {
            base_color: Vec4::new(0.6, 0.1, 0.9, 1.0),
            metallic: 0.0,
            roughness: 0.5,
            ..Default::default()
        })
        .build();

    // ===== EMISSIVE SPHERE (bright reflection) =====
    // Tests how SSR handles bright emissive surfaces

    scene
        .spawn("Emissive Sphere")
        .position(0.0, 2.5, -1.0)
        .scale(0.5, 0.5, 0.5)
        .mesh_sphere()
        .material(&Material {
            base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.2,
            emissive: Vec3::new(3.0, 3.0, 2.5),
            emissive_intensity: 2.0,
            ..Default::default()
        })
        .build();

    // ===== LIGHTING =====

    // Main directional light (sun)
    let sun = DirectionalLight::new(
        Vec3::new(1.0, -1.0, -0.5).normalize(),
        Vec3::new(2.0, 1.96, 1.9), // Color includes intensity
    );
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();

    // Ambient light for fill
    let ambient = AmbientLight {
        color: Vec3::new(0.1, 0.12, 0.15),
        intensity: 0.3,
    };
    scene
        .spawn("Ambient")
        .component("AmbientLight", &ambient)
        .build();

    log::info!(
        "SSR scene: {} entities for reflection demonstration",
        scene.entities.len()
    );
    log::info!("Floor: Highly reflective surface (metallic=0.9, roughness=0.05)");
    log::info!("Objects: Various colored spheres and cubes as reflection targets");
    log::info!("Metals: Mirror, gold, and chrome spheres showing SSR on metals");

    scene
}
