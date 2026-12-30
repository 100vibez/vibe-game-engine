//! Offscreen rendering without a window.
//!
//! Renders a scene through the same spawning, extraction and render graph code
//! as [`Game`](crate::Game), and returns the result as an image. This is what
//! the automated rendering tests are built on.

use glam::{Quat, Vec3};
use image::{Rgba32FImage, RgbaImage};
use vibe_core::ecs::{With, World};
use vibe_core::Transform;
use vibe_renderer::graph::PassTime;
use vibe_renderer::timing::FrameTimes;
use vibe_renderer::work::FrameCounts;
use vibe_renderer::{Camera, RenderConfig, RenderContext, SceneBouncedLight, OBJECT_DEPTH_FORMAT};
use vibe_scene::SceneDocument;

use super::capture::{read_depth_texture, read_hdr_texture, read_texture};
use super::scene_renderer::SceneRenderer;
use super::TextureSettings;
use crate::open_worlds::SceneHandovers;

/// More frames than the light of any scene needs to be measured.
const MEASURED_WITHIN: u32 = 2_000;
/// Fixed time step, so that offscreen renders are reproducible.
const FRAME_SECONDS: f32 = 1.0 / 60.0;

/// Renders a scene to an image without opening a window.
///
/// It draws with a [`SceneRenderer`] of its own, on a device of its own, and reads the
/// picture back.
pub struct HeadlessRenderer {
    frames: SceneRenderer,
    target: wgpu::Texture,
    /// How long each frame is for what changes with time.
    frame_seconds: f32,
}

impl HeadlessRenderer {
    /// Creates an offscreen renderer and spawns the scene into it.
    ///
    /// Returns an error if there is no usable GPU adapter, or if the scene or
    /// the render pipeline cannot be created.
    pub fn new(
        scene: SceneDocument,
        config: RenderConfig,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        Self::with_textures(scene, config, &TextureSettings::default(), width, height)
    }

    /// The same as [`Self::new`], with settings for the textures of materials.
    pub fn with_textures(
        scene: SceneDocument,
        config: RenderConfig,
        textures: &TextureSettings,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new_headless_with_rays(
            width,
            height,
            config.ray_shadows,
        ))
        .map_err(|err| err.to_string())?;
        let target = create_target(&context);
        let mut frames = SceneRenderer::with_world(context, config, textures, World::new())?;
        crate::game::spawn_scene_document(&mut frames.world, scene)
            .map_err(|err| err.to_string())?;

