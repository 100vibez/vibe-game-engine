//! Render setup and frame rendering using the render graph.
//!
//! This module provides `setup_renderer` which integrates the vibe-renderer
//! render graph executor with vibe-engine's game loop.

use super::capture::{capture_surface_texture, RenderCaptureRequest};
use super::{DisplayScale, RenderConfigResource, TextureSettings};
use vibe_core::ecs::{Mut, World};
use vibe_core::{PendingResize, Phase};

use crate::asset_loading::Stores;
use crate::asset_queue::{AssetBudget, AssetQueue};
use crate::core::WindowHandle;

use super::extraction::extract_scene_data;
use super::overlay::DebugOverlay;
use super::state::RenderState;

mod surface_watch;
use surface_watch::{Action, SurfaceWatch};

/// Time of a frame while the window is hidden.
const HIDDEN_FRAME: std::time::Duration = std::time::Duration::from_millis(10);

/// Sets up the render graph-based renderer for the Game builder.
///
/// This replaces `setup_auto_render` with a modular render graph approach.
pub fn setup_renderer(app: &mut crate::core::App) {
    let mut render_initialized = false;
    let mut surface_watch = SurfaceWatch::default();
    if let Some(request) = RenderCaptureRequest::from_env() {
        app.insert_resource(request);
    }

    app.add_system_in(Phase::Draw, move |world: &mut World| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                let config = world
                    .get_resource::<RenderConfigResource>()
                    .cloned()
                    .unwrap_or_default();
                let textures = world
                    .get_resource::<TextureSettings>()
                    .cloned()
                    .unwrap_or_default();
                let vsync = world
                    .get_resource::<vibe_core::WindowConfig>()
                    .is_none_or(|window| window.vsync);
                match RenderState::new(window_handle.window(), config.0, &textures) {
                    Ok(mut state) => {
                        state.context.set_vsync(vsync);
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("RenderGraph-based renderer initialized");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize renderer: {}", e);
                        return;
                    }
                }
            }
            return;
        }

        // Handle resize from window events
        if let Some(pending_resize) = world.get_resource::<PendingResize>().copied() {
            let (width, height) = (pending_resize.0, pending_resize.1);
            if width > 0 && height > 0 {
                if let Some(mut state) = world.get_resource_mut::<RenderState>() {
                    log::debug!("Handling resize to {}x{}", width, height);
                    state.context.resize(width, height);
                    state.resize(width, height);
                }
            }
            world.remove_resource::<PendingResize>();
        }

        // Render frame
        render_frame(world, &mut surface_watch);
    });
}

/// Renders a frame using the render graph pipeline.
fn render_frame(world: &mut World, surface_watch: &mut SurfaceWatch) {
    // Get render state and aspect ratio
    let aspect = {
        let Some(state) = world.get_resource::<RenderState>() else {
            return;
        };
        state.aspect_ratio()
    };

    let pipeline_config = world.get_resource::<RenderConfigResource>().cloned();

    let overlay: Option<DebugOverlay> = world
        .get_resource::<DebugOverlay>()
        .filter(|d| !d.lines.is_empty())
        .map(|d| DebugOverlay {
            lines: d.lines.clone(),
            font_size: d.font_size,
        });

    let window = world.get_resource::<WindowHandle>().cloned();
    // Read every frame, as the window can move to another display.
    let scale_factor = window
        .as_ref()
        .map_or(1.0, |handle| handle.window().scale_factor() as f32);
    DisplayScale(scale_factor).put_into(world);

    let scene_data = extract_scene_data(world, aspect);
    let delta_time = world
        .get_resource::<vibe_core::Time>()
        .map(|t| t.delta_secs())
        .unwrap_or(0.016);

    let capture_request = world.get_resource::<RenderCaptureRequest>().cloned();
    let copy_budget = copy_budget(world);

    // The render state leaves the world while it draws, so that it can read the stores of
    // the assets.
    let captured = world.resource_scope(|world, mut render_state: Mut<RenderState>| {
        let render_state = &mut *render_state;
        if let Some(config) = pipeline_config {
            if render_state.update_pipeline_config(config.0) {
                render_state.rebuild_pipeline();
            }
        }

        let output = acquire_texture(render_state, window.as_ref(), surface_watch)?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let stores = Stores::of(world);
        render_state.take_copies_within(copy_budget);
        if let Err(err) = render_state.render_graph_frame(&view, &scene_data, stores, delta_time) {
            log::warn!("Render graph execution error: {}", err);
        }
        note_copies(world, render_state.pending_copies());
        note_undecoded(world, render_state.take_undecoded());

        // Render debug overlay
        if let Some(overlay) = overlay {
            render_debug_overlay(render_state, &view, &overlay, scale_factor);
        }

        let frame = render_state.frame_index();
        let wanted = capture_request.filter(|request| request.should_capture(frame));
        let captured = wanted.map(|request| capture(render_state, &output.texture, &request));

        render_state.context.queue.present(output);
        render_state.next_frame();
        captured
    });

    if captured == Some(true) {
        if let Some(mut resource) = world.get_resource_mut::<RenderCaptureRequest>() {
            resource.captured = true;
        }
    }
}

