//! GPU render state and resources.

#![allow(dead_code)]

use std::sync::Arc;

use vibe_ui::render::{TextRenderer, UiPipeline};

use crate::entity_renderer::EntityRenderer;
use crate::gizmo::GizmoRenderer;
use crate::grid::GridRenderer;

/// GPU render state containing all rendering resources.
pub struct RenderState {
    pub(crate) surface: wgpu::Surface<'static>,
    pub(crate) device: Arc<wgpu::Device>,
    pub(crate) queue: Arc<wgpu::Queue>,
    pub(crate) config: wgpu::SurfaceConfiguration,
    pub(crate) ui_pipeline: UiPipeline,
    pub(crate) text_renderer: TextRenderer,
    pub(crate) grid_renderer: GridRenderer,
    pub(crate) entity_renderer: EntityRenderer,
    pub(crate) gizmo_renderer: GizmoRenderer,
    pub(crate) depth_texture: wgpu::Texture,
    pub(crate) depth_view: wgpu::TextureView,
}

impl RenderState {
    /// Creates a new render state with all GPU resources.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        surface: wgpu::Surface<'static>,
        device: Arc<wgpu::Device>,
        queue: Arc<wgpu::Queue>,
        config: wgpu::SurfaceConfiguration,
        ui_pipeline: UiPipeline,
        text_renderer: TextRenderer,
        grid_renderer: GridRenderer,
        entity_renderer: EntityRenderer,
        gizmo_renderer: GizmoRenderer,
        depth_texture: wgpu::Texture,
        depth_view: wgpu::TextureView,
    ) -> Self {
        Self {
            surface,
            device,
            queue,
            config,
            ui_pipeline,
            text_renderer,
            grid_renderer,
            entity_renderer,
            gizmo_renderer,
            depth_texture,
            depth_view,
        }
    }

    /// Returns the surface configuration.
    pub fn config(&self) -> &wgpu::SurfaceConfiguration {
        &self.config
    }

    /// Returns the device.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Returns the queue.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Reconfigures the surface with new dimensions.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);

        // Recreate depth texture
        let (depth_texture, depth_view) = Self::create_depth_texture(&self.device, width, height);
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
    }

    /// Creates a depth texture and view.
    pub fn create_depth_texture(
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
        (depth_texture, depth_view)
    }
}