        Ok(Self {
            frames,
            target,
            frame_seconds: FRAME_SECONDS,
        })
    }

    /// Describes the GPU that draws, with its driver and the API below `wgpu`.
    pub fn gpu(&self) -> String {
        let info = self.frames.state.context.adapter.get_info();
        let driver = format!("{} {}", info.driver, info.driver_info);
        let driver = match driver.trim() {
            "" => "driver of the system",
            driver => driver,
        };
        format!("{}, {}, {driver}", info.name, info.backend)
    }

    /// Returns how much memory of the GPU the textures of materials need, in bytes.
    pub fn texture_memory(&self) -> usize {
        self.frames.state.texture_memory()
    }

    /// Returns how long preparing and uploading the textures of materials has taken so far.
    /// Reading their files is not in it.
    pub fn texture_time(&self) -> std::time::Duration {
        self.frames.state.texture_time()
    }

    /// Returns how much work the last frame that was drawn gave the GPU.
    pub fn frame_counts(&self) -> FrameCounts {
        self.frames.state.frame_counts()
    }

    /// Switches measuring the times of the frame on or off, as
    /// [`RenderState::set_measuring`](super::RenderState::set_measuring) does in a game. It is off at first.
    pub fn set_measuring(&mut self, on: bool) {
        self.frames.state.set_measuring(on);
    }

    /// Returns the times of the newest frame whose times are known, as
    /// [`RenderState::frame_times`](super::RenderState::frame_times) does in a game.
    pub fn frame_times(&self) -> Option<&FrameTimes> {
        self.frames.state.frame_times()
    }

    /// Returns the number of the next frame, the one that [`FrameTimes::frame`] counts.
    pub fn frame_index(&self) -> u64 {
        self.frames.state.frame_index()
    }

    /// Sets how long each frame is for what changes with time, such as the exposure and the
    /// light that bounces. It is a sixtieth of a second at first.
    pub fn set_frame_seconds(&mut self, seconds: f32) {
        self.frame_seconds = seconds;
    }

    /// Returns the ECS world, for changing the scene between frames.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.frames.world
    }

    /// Changes the size of the picture, like a window whose size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.frames.state.context.resize(width, height);
        self.frames.state.resize(width, height);
        self.target = create_target(&self.frames.state.context);
    }

    /// Changes the configuration of the renderer, as a game does while it runs.
    pub fn set_config(&mut self, config: RenderConfig) {
        if self.frames.state.update_pipeline_config(config) {
            self.frames.state.rebuild_pipeline();
        }
    }

    /// Moves all cameras of the scene to a place.
    pub fn move_camera(&mut self, position: Vec3, rotation: Quat) {
        let mut cameras = self
            .frames
            .world
            .query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut self.frames.world) {
            transform.position = position;
            transform.rotation = rotation;
        }
    }

    /// Renders the given number of frames and returns the last one.
    ///
    /// Temporal effects such as TAA need several frames to settle.
    pub fn render(&mut self, frames: u32) -> Result<RgbaImage, String> {
        self.draw(frames)?;
        let context = &self.frames.state.context;
        read_texture(&context.device, &context.queue, &self.target)
    }

    /// Renders the given number of frames and returns the light of the last one,
    /// before exposure and tone mapping. Temporal anti-aliasing, if on, has already
    /// mixed it. The values are linear and can be larger than 1.
    ///
    /// With temporal anti-aliasing, the alpha is the brightness that a pixel really has more than
    /// the picture shows. Bloom gets it (REQ-RND-103).
    ///
    /// The size of the picture follows the render scale.
    pub fn render_hdr(&mut self, frames: u32) -> Result<Rgba32FImage, String> {
        self.draw(frames)?;
        let context = &self.frames.state.context;
        let after_lens = self.frames.state.picture_of_lens();
        let texture = match &after_lens {
            Some(view) => view.texture(),
            None => &self.frames.state.hdr_target.texture,
        };
        read_hdr_texture(&context.device, &context.queue, texture)
    }

    /// Returns the depth of the solid things in the last picture, row by row: from 0 at the
    /// near plane of the camera to 1 at the far plane, as
    /// [`SceneRenderer::draw_depth`] draws it. A pixel that shows no solid thing has 1, also
    /// behind glass. The small shifts of the camera by temporal smoothing are not in it.
    ///
    /// It draws the depth again, which changes neither the pictures that follow nor
    /// [`Self::frame_counts`].
    ///
    /// # Errors
    ///
    /// When no picture was drawn yet, or when the GPU does not give the depth back.
    pub fn depth(&mut self) -> Result<Vec<f32>, String> {
        if self.frame_index() == 0 {
            return Err("no picture was drawn yet".to_string());
        }
        let device = &self.frames.state.context.device;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Headless Depth"),
            size: self.target.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OBJECT_DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.frames.draw_depth(&view);
        let context = &self.frames.state.context;
        read_depth_texture(&context.device, &context.queue, &target)
    }

    /// Renders frames and waits until the GPU has finished them, without reading a
    /// picture. For measuring how long frames take.
    pub fn run(&mut self, frames: u32) -> Result<(), String> {
        self.draw(frames)?;
        let device = &self.frames.state.context.device;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    /// Renders one frame, one pass at a time, and returns the time of each pass.
    ///
    /// The passes are in the order in which they ran. Waiting for the GPU after
    /// each makes the sum larger than the time of a normal frame.
    pub fn measure_passes(&mut self) -> Result<Vec<PassTime>, String> {
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.frames.run(&view, self.frame_seconds, true)
    }

    /// Whether the probes of indirect light rest after the frames rendered so far: they have
    /// measured the light of the scene as it is, and no scene for their rays is being
    /// prepared or held back. `None` when there are no probes, or before the first frame.
    #[must_use]
    pub fn probes_rest(&self) -> Option<bool> {
        self.frames.state.features.probes_rest()
    }

    /// Whether the light of the surroundings is still being found after the frames rendered so far:
    /// by the probes of indirect light, or by the threads that look how open the sky is. A picture
    /// of a still scene can still change until then.
    #[must_use]
    pub fn measures_light(&self) -> bool {
        self.frames.state.features.measures_light()
    }

    /// How often each probe measured the scene as the last frame had it: `u32::MAX` once they
    /// rest, 0 while a newer scene for their rays is being prepared. `None` when there are no
    /// probes, or before the first frame.
    #[must_use]
    pub fn probe_rounds(&self) -> Option<u32> {
        self.frames.state.features.probe_rounds()
    }

    /// Renders frames until the light that bounces was measured as often as the scene asks for
    /// before it is shown (`SceneBouncedLight::rounds_before_picture`), and returns how many. It
    /// is at least one, which tells whether there are probes. A game shows a scene after 2
    /// seconds at most; this has no such limit.
    ///
    /// Without it, the first pictures show the light while it is being found.
    pub fn measure_light(&mut self) -> Result<u32, String> {
        self.frames.state.features.draw_unseen(true);
        let measured = self.measure_rounds();
        self.frames.state.features.draw_unseen(false);
        measured
    }

    fn measure_rounds(&mut self) -> Result<u32, String> {
        let light = self.frames.world.get_resource::<SceneBouncedLight>();
        let wanted = light.copied().unwrap_or_default().rounds_before_picture;
        for frames in 1..=MEASURED_WITHIN {
            self.run(1)?;
            let rounds = self.probe_rounds();
            if rounds.is_none_or(|rounds| rounds >= wanted) {
                return Ok(frames);
            }
        }
        Err(format!(
            "the light is not measured after {MEASURED_WITHIN} frames"
        ))
    }

    /// Holds back the scenes of the rays of the probes that have been prepared, or lets
    /// them in again with `false`, so that a test can make changes overlap. The first scene
    /// is not held. Without probes it does nothing.
    pub fn hold_probe_scenes(&mut self, on: bool) {
        self.frames.state.features.hold_probe_scenes(on);
    }

    /// Makes so many blocks of the openness of the sky in each frame, in the frame itself, and none
    /// on the threads, so that a test has the same frames on every computer (REQ-RND-156). It can be
    /// a part of a block, or 0. `None` gives them to the threads again. A block that a thread has
    /// begun still comes, so set it while [`Self::measures_light`] says no. Before the first frame,
    /// and without that openness, it does nothing.
    pub fn pace_open_sky(&mut self, blocks: Option<f32>) {
        self.frames.state.features.pace_open_sky(blocks);
    }

    /// Tells the renderer that its world holds another scene from now on, as a change of
    /// scene does when it is handed over (REQ-SCENE-045): what the probes of indirect light
    /// measured before is not shown any more.
    pub fn hand_over_scene(&mut self) {
        SceneHandovers::count(self.world_mut());
    }

    fn draw(&mut self, frames: u32) -> Result<(), String> {
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        for _ in 0..frames.max(1) {
            self.frames.draw(&view, self.frame_seconds)?;
        }
        Ok(())
    }
}

fn create_target(context: &RenderContext) -> wgpu::Texture {
    context.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Headless Render Target"),
        size: wgpu::Extent3d {
            width: context.surface_config.width,
            height: context.surface_config.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: context.surface_format(),
        usage: context.surface_config.usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
