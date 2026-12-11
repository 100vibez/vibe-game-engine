//! Offscreen rendering without a window.
//!
//! Renders a scene through the same spawning, extraction and render graph code
//! as [`Game`](crate::Game), and returns the result as an image. This is what
//! the automated rendering tests are built on.

use glam::{Quat, Vec3};
use image::{Rgba32FImage, RgbaImage};
use vibe_core::ecs::{With, World};
use vibe_core::systems::compute_global_transforms;
use vibe_core::Transform;
use vibe_renderer::graph::PassTime;
use vibe_renderer::timing::FrameTimes;
use vibe_renderer::work::FrameCounts;
use vibe_renderer::{Camera, RenderConfig, RenderContext};
use vibe_scene::SceneDocument;

use super::capture::{read_hdr_texture, read_texture};
use super::extraction::{extract_scene_data, ExtractedSceneData};
use super::state::RenderState;
use super::TextureSettings;
use crate::asset_loading::{self, Stores};

/// Fixed time step, so that offscreen renders are reproducible.
const FRAME_SECONDS: f32 = 1.0 / 60.0;

/// Renders a scene to an image without opening a window.
pub struct HeadlessRenderer {
    world: World,
    state: RenderState,
    target: wgpu::Texture,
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
        let context = pollster::block_on(RenderContext::new_headless(width, height))
            .map_err(|err| err.to_string())?;
        let target = create_target(&context);
        let mut state = RenderState::from_context(context, config, textures)?;
        // A picture never misses an asset: each frame waits for the copies that it asks for.
        state.wait_for_copies();

        let mut world = World::new();
        crate::game::spawn_scene_document(&mut world, scene).map_err(|err| err.to_string())?;

        Ok(Self {
            world,
            state,
            target,
        })
    }

    /// Describes the GPU that draws, with its driver and the API below `wgpu`.
    pub fn gpu(&self) -> String {
        let info = self.state.context.adapter.get_info();
        let driver = format!("{} {}", info.driver, info.driver_info);
        let driver = match driver.trim() {
            "" => "driver of the system",
            driver => driver,
        };
        format!("{}, {}, {driver}", info.name, info.backend)
    }

    /// Returns how much memory of the GPU the textures of materials need, in bytes.
    pub fn texture_memory(&self) -> usize {
        self.state.texture_memory()
    }

    /// Returns how long preparing and uploading the textures of materials has taken so far.
    /// Reading their files is not in it.
    pub fn texture_time(&self) -> std::time::Duration {
        self.state.texture_time()
    }

    /// Returns how much work the last frame that was drawn gave the GPU.
    pub fn frame_counts(&self) -> FrameCounts {
        self.state.frame_counts()
    }

    /// Switches measuring the times of the frame on or off, as
    /// [`RenderState::set_measuring`] does in a game. It is off at first.
    pub fn set_measuring(&mut self, on: bool) {
        self.state.set_measuring(on);
    }

    /// Returns the times of the newest frame whose times are known, as
    /// [`RenderState::frame_times`] does in a game.
    pub fn frame_times(&self) -> Option<&FrameTimes> {
        self.state.frame_times()
    }

    /// Returns the number of the next frame, the one that [`FrameTimes::frame`] counts.
    pub fn frame_index(&self) -> u64 {
        self.state.frame_index()
    }

    /// Returns the ECS world, for changing the scene between frames.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// Changes the size of the picture, like a window whose size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.state.context.resize(width, height);
        self.state.resize(width, height);
        self.target = create_target(&self.state.context);
    }

    /// Changes the configuration of the renderer, as a game does while it runs.
    pub fn set_config(&mut self, config: RenderConfig) {
        if self.state.update_pipeline_config(config) {
            self.state.rebuild_pipeline();
        }
    }

    /// Moves all cameras of the scene to a place.
    pub fn move_camera(&mut self, position: Vec3, rotation: Quat) {
        let mut cameras = self.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut self.world) {
            transform.position = position;
            transform.rotation = rotation;
        }
    }

    /// Renders the given number of frames and returns the last one.
    ///
    /// Temporal effects such as TAA need several frames to settle.
    pub fn render(&mut self, frames: u32) -> Result<RgbaImage, String> {
        self.draw(frames)?;
        let context = &self.state.context;
        read_texture(&context.device, &context.queue, &self.target)
    }

    /// Renders the given number of frames and returns the light of the last one,
    /// before exposure and tone mapping. Temporal anti-aliasing, if on, has already
    /// mixed it. The values are linear and can be larger than 1.
    ///
    /// The size of the picture follows the render scale.
    pub fn render_hdr(&mut self, frames: u32) -> Result<Rgba32FImage, String> {
        self.draw(frames)?;
        let context = &self.state.context;
        let texture = &self.state.hdr_target.texture;
        read_hdr_texture(&context.device, &context.queue, texture)
    }

    /// Renders frames and waits until the GPU has finished them, without reading a
    /// picture. For measuring how long frames take.
    pub fn run(&mut self, frames: u32) -> Result<(), String> {
        self.draw(frames)?;
        let device = &self.state.context.device;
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
        let scene_data = self.read_world();
        let stores = Stores::of(&self.world);
        let times = self
            .state
            .run_graph(&view, (&scene_data, stores), FRAME_SECONDS, true)
            .map_err(|err| err.to_string())?;
        asset_loading::fail_pictures(&mut self.world, self.state.take_undecoded());
        self.state.next_frame();
        Ok(times)
    }

    /// Reads the world for a frame. The world has no systems, so what the systems of a game
    /// do before a frame is drawn happens here: the transforms, and loading the assets that
    /// are new.
    fn read_world(&mut self) -> ExtractedSceneData {
        compute_global_transforms(&mut self.world);
        let scene_data = extract_scene_data(&mut self.world, self.state.aspect_ratio());
        asset_loading::load(&mut self.world, &scene_data.named);
        scene_data
    }

    fn draw(&mut self, frames: u32) -> Result<(), String> {
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());

        for _ in 0..frames.max(1) {
            let scene_data = self.read_world();
            let stores = Stores::of(&self.world);
            self.state
                .render_graph_frame(&view, &scene_data, stores, FRAME_SECONDS)
                .map_err(|err| err.to_string())?;
            asset_loading::fail_pictures(&mut self.world, self.state.take_undecoded());
            self.state.next_frame();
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
