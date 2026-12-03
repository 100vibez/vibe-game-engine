//! Offscreen rendering without a window.
//!
//! Renders a scene through the same spawning, extraction and render graph code
//! as [`Game`](crate::Game), and returns the result as an image. This is what
//! the automated rendering tests are built on.

use bevy_ecs::prelude::World;
use image::{Rgba32FImage, RgbaImage};
use vibe_renderer::{RenderContext, RenderPipelineConfig};
use vibe_scene::SceneDocument;

use super::capture::{read_hdr_texture, read_texture};
use super::extraction::extract_scene_data;
use super::state::RenderState;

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
        config: RenderPipelineConfig,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new_headless(width, height))
            .map_err(|err| err.to_string())?;
        let target = context.device.create_texture(&wgpu::TextureDescriptor {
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
        });
        let state = RenderState::from_context(context, config)?;

        let mut world = World::new();
        crate::game::spawn_scene_document(&mut world, scene).map_err(|err| err.to_string())?;

        Ok(Self {
            world,
            state,
            target,
        })
    }

    /// Returns the ECS world, for changing the scene between frames.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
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
    /// before exposure, tone mapping and anti-aliasing. The values are linear
    /// and can be larger than 1.
    ///
    /// The size of the picture follows the render scale.
    pub fn render_hdr(&mut self, frames: u32) -> Result<Rgba32FImage, String> {
        self.draw(frames)?;
        let context = &self.state.context;
        let texture = &self.state.hdr_target.texture;
        read_hdr_texture(&context.device, &context.queue, texture)
    }

    fn draw(&mut self, frames: u32) -> Result<(), String> {
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());

        for _ in 0..frames.max(1) {
            let scene_data = extract_scene_data(&mut self.world, self.state.aspect_ratio());
            self.state
                .render_graph_frame(&view, &scene_data, FRAME_SECONDS)
                .map_err(|err| err.to_string())?;
            self.state.next_frame();
        }
        Ok(())
    }
}
