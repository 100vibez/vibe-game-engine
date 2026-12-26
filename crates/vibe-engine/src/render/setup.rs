//! Render setup and frame rendering using the render graph.
//!
//! This module provides `setup_renderer` which integrates the vibe-renderer
//! render graph executor with vibe-engine's game loop.

use super::camera_view::view_size;
use super::capture::{capture_surface_texture, RenderCaptureRequest};
use super::{DisplayScale, RenderConfigResource, ScreenSize, TextureSettings};
use vibe_core::ecs::{Mut, World};
use vibe_core::{PendingResize, Phase};

use crate::asset_loading::Stores;
use crate::asset_queue::{AssetBudget, AssetQueue};
use crate::core::WindowHandle;
use crate::editor_channel::{frame_view, PlayInEditor, FRAME_FORMAT};

use super::extraction::{extract_scene_data, ExtractedSceneData};
use super::state::{PictureUse, RenderState};
use crate::open_worlds::{begin_first, HeldScene, KeepsPictures};

mod startup;
pub(crate) use startup::GraphicsFailure;
mod surface_watch;
use surface_watch::{Action, SurfaceWatch};

/// Seconds after which any exposure has adapted.
const ADAPTED: f32 = 1000.0;
/// The time that a frame may use for copies while nobody sees the scene.
const UNSEEN_COPIES: std::time::Duration = std::time::Duration::from_millis(8);
/// Time of a frame while the window is hidden.
const HIDDEN_FRAME: std::time::Duration = std::time::Duration::from_millis(10);

/// Sets up the render graph-based renderer for the Game builder.
///
/// This replaces `setup_auto_render` with a modular render graph approach. The renderer
/// draws into the window, or, for a game that the editor plays in its Viewport, into the
/// frames that it hands to the editor (REQ-CORE-019).
pub fn setup_renderer(app: &mut crate::core::App) {
    let mut startup = startup::Startup::default();
    app.insert_resource(startup::GraphicsFailure::default());
    let mut surface_watch = SurfaceWatch::default();
    if let Some(request) = RenderCaptureRequest::from_env() {
        app.insert_resource(request);
    }

    app.add_system_in(Phase::Draw, move |world: &mut World| {
        // Initialize renderer on first frame
        if !startup.ready(world, start_renderer) {
            return;
        }
        resize_if_asked(world);
        render_frame(world, &mut surface_watch);
    });
}

/// Makes the renderer, for the window or for the editor's frames, once there is one of them.
/// A missing target leaves startup pending until another frame.
fn start_renderer(world: &mut World) -> Result<bool, String> {
    let config = world.get_resource::<RenderConfigResource>().cloned();
    let config = config.unwrap_or_default();
    let textures = world.get_resource::<TextureSettings>().cloned();
    let textures = textures.unwrap_or_default();
    let mut context = if let Some(window) = world.get_resource::<WindowHandle>() {
        let size = window.window().inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        let context = pollster::block_on(vibe_renderer::RenderContext::new_with_rays(
            window.window(),
            config.0.ray_shadows,
        ));
        match context {
            Err(vibe_renderer::RenderError::WindowHandle(wgpu::rwh::HandleError::Unavailable)) => {
                return Ok(false);
            }
            result => result.map_err(|error| error.to_string())?,
        }
    } else if let Some((w, h)) = world
        .get_resource::<PlayInEditor>()
        .and_then(PlayInEditor::size)
    {
        if w == 0 || h == 0 {
            return Ok(false);
        }
        let mut ctx = pollster::block_on(vibe_renderer::RenderContext::new_headless_with_rays(
            w,
            h,
            config.0.ray_shadows,
        ))
        .map_err(|error| error.to_string())?;
        ctx.surface_config.format = FRAME_FORMAT;
        ctx
    } else {
        return Ok(false);
    };
    if context.surface.is_some() {
        let vsync = world
            .get_resource::<vibe_core::WindowConfig>()
            .is_none_or(|w| w.vsync);
        context.set_vsync(vsync);
    }
    world.insert_resource(RenderState::from_context(context, config.0, &textures)?);
    world.insert_resource(KeepsPictures);
    begin_first(world);
    log::info!("RenderGraph-based renderer initialized");
    Ok(true)
}

/// Follows a new size of the window, or of the editor's Viewport.
fn resize_if_asked(world: &mut World) {
    let Some(PendingResize(width, height)) = world.get_resource::<PendingResize>().copied() else {
        return;
    };
    world.remove_resource::<PendingResize>();
    if width == 0 || height == 0 {
        return;
    }
    if let Some(mut state) = world.get_resource_mut::<RenderState>() {
        log::debug!("Handling resize to {}x{}", width, height);
        state.context.resize(width, height);
        state.resize(width, height);
    }
}

/// What a frame draws into: the texture of the window's surface, or a frame for the editor.
enum Target {
    Surface(wgpu::SurfaceTexture),
    Frame(wgpu::Texture),
}

impl Target {
    fn texture(&self) -> &wgpu::Texture {
        match self {
            Self::Surface(output) => &output.texture,
            Self::Frame(texture) => texture,
        }
    }

