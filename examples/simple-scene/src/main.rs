//! Simple Scene - Demonstrates the high-level Vibe API.
//!
//! This example shows how to create a scene programmatically using the
//! `EntityBuilder` fluent API and then render it with the Game builder.
//!
//! The `EntityBuilder` API makes scene creation readable and concise,
//! while the Game builder handles all the rendering automatically.

#![allow(unused_must_use)]

use vibe_engine::prelude::*;

fn main() {
    env_logger::init();
    log::info!("Simple Scene Example");

    // Create a scene using the high-level EntityBuilder API
    let scene = create_scene();

    // Use the Game builder to render the scene
    Game::new()
        .title("Simple Scene - High Level API Demo")
        .window_size(1280, 720)
        .scene_document(scene)
        .run();
}

/// Creates a scene using the high-level `EntityBuilder` API.
///
/// This demonstrates how the fluent API makes scene creation readable and concise.
fn create_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Demo Scene");

    // Spawn a camera looking at the scene
    let camera_id = scene
        .spawn_camera()
        .position(0.0, 3.0, 6.0)
        .looking_at(Vec3::ZERO)
        .build();
    log::info!("Camera: {camera_id}");

    // Spawn a red cube at the origin
    let cube_id = scene
        .spawn_cube()
        .position(0.0, 0.5, 0.0)
        .color(Color::RED)
        .build();
    log::info!("Red cube: {cube_id}");

    // Spawn a green sphere to the right
    let sphere_id = scene
        .spawn_sphere()
        .position(2.0, 0.5, 0.0)
        .color(Color::GREEN)
        .build();
    log::info!("Green sphere: {sphere_id}");

    // Spawn a blue cube to the left
    let blue_cube_id = scene
        .spawn_cube()
        .position(-2.0, 0.5, 0.0)
        .color(Color::BLUE)
        .build();
    log::info!("Blue cube: {blue_cube_id}");

    // Spawn a ground plane
    let ground_id = scene
        .spawn_plane()
        .position(0.0, 0.0, 0.0)
        .scale(10.0, 1.0, 10.0)
        .color(Color::GRAY)
        .build();
    log::info!("Ground: {ground_id}");

    // Spawn a yellow cube above (for visual interest)
    let yellow_cube_id = scene
        .spawn_cube()
        .position(0.0, 2.0, 0.0)
        .color(Color::YELLOW)
        .build();
    log::info!("Yellow cube: {yellow_cube_id}");

    log::info!(
        "Scene created with {} entities using the high-level EntityBuilder API!",
        scene.entities.len()
    );

    scene
}
