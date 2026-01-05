//! Emissive Materials and Bloom Demonstration
//!
//! This example showcases emissive materials with various intensities to demonstrate
//! how the bloom post-processing effect interacts with self-illuminating surfaces.
//!
//! # Features Demonstrated
//!
//! - Emissive materials with varying intensities (1.0 to 10.0+)
//! - Neon sign-like glowing shapes
//! - Light bulb simulation with high emissive values
//! - Lava/molten material effects
//! - Energy core with intense bloom
//! - Color spectrum with rainbow emissive colors
//! - Contrast between emissive and non-emissive objects

#![allow(unused_must_use)]

use vibe_engine::prelude::*;
use vibe_engine::renderer::Material;

fn main() {
    env_logger::init();
    log::info!("Emissive Demo - Emissive Materials and Bloom Showcase");

    let scene = create_emissive_scene();

    Game::new()
        .title("Emissive Demo - Bloom and Glow Effects")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene showcasing various emissive materials and bloom effects.
#[allow(clippy::too_many_lines)]
fn create_emissive_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Emissive Demo");

    // ===== CAMERA =====
    // Position camera to view the entire scene
    scene
        .spawn_camera()
        .position(0.0, 6.0, 14.0)
        .looking_at(Vec3::new(0.0, 1.5, 0.0))
        .build();

    // ===== GROUND PLANE =====
    // Dark ground to make emissive objects stand out
    let ground_material = Material {
        base_color: Vec4::new(0.05, 0.05, 0.08, 1.0),
        metallic: 0.0,
        roughness: 0.9,
        ..Default::default()
    };
    scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(20.0, 1.0, 20.0)
        .material(&ground_material)
        .build();

    // ===== BACK WALL =====
    // Dark wall to show bloom glow against
    let wall_material = Material {
        base_color: Vec4::new(0.08, 0.08, 0.1, 1.0),
        metallic: 0.0,
        roughness: 0.95,
        ..Default::default()
    };
    scene
        .spawn("Back Wall")
        .position(0.0, 5.0, -6.0)
        .rotation_degrees(90.0, 0.0, 0.0)
        .scale(20.0, 1.0, 10.0)
        .mesh_plane()
        .material(&wall_material)
        .build();

    // ===== NEON SIGNS (Flat emissive planes) =====
    // "V" shape using two angled planes
    let neon_pink = Material {
        base_color: Vec4::new(1.0, 0.2, 0.6, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(1.0, 0.2, 0.6),
        emissive_intensity: 4.0,
        ..Default::default()
    };

    // V - left stroke
    scene
        .spawn("Neon V Left")
        .position(-5.5, 4.0, -5.0)
        .rotation_degrees(0.0, 0.0, -25.0)
        .scale(0.15, 1.2, 0.05)
        .mesh_cube()
        .material(&neon_pink.clone())
        .build();

    // V - right stroke
    scene
        .spawn("Neon V Right")
        .position(-4.5, 4.0, -5.0)
        .rotation_degrees(0.0, 0.0, 25.0)
        .scale(0.15, 1.2, 0.05)
        .mesh_cube()
        .material(&neon_pink.clone())
        .build();

    // "I" - vertical bar
    let neon_cyan = Material {
        base_color: Vec4::new(0.2, 1.0, 1.0, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(0.2, 1.0, 1.0),
        emissive_intensity: 4.0,
        ..Default::default()
    };
    scene
        .spawn("Neon I")
        .position(-3.0, 4.0, -5.0)
        .scale(0.15, 1.2, 0.05)
        .mesh_cube()
        .material(&neon_cyan.clone())
        .build();

    // "B" - using cubes (simplified)
    let neon_yellow = Material {
        base_color: Vec4::new(1.0, 1.0, 0.2, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(1.0, 1.0, 0.2),
        emissive_intensity: 4.0,
        ..Default::default()
    };

    // B - vertical bar
    scene
        .spawn("Neon B Vertical")
        .position(-1.5, 4.0, -5.0)
        .scale(0.15, 1.2, 0.05)
        .mesh_cube()
        .material(&neon_yellow.clone())
        .build();

    // B - top horizontal
    scene
        .spawn("Neon B Top")
        .position(-0.9, 4.9, -5.0)
        .scale(0.6, 0.15, 0.05)
        .mesh_cube()
        .material(&neon_yellow.clone())
        .build();

    // B - middle horizontal
    scene
        .spawn("Neon B Mid")
        .position(-0.9, 4.0, -5.0)
        .scale(0.6, 0.15, 0.05)
        .mesh_cube()
        .material(&neon_yellow.clone())
        .build();

    // B - bottom horizontal
    scene
        .spawn("Neon B Bottom")
        .position(-0.9, 3.1, -5.0)
        .scale(0.6, 0.15, 0.05)
        .mesh_cube()
        .material(&neon_yellow.clone())
        .build();

    // "E" - using cubes
    let neon_green = Material {
        base_color: Vec4::new(0.2, 1.0, 0.4, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(0.2, 1.0, 0.4),
        emissive_intensity: 4.0,
        ..Default::default()
    };

    // E - vertical bar
    scene
        .spawn("Neon E Vertical")
        .position(0.8, 4.0, -5.0)
        .scale(0.15, 1.2, 0.05)
        .mesh_cube()
        .material(&neon_green.clone())
        .build();

    // E - top horizontal
    scene
        .spawn("Neon E Top")
        .position(1.4, 4.9, -5.0)
        .scale(0.6, 0.15, 0.05)
        .mesh_cube()
        .material(&neon_green.clone())
        .build();

    // E - middle horizontal
    scene
        .spawn("Neon E Mid")
        .position(1.3, 4.0, -5.0)
        .scale(0.5, 0.15, 0.05)
        .mesh_cube()
        .material(&neon_green.clone())
        .build();

    // E - bottom horizontal
    scene
        .spawn("Neon E Bottom")
        .position(1.4, 3.1, -5.0)
        .scale(0.6, 0.15, 0.05)
        .mesh_cube()
        .material(&neon_green)
        .build();

    // ===== GLOWING ORBS (varying intensities) =====
    // Row of spheres showing bloom falloff from intensity 1.0 to 10.0

    let orb_positions = [
        (-5.0, 1.0, 2.0, 1.0), // intensity 1.0
        (-3.0, 1.0, 2.0, 2.0), // intensity 2.0
        (-1.0, 1.0, 2.0, 4.0), // intensity 4.0
        (1.0, 1.0, 2.0, 6.0),  // intensity 6.0
        (3.0, 1.0, 2.0, 8.0),  // intensity 8.0
        (5.0, 1.0, 2.0, 10.0), // intensity 10.0
    ];

    for (x, y, z, intensity) in orb_positions {
        let orb_material = Material {
            base_color: Vec4::new(0.8, 0.9, 1.0, 1.0),
            metallic: 0.0,
            roughness: 0.3,
            emissive: Vec3::new(0.8, 0.9, 1.0),
            emissive_intensity: intensity,
            ..Default::default()
        };
        scene
            .spawn(format!("Glow Orb ({intensity}x)"))
            .position(x, y, z)
            .uniform_scale(0.4)
            .mesh_sphere()
            .material(&orb_material)
            .build();
    }

    // ===== LIGHT BULBS =====
    // Small bright spheres simulating light sources

    let bulb_warm = Material {
        base_color: Vec4::new(1.0, 0.9, 0.7, 1.0),
        metallic: 0.0,
        roughness: 0.2,
        emissive: Vec3::new(1.0, 0.9, 0.7),
        emissive_intensity: 8.0,
        ..Default::default()
    };

    // Hanging bulb positions
    let bulb_positions = [(-4.0, 6.5, 0.0), (0.0, 6.5, 0.0), (4.0, 6.5, 0.0)];

    for (i, (x, y, z)) in bulb_positions.iter().enumerate() {
        let bulb_num = i + 1;
        scene
            .spawn(format!("Light Bulb {bulb_num}"))
            .position(*x, *y, *z)
            .uniform_scale(0.2)
            .mesh_sphere()
            .material(&bulb_warm.clone())
            .build();

        // Add a dark "wire" above each bulb
        let wire_material = Material {
            base_color: Vec4::new(0.1, 0.1, 0.1, 1.0),
            metallic: 0.8,
            roughness: 0.3,
            ..Default::default()
        };
        scene
            .spawn(format!("Wire {bulb_num}"))
            .position(*x, *y + 0.5, *z)
            .scale(0.02, 0.5, 0.02)
            .mesh_cube()
            .material(&wire_material)
            .build();
    }

    // ===== LAVA POOL =====
    // Plane with orange/red emissive material
    let lava_material = Material {
        base_color: Vec4::new(1.0, 0.3, 0.0, 1.0),
        metallic: 0.0,
        roughness: 0.8,
        emissive: Vec3::new(1.0, 0.4, 0.1),
        emissive_intensity: 3.0,
        ..Default::default()
    };
    scene
        .spawn("Lava Pool")
        .position(5.0, 0.02, -2.0)
        .scale(2.5, 1.0, 2.5)
        .mesh_plane()
        .material(&lava_material)
        .build();

    // Lava pool border (dark rock)
    let rock_material = Material {
        base_color: Vec4::new(0.15, 0.12, 0.1, 1.0),
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };

    // Border cubes around lava pool
    let border_positions = [
        (5.0, 0.15, -4.3, 2.8, 0.3, 0.3), // back
        (5.0, 0.15, 0.3, 2.8, 0.3, 0.3),  // front
        (3.0, 0.15, -2.0, 0.3, 0.3, 2.3), // left
        (7.0, 0.15, -2.0, 0.3, 0.3, 2.3), // right
    ];

    for (i, (x, y, z, sx, sy, sz)) in border_positions.iter().enumerate() {
        let border_num = i + 1;
        scene
            .spawn(format!("Lava Border {border_num}"))
            .position(*x, *y, *z)
            .scale(*sx, *sy, *sz)
            .mesh_cube()
            .material(&rock_material.clone())
            .build();
    }

    // ===== ENERGY CORE =====
    // Bright white/blue emissive sphere with very high intensity for bloom test
    let energy_core_material = Material {
        base_color: Vec4::new(0.8, 0.9, 1.0, 1.0),
        metallic: 0.0,
        roughness: 0.0,
        emissive: Vec3::new(0.7, 0.85, 1.0),
        emissive_intensity: 15.0,
        ..Default::default()
    };
    scene
        .spawn("Energy Core")
        .position(-5.0, 1.5, -2.0)
        .uniform_scale(0.6)
        .mesh_sphere()
        .material(&energy_core_material)
        .build();

    // Energy core containment rings (non-emissive metal)
    let containment_material = Material {
        base_color: Vec4::new(0.7, 0.7, 0.75, 1.0),
        metallic: 1.0,
        roughness: 0.2,
        ..Default::default()
    };

    // Horizontal ring
    scene
        .spawn("Containment Ring H")
        .position(-5.0, 1.5, -2.0)
        .scale(1.0, 0.05, 1.0)
        .mesh_cylinder(1.0, 0.1)
        .material(&containment_material.clone())
        .build();

    // Vertical ring (rotated)
    scene
        .spawn("Containment Ring V")
        .position(-5.0, 1.5, -2.0)
        .rotation_degrees(90.0, 0.0, 0.0)
        .scale(1.0, 0.05, 1.0)
        .mesh_cylinder(1.0, 0.1)
        .material(&containment_material)
        .build();

    // ===== COLOR SPECTRUM =====
    // Row of spheres with rainbow emissive colors

    let rainbow_colors = [
        (Vec3::new(1.0, 0.0, 0.0), "Red"),    // Red
        (Vec3::new(1.0, 0.5, 0.0), "Orange"), // Orange
        (Vec3::new(1.0, 1.0, 0.0), "Yellow"), // Yellow
        (Vec3::new(0.0, 1.0, 0.0), "Green"),  // Green
        (Vec3::new(0.0, 1.0, 1.0), "Cyan"),   // Cyan
        (Vec3::new(0.0, 0.0, 1.0), "Blue"),   // Blue
        (Vec3::new(0.5, 0.0, 1.0), "Indigo"), // Indigo
        (Vec3::new(1.0, 0.0, 1.0), "Violet"), // Violet
    ];

    let start_x = -5.5;
    let spacing = 1.4;

    #[allow(clippy::cast_precision_loss)]
    for (i, (color, name)) in rainbow_colors.iter().enumerate() {
        let spectrum_material = Material {
            base_color: Vec4::new(color.x, color.y, color.z, 1.0),
            metallic: 0.0,
            roughness: 0.4,
            emissive: *color,
            emissive_intensity: 3.0,
            ..Default::default()
        };
        scene
            .spawn(format!("Spectrum {name}"))
            .position(start_x + (i as f32) * spacing, 0.5, 5.0)
            .uniform_scale(0.35)
            .mesh_sphere()
            .material(&spectrum_material)
            .build();
    }

    // ===== NON-EMISSIVE CONTRAST OBJECTS =====
    // Objects to show how emissive objects illuminate nearby surfaces

    // White diffuse sphere (to catch light from nearby emissive objects)
    let white_diffuse = Material {
        base_color: Vec4::new(0.95, 0.95, 0.95, 1.0),
        metallic: 0.0,
        roughness: 0.7,
        ..Default::default()
    };
    scene
        .spawn("White Diffuse Sphere")
        .position(0.0, 1.0, -2.0)
        .uniform_scale(0.8)
        .mesh_sphere()
        .material(&white_diffuse)
        .build();

    // Reflective chrome sphere (to reflect emissive objects)
    let chrome = Material {
        base_color: Vec4::new(0.95, 0.95, 0.98, 1.0),
        metallic: 1.0,
        roughness: 0.05,
        ..Default::default()
    };
    scene
        .spawn("Chrome Sphere")
        .position(2.0, 0.7, -1.0)
        .uniform_scale(0.5)
        .mesh_sphere()
        .material(&chrome)
        .build();

    // Matte black pedestal (absorbs light, shows emissive contrast)
    let matte_black = Material {
        base_color: Vec4::new(0.02, 0.02, 0.02, 1.0),
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };
    scene
        .spawn("Black Pedestal")
        .position(-5.0, 0.5, -2.0)
        .scale(1.5, 1.0, 1.5)
        .mesh_cube()
        .material(&matte_black)
        .build();

    // ===== PULSING EFFECT READY SPHERES =====
    // Different intensity levels to show bloom falloff

    // Subtle glow
    let subtle_glow = Material {
        base_color: Vec4::new(0.5, 0.5, 0.5, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(0.5, 0.5, 0.5),
        emissive_intensity: 1.0,
        ..Default::default()
    };
    scene
        .spawn("Subtle Glow (1x)")
        .position(-3.0, 0.5, -4.0)
        .uniform_scale(0.4)
        .mesh_sphere()
        .material(&subtle_glow)
        .build();

    // Medium glow
    let medium_glow = Material {
        base_color: Vec4::new(1.0, 0.5, 0.0, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(1.0, 0.5, 0.0),
        emissive_intensity: 3.0,
        ..Default::default()
    };
    scene
        .spawn("Medium Glow (3x)")
        .position(-1.0, 0.5, -4.0)
        .uniform_scale(0.4)
        .mesh_sphere()
        .material(&medium_glow)
        .build();

    // Intense bloom
    let intense_bloom = Material {
        base_color: Vec4::new(1.0, 1.0, 1.0, 1.0),
        metallic: 0.0,
        roughness: 0.5,
        emissive: Vec3::new(1.0, 1.0, 1.0),
        emissive_intensity: 10.0,
        ..Default::default()
    };
    scene
        .spawn("Intense Bloom (10x)")
        .position(1.0, 0.5, -4.0)
        .uniform_scale(0.4)
        .mesh_sphere()
        .material(&intense_bloom)
        .build();

    // ===== MINIMAL AMBIENT LIGHT =====
    // Very low ambient to make emissive objects stand out
    let ambient = AmbientLight::new(Vec3::new(0.1, 0.1, 0.12), 0.1);
    scene
        .spawn("Ambient Light")
        .position(0.0, 0.0, 0.0)
        .component("AmbientLight", &ambient)
        .build();

    // Single dim directional light for basic visibility of non-emissive objects
    let dim_sun = DirectionalLight::new(
        Vec3::new(-0.3, -1.0, -0.5).normalize(),
        Vec3::new(0.6, 0.6, 0.65),
    )
    .with_intensity(0.3);
    scene
        .spawn("Dim Directional Light")
        .position(0.0, 10.0, 0.0)
        .component("DirectionalLight", &dim_sun)
        .build();

    log::info!(
        "Emissive scene created with {} entities",
        scene.entities.len()
    );
    log::info!("Emissive Materials Demo:");
    log::info!("  - Neon signs: 'VIBE' letters with 4x emissive intensity");
    log::info!("  - Glowing orbs: 6 spheres with intensities 1x to 10x");
    log::info!("  - Light bulbs: 3 warm white bulbs at 8x intensity");
    log::info!("  - Lava pool: Orange/red emissive plane at 3x intensity");
    log::info!("  - Energy core: Blue/white sphere at 15x intensity (max bloom)");
    log::info!("  - Color spectrum: 8 rainbow spheres at 3x intensity");
    log::info!("  - Contrast objects: Chrome sphere, white diffuse, matte black pedestal");
    log::info!("  - Reference spheres: Subtle (1x), Medium (3x), Intense (10x) for comparison");

    scene
}