    /// Shows the picture in the window. A frame for the editor is handed over afterwards.
    fn present(self, queue: &wgpu::Queue) {
        if let Self::Surface(output) = self {
            queue.present(output);
        }
    }
}

/// What a frame draws, taken from the world before the render state leaves it.
struct FrameWork {
    pipeline_config: Option<RenderConfigResource>,
    /// The frame for the editor, when the game plays in its Viewport.
    handed: Option<wgpu::Texture>,
    window: Option<WindowHandle>,
    scene_data: ExtractedSceneData,
    delta_time: f32,
    capture_request: Option<RenderCaptureRequest>,
    copy_budget: std::time::Duration,
    picture: PictureUse,
}

/// Renders a frame using the render graph pipeline.
fn render_frame(world: &mut World, surface_watch: &mut SurfaceWatch) {
    let pipeline_config = world.get_resource::<RenderConfigResource>().cloned();
    let Some(size) = size_of_view(world, pipeline_config.as_ref()) else {
        return;
    };
    let (slot, handed) = match editor_frame(world) {
        Ok(handed) => handed.unzip(),
        Err(error) => {
            log::error!("No frame for the editor: {error}");
            return;
        }
    };
    let window = world.get_resource::<WindowHandle>().cloned();
    note_display(world, window.as_ref());
    let picture = PictureUse::next(world);
    let work = FrameWork {
        pipeline_config,
        handed,
        window,
        scene_data: extract_scene_data(world, size),
        delta_time: frame_length(world, picture),
        capture_request: world.get_resource::<RenderCaptureRequest>().cloned(),
        copy_budget: copy_budget(world, picture),
        picture,
    };
    note_camera(world, &work.scene_data);
    // The render state leaves the world while it draws, so that it can read the stores of
    // the assets.
    let outcome = world.resource_scope(|world, mut render_state: Mut<RenderState>| {
        draw(world, &mut render_state, work, surface_watch)
    });
    let Some(outcome) = outcome else {
        return;
    };
    if let Some(slot) = outcome.frame_to_hand_over(slot) {
        hand_over(world, slot);
    }
    if outcome.captured == Some(true) {
        note_captured(world);
    }
}

/// The size of the view that the camera draws in this frame, with the configuration of this
/// frame. `None` without a renderer.
fn size_of_view(world: &World, config: Option<&RenderConfigResource>) -> Option<(u32, u32)> {
    let state = world.get_resource::<RenderState>()?;
    let config = config.map_or(&state.pipeline_config, |config| &config.0);
    Some(view_size(config, state.dimensions()))
}

/// Notes the view of the camera of this frame in the trace.
fn note_camera(world: &mut World, scene: &ExtractedSceneData) {
    let (view, projection) = (&scene.camera.view, &scene.camera.projection);
    let matrices = (view.to_cols_array(), projection.to_cols_array());
    crate::frame_trace::note_camera(world, matrices.0, matrices.1);
}

struct DrawOutcome {
    drawn: bool,
    captured: Option<bool>,
}

impl DrawOutcome {
    fn frame_to_hand_over(&self, slot: Option<u32>) -> Option<u32> {
        slot.filter(|_| self.drawn)
    }
}

#[cfg(test)]
#[test]
fn req_core_029_failed_draw_does_not_hand_over_undefined_frame() {
    let failed = DrawOutcome {
        drawn: false,
        captured: None,
    };
    assert_eq!(failed.frame_to_hand_over(Some(3)), None);
    let drawn = DrawOutcome {
        drawn: true,
        captured: None,
    };
    assert_eq!(drawn.frame_to_hand_over(Some(3)), Some(3));
}

/// Draws the frame of `work` and shows it in the window. Only successful draws may be handed
/// to the editor, since a new frame target otherwise may still have undefined contents.
fn draw(
    world: &mut World,
    render_state: &mut RenderState,
    work: FrameWork,
    surface_watch: &mut SurfaceWatch,
) -> Option<DrawOutcome> {
    if let Some(config) = work.pipeline_config {
        if render_state.update_pipeline_config(config.0) {
            render_state.rebuild_pipeline();
        }
    }
    let output = match work.handed {
        Some(texture) => Target::Frame(texture),
        None => window_target(world, render_state, work.window.as_ref(), surface_watch)?,
    };
    let view = output
        .texture()
        .create_view(&wgpu::TextureViewDescriptor::default());

    let stores = Stores::of(world);
    render_state.take_copies_within(work.copy_budget);
    render_state.use_picture(work.picture);
    let drawn = render_state.render_graph_frame(&view, &work.scene_data, stores, work.delta_time);
    if let Err(err) = &drawn {
        log::warn!("Render graph execution error: {}", err);
    }
    note_copies(world, render_state.pending_copies());
    note_missing(world, render_state);
    note_undecoded(world, render_state.take_undecoded());

    let frame = render_state.frame_index();
    let wanted = work
        .capture_request
        .filter(|request| work.picture != PictureUse::Covered && request.should_capture(frame));
    let captured = wanted.map(|request| capture(render_state, output.texture(), &request));

    crate::frame_trace::note_present(world, false);
    output.present(&render_state.context.queue);
    crate::frame_trace::note_present(world, true);
    // The first frame is the first that ran its passes. Later ones count also without them, so
    // that a pass sees that it missed some.
    if frame > 0 || !render_state.waits_for_shaders() {
        render_state.next_frame();
    }
    // The editor shows that the game starts until there is a picture of it.
    let is_empty = world.get_resource::<HeldScene>();
    let is_empty = is_empty.is_some_and(HeldScene::is_first);
    Some(DrawOutcome {
        drawn: drawn.is_ok() && !is_empty,
        captured,
    })
}

