//! Physics demo: bodies fall on a stone platform and a character walks from gravel to wood,
//! under rain and wind that the keys change. Every sound is computed by the engine from the
//! surfaces, the contacts, the steps and the weather settings (REQ-AUDIO-030).
//!
//! Controls:
//! - SPACE: drop a wooden cube; S: drop a metal sphere
//! - R: clear every dropped body
//! - UP/DOWN: change vertical gravity by one; G: restore it
//! - LEFT/RIGHT (hold): walk along the path
//! - X/Z: more or less rain; V/C: more or less wind

use rand::rngs::StdRng;
use vibe_engine::core::WindowHandle;
use vibe_engine::prelude::*;

mod controls;
mod render;
mod scene;
mod stored;
#[cfg(test)]
mod tests;
mod walk;
mod weather;

use render::{handle_resize, initialize_renderer, render_frame, RenderState};
use scene::DropRng;

/// Mesh type for rendering
#[derive(Clone, Copy, PartialEq, Eq)]
enum MeshType {
    Cube,
    Sphere,
}

/// Marker component for physics entities we want to render
#[derive(Clone)]
struct PhysicsRenderable {
    color: [f32; 4],
    half_extents: Vec3,
    mesh_type: MeshType,
}

/// Resource to track spawned entity count
#[derive(Default)]
struct SpawnCount(u32);

fn main() {
    // Warnings show without RUST_LOG: a missing surface file or a missing sound output
    let shown = env_logger::Env::default().default_filter_or("warn");
    env_logger::Builder::from_env(shown).init();
    log::info!("Physics Demo starting...");

    let mut app = App::new();

    // Use DefaultPlugins for convenience (includes Core, Render, Physics, Audio)
    app.insert_resource(WindowConfig::new("Physics Demo - Vibe Engine", 1280, 720))
        .add_plugin(DefaultPlugins);
    configure(&mut app, DropRng(rand::make_rng::<StdRng>()));

    // Draw in the last phase of the frame, once the window has a renderer
    let mut last_size = (0u32, 0u32);
    app.add_system_in(Phase::Draw, move |world: &mut World| {
        if world.get_resource::<RenderState>().is_none() {
            if let Some(size) = start_renderer(world) {
                last_size = size;
            }
            return;
        }
        handle_resize(world, &mut last_size);
        render_frame(world);
    });

    app.run();
}

/// Creates the renderer when the window exists, and returns the size of its surface.
fn start_renderer(world: &mut World) -> Option<(u32, u32)> {
    let made = {
        let window_handle = world.get_resource::<WindowHandle>()?;
        initialize_renderer(window_handle.window())
    };
    let state = made
        .map_err(|e| log::error!("Failed to initialize renderer: {e}"))
        .ok()?;
    let size = state.size();
    world.insert_resource(state);
    log::info!("Renderer initialized!");
    Some(size)
}

/// Adds the systems, resources and scene of the demo to an app that has the default plugins.
/// The tests build the demo with this too, with fixed random choices.
fn configure(app: &mut App, drops: DropRng) {
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    app.insert_resource(AssetRoot::new(assets))
        .insert_resource(SpawnCount::default())
        .insert_resource(drops)
        .insert_resource(weather::Weather::default())
        .insert_resource(controls::Title::default())
        .add_system(controls::drop_system)
        .add_system(controls::gravity_control_system)
        .add_system(walk::walk_system)
        .add_system(weather::weather_control_system)
        .add_system(controls::update_title_system);
    scene::setup_scene(app.world_mut());
    log::info!(
        "Controls: SPACE=cube, S=sphere, R=clear, UP/DOWN/G=gravity, LEFT/RIGHT=walk, \
         X/Z=rain, V/C=wind"
    );
}