/// Writes the picture of the frame to the file of the request. Returns whether it is written.
/// The time that this frame may use to take the copies of assets that threads have made:
/// what the loading system left of the budget (REQ-ASSET-009).
fn copy_budget(world: &World) -> std::time::Duration {
    let budget = world.get_resource::<AssetBudget>().copied();
    let spent = world.get_resource::<AssetQueue>().map(AssetQueue::spent);
    let budget = budget.unwrap_or_default().0;
    budget.saturating_sub(spent.unwrap_or_default())
}

/// Tells the game how many copies the renderer is still making (`AssetQueue::copying`).
fn note_copies(world: &mut World, copying: usize) {
    let Some(mut queue) = world.get_resource_mut::<AssetQueue>() else {
        return;
    };
    if queue.copying() != copying {
        queue.set_copying(copying);
    }
}

/// Gives the picture files that the renderer could not decode to the loading code, which
/// sets them to failed in the next frame (REQ-ASSET-008).
fn note_undecoded(world: &mut World, pictures: Vec<(vibe_assets::AssetId, String, String)>) {
    if pictures.is_empty() {
        return;
    }
    let Some(mut queue) = world.get_resource_mut::<AssetQueue>() else {
        return;
    };
    for (id, file, reason) in pictures {
        queue.fail_picture(id, file, reason);
    }
}

fn capture(
    render_state: &RenderState,
    texture: &wgpu::Texture,
    request: &RenderCaptureRequest,
) -> bool {
    let (device, queue) = (&render_state.context.device, &render_state.context.queue);
    let frame = render_state.frame_index();
    match capture_surface_texture(device, queue, texture, &request.path) {
        Ok(()) => {
            log::info!("Captured frame {} -> {:?}", frame, request.path);
            true
        }
        Err(err) => {
            log::error!("Failed to capture frame {}: {}", frame, err);
            false
        }
    }
}

/// Asks the surface for the texture of this frame. Without one, does what `wgpu` documents
/// for the state of the surface and returns `None`; logs only when that state changes.
fn acquire_texture(
    render_state: &mut RenderState,
    window: Option<&WindowHandle>,
    surface_watch: &mut SurfaceWatch,
) -> Option<wgpu::SurfaceTexture> {
    let result = render_state.context.get_current_texture();
    let (action, note) = surface_watch.next(result.as_ref().err().copied());
    if let Some(note) = note {
        note.log();
    }
    match action {
        Action::Draw => return result.ok(),
        Action::Skip => {}
        // Nobody sees the window. The display does not slow the game down now, so this
        // keeps it from using a whole processor core.
        Action::Rest => std::thread::sleep(HIDDEN_FRAME),
        Action::Reconfigure => reconfigure_surface(render_state),
        Action::Recreate => recreate_surface(render_state, window),
    }
    None
}

/// Configures the surface again, at the size the render targets have. A new size of the
/// window arrives as a resize of its own and changes both.
fn reconfigure_surface(render_state: &mut RenderState) {
    let config = &render_state.context.surface_config;
    let (width, height) = (config.width, config.height);
    render_state.context.resize(width, height);
}

/// Creates the surface of the window again and configures it.
fn recreate_surface(render_state: &mut RenderState, window: Option<&WindowHandle>) {
    let Some(window) = window else {
        return;
    };
    let context = &mut render_state.context;
    // The old surface goes first: a window can have only one swapchain at a time.
    context.surface = None;
    match context.instance.create_surface(window.window_arc()) {
        Ok(surface) => context.surface = Some(surface),
        Err(err) => {
            log::error!("Failed to create the surface again: {err}");
            return;
        }
    }
    reconfigure_surface(render_state);
}

/// Draws the debug overlay over the finished frame, at the size of the display.
fn render_debug_overlay(
    render_state: &mut RenderState,
    view: &wgpu::TextureView,
    overlay: &DebugOverlay,
    scale_factor: f32,
) {
    let (width, height) = render_state.dimensions();
    let context = &render_state.context;
    render_state.text.draw_overlay(
        (&context.device, &context.queue),
        (view, [width, height]),
        &overlay.lines,
        overlay.font_size,
        scale_factor,
    );
}