/// The texture of the window for this frame, if it has one. Notes how long the frame waited.
fn window_target(
    world: &mut World,
    render_state: &mut RenderState,
    window: Option<&WindowHandle>,
    surface_watch: &mut SurfaceWatch,
) -> Option<Target> {
    let started = std::time::Instant::now();
    let acquired = acquire_texture(render_state, window, surface_watch);
    crate::frame_trace::note_acquire_wait(world, started.elapsed());
    acquired.map(Target::Surface)
}

/// Notes that the picture of the request was written.
fn note_captured(world: &mut World) {
    if let Some(mut resource) = world.get_resource_mut::<RenderCaptureRequest>() {
        resource.captured = true;
    }
}

/// The frame for the editor that this frame draws into, and its slot; `None` for a game
/// with a window.
fn editor_frame(world: &mut World) -> Result<Option<(u32, wgpu::Texture)>, String> {
    if !world.contains_resource::<PlayInEditor>() {
        return Ok(None);
    }
    world.resource_scope(|world, mut play: Mut<PlayInEditor>| {
        let state = world.get_resource::<RenderState>().ok_or("no renderer")?;
        play.target(
            (&state.context.device, &state.context.queue),
            state.dimensions(),
        )
        .map(Some)
    })
}

/// Starts handing the frame of `slot`, which this frame drew, over to the editor; the GPU
/// reads it back while the game goes on.
fn hand_over(world: &mut World, slot: u32) {
    // What the editor draws its tools over the frame with (ADR-0130).
    let watched = world.resource::<PlayInEditor>().watched().to_vec();
    let view = frame_view(world, &watched);
    let handed = world.resource_scope(|world, mut play: Mut<PlayInEditor>| {
        let state = world.resource::<RenderState>();
        let gpu = (&state.context.device, &state.context.queue);
        play.submit(gpu, slot, view)
    });
    if let Err(error) = handed {
        log::error!("The frame cannot be handed to the editor: {error}");
    }
}

/// Writes the picture of the frame to the file of the request. Returns whether it is written.
/// The time that this frame may use to take the copies of assets that threads have made:
/// what the loading system left of the budget (REQ-ASSET-009).
fn copy_budget(world: &World, picture: PictureUse) -> std::time::Duration {
    if picture == PictureUse::Covered {
        return UNSEEN_COPIES;
    }
    let budget = world.get_resource::<AssetBudget>().copied();
    let spent = world.get_resource::<AssetQueue>().map(AssetQueue::spent);
    let budget = budget.unwrap_or_default().0;
    budget.saturating_sub(spent.unwrap_or_default())
}

/// Writes the scale of the display and the size of the picture of this frame into the world.
/// Both are read in every frame: the window can move to another display.
fn note_display(world: &mut World, window: Option<&WindowHandle>) {
    let scale_factor = match window {
        Some(handle) => handle.window().scale_factor() as f32,
        // The scale of the editor, for a game that it plays in its Viewport.
        None => world
            .get_resource::<PlayInEditor>()
            .map_or(1.0, PlayInEditor::scale),
    };
    DisplayScale(scale_factor).put_into(world);
    let size = world
        .get_resource::<RenderState>()
        .map(RenderState::dimensions);
    if let Some((width, height)) = size {
        ScreenSize { width, height }.put_into(world);
    }
}

/// The length of the frame for the renderer, in seconds. The exposure and the steps of
/// bounced light follow it. While nobody sees the scene, both arrive at once.
fn frame_length(world: &World, picture: PictureUse) -> f32 {
    if picture == PictureUse::Covered {
        return ADAPTED;
    }
    let time = world.get_resource::<vibe_core::Time>();
    time.map_or(0.016, vibe_core::Time::delta_secs)
}

/// Says what a scene that nobody sees yet still needs.
fn note_missing(world: &mut World, render_state: &RenderState) {
    if !world.contains_resource::<HeldScene>() {
        return;
    }
    let missing = render_state.missing(world);
    world.resource_mut::<HeldScene>().note(missing);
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
    let images = world.get_resource::<vibe_assets::Assets<vibe_assets::EncodedImage>>();
    let seen = images.map(vibe_assets::Assets::outdated);
    let seen = seen.unwrap_or_default();
    let Some(mut queue) = world.get_resource_mut::<AssetQueue>() else {
        return;
    };
    for (id, file, reason) in pictures {
        queue.fail_picture(id, (file, reason), seen);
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
