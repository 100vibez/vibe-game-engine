//! 3D viewport rendering.

#![allow(dead_code)]

use glam::{Mat4, Vec3};
use wgpu::{Device, Queue, TextureFormat, TextureView};

use crate::grid::GridRenderer;

/// 3D viewport for scene rendering.
pub struct Viewport3D {
    /// Viewport size.
    width: u32,
    height: u32,

    /// Render texture.
    render_texture: Option<wgpu::Texture>,
    render_view: Option<TextureView>,

    /// Depth texture.
    depth_texture: Option<wgpu::Texture>,
    depth_view: Option<TextureView>,

    /// Surface format.
    format: TextureFormat,

    /// Camera state.
    camera: OrbitCamera,

    /// Grid renderer.
    grid_renderer: GridRenderer,
}

impl Viewport3D {
    /// Creates a new 3D viewport.
    pub fn new(
        device: &Device,
        _queue: &Queue,
        format: TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let grid_renderer = GridRenderer::new(device, format);

        let mut viewport = Self {
            width,
            height,
            render_texture: None,
            render_view: None,
            depth_texture: None,
            depth_view: None,
            format,
            camera: OrbitCamera::default(),
            grid_renderer,
        };

        viewport.create_textures(device);
        viewport
    }

    /// Resizes the viewport.
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        self.width = width;
        self.height = height;
        self.create_textures(device);
    }

    /// Creates render and depth textures.
    fn create_textures(&mut self, device: &Device) {
        // Render texture
        let render_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Viewport Render Texture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let render_view = render_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Depth texture
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Viewport Depth Texture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.render_texture = Some(render_texture);
        self.render_view = Some(render_view);
        self.depth_texture = Some(depth_texture);
        self.depth_view = Some(depth_view);
    }

    /// Returns the render texture view.
    pub fn render_view(&self) -> Option<&TextureView> {
        self.render_view.as_ref()
    }

    /// Returns the depth texture view.
    pub fn depth_view(&self) -> Option<&TextureView> {
        self.depth_view.as_ref()
    }

    /// Returns the camera.
    pub fn camera(&self) -> &OrbitCamera {
        &self.camera
    }

    /// Returns a mutable reference to the camera.
    pub fn camera_mut(&mut self) -> &mut OrbitCamera {
        &mut self.camera
    }

    /// Returns the aspect ratio.
    pub fn aspect_ratio(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }

    /// Returns the viewport dimensions.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the grid renderer.
    pub fn grid_renderer(&self) -> &GridRenderer {
        &self.grid_renderer
    }

    /// Renders the 3D viewport content.
    ///
    /// This renders the grid and any scene content to the viewport's render texture.
    pub fn render(&self, encoder: &mut wgpu::CommandEncoder, queue: &Queue) {
        let render_view = match &self.render_view {
            Some(view) => view,
            None => return,
        };

        let depth_view = match &self.depth_view {
            Some(view) => view,
            None => return,
        };

        // Update camera uniform
        let view_proj = self.camera.view_projection_matrix(self.aspect_ratio());
        self.grid_renderer.update_camera(queue, view_proj);

        // Begin render pass
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Viewport 3D Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: render_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.12,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // Render grid
        self.grid_renderer.render(&mut render_pass);
    }
}

/// Orbit camera for 3D viewport.
#[derive(Debug, Clone)]
pub struct OrbitCamera {
    /// Target point to orbit around.
    pub target: Vec3,

    /// Distance from target.
    pub distance: f32,

    /// Horizontal rotation (radians).
    pub yaw: f32,

    /// Vertical rotation (radians, clamped).
    pub pitch: f32,

    /// Field of view (radians).
    pub fov: f32,

    /// Near clipping plane.
    pub near: f32,

    /// Far clipping plane.
    pub far: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            distance: 10.0,
            yaw: std::f32::consts::FRAC_PI_4,
            pitch: std::f32::consts::FRAC_PI_6,
            fov: std::f32::consts::FRAC_PI_4,
            near: 0.1,
            far: 1000.0,
        }
    }
}

impl OrbitCamera {
    /// Creates a new orbit camera.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the camera position in world space.
    pub fn position(&self) -> Vec3 {
        let x = self.distance * self.pitch.cos() * self.yaw.sin();
        let y = self.distance * self.pitch.sin();
        let z = self.distance * self.pitch.cos() * self.yaw.cos();
        self.target + Vec3::new(x, y, z)
    }

    /// Returns the view matrix.
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.position(), self.target, Vec3::Y)
    }

    /// Returns the projection matrix.
    pub fn projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov, aspect_ratio, self.near, self.far)
    }

    /// Returns the combined view-projection matrix.
    pub fn view_projection_matrix(&self, aspect_ratio: f32) -> Mat4 {
        self.projection_matrix(aspect_ratio) * self.view_matrix()
    }

    /// Orbits the camera by the given delta.
    pub fn orbit(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        self.yaw += delta_x * sensitivity;
        self.pitch += delta_y * sensitivity;

        // Clamp pitch to avoid flipping
        let limit = std::f32::consts::FRAC_PI_2 - 0.01;
        self.pitch = self.pitch.clamp(-limit, limit);
    }

    /// Pans the camera target.
    pub fn pan(&mut self, delta_x: f32, delta_y: f32, sensitivity: f32) {
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let up = Vec3::Y;

        self.target += right * delta_x * sensitivity * self.distance;
        self.target += up * delta_y * sensitivity * self.distance;
    }

    /// Zooms the camera by adjusting distance.
    pub fn zoom(&mut self, delta: f32, sensitivity: f32) {
        self.distance -= delta * sensitivity * self.distance;
        self.distance = self.distance.clamp(0.5, 500.0);
    }

    /// Focuses on a specific position.
    pub fn focus_on(&mut self, position: Vec3) {
        self.target = position;
    }

    /// Resets the camera to default position.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
