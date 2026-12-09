//! The pictures that a frame is drawn into.

use vibe_renderer::work::CountedDevice;
use vibe_renderer::{HdrRenderTarget, RenderPipelineConfig};

/// Depth and light at the size that is drawn, and light at the size of the display.
pub(super) struct Targets {
    pub depth_texture: wgpu::Texture,
    pub depth_view: wgpu::TextureView,
    pub hdr: HdrRenderTarget,
    /// Only when the render size is not the size of the display; otherwise `hdr` is used.
    pub display_hdr: Option<HdrRenderTarget>,
}

impl Targets {
    /// For a display of the given size.
    pub fn new(
        device: &wgpu::Device,
        config: &RenderPipelineConfig,
        width: u32,
        height: u32,
    ) -> Self {
        let (render_width, render_height) = scaled_dimensions(width, height, config.output.scale);
        let (depth_texture, depth_view) = create_depth_texture(
            device,
            render_width,
            render_height,
            config.output.depth_format,
        );
        let scales = (render_width, render_height) != (width, height);
        Self {
            depth_texture,
            depth_view,
            hdr: HdrRenderTarget::new(device, render_width, render_height),
            display_hdr: scales.then(|| HdrRenderTarget::new(device, width, height)),
        }
    }
}

/// The size that is drawn for a display of a size.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub(super) fn scaled_dimensions(surface_width: u32, surface_height: u32, scale: f32) -> (u32, u32) {
    let clamped = scale.max(0.0);
    (
        ((surface_width as f32) * clamped).round().max(1.0) as u32,
        ((surface_height as f32) * clamped).round().max(1.0) as u32,
    )
}

/// Creates a depth texture and view for the given dimensions.
fn create_depth_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Render Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}
