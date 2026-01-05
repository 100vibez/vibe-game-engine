//! HDR render target for post-processing.
//!
//! This module provides an HDR render target that enables high dynamic range
//! rendering before tone mapping to the final LDR output.
//!
//! # Overview
//!
//! The HDR pipeline works as follows:
//! 1. Render scene geometry to the HDR render target (`Rgba16Float` format)
//! 2. Apply tone mapping to convert HDR to LDR
//! 3. Output to the swapchain for display
//!
//! # Example
//!
//! ```ignore
//! use vibe_renderer::HdrRenderTarget;
//!
//! // Create HDR render target matching window size
//! let hdr_target = HdrRenderTarget::new(&device, 1920, 1080);
//!
//! // When window resizes
//! hdr_target.resize(&device, new_width, new_height);
//! ```

use wgpu::{Device, Texture, TextureFormat, TextureView};

/// HDR texture format used for the render target.
///
/// `Rgba16Float` provides sufficient precision for HDR values while being
/// widely supported across platforms. Each channel has 16-bit floating point
/// precision, allowing values beyond the 0.0-1.0 range for HDR effects.
pub const HDR_TEXTURE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Default depth texture format for HDR rendering.
pub const HDR_DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Normal buffer texture format for screen-space effects (SSR, SSAO).
/// `Rgba16Float` stores world-space normals encoded to [0,1] range with high precision.
pub const HDR_NORMAL_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// An HDR render target for high dynamic range rendering.
///
/// This render target uses `Rgba16Float` format to store HDR color values
/// before tone mapping. It maintains its own depth buffer and can be
/// resized to match the window dimensions.
///
/// # Memory Layout
///
/// The texture uses `Rgba16Float` format:
/// - 16 bits per channel (R, G, B, A)
/// - 64 bits (8 bytes) per pixel total
/// - HDR values can exceed 1.0
///
/// # Example
///
/// ```ignore
/// use vibe_renderer::HdrRenderTarget;
///
/// // Create target
/// let mut hdr_target = HdrRenderTarget::new(&device, 1920, 1080);
///
/// // Use in render pass
/// let color_attachment = wgpu::RenderPassColorAttachment {
///     view: &hdr_target.view,
///     resolve_target: None,
///     ops: wgpu::Operations {
///         load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
///         store: wgpu::StoreOp::Store,
///     },
/// };
/// ```
pub struct HdrRenderTarget {
    /// The HDR texture (`Rgba16Float` format).
    pub texture: Texture,
    /// View into the HDR texture for rendering.
    pub view: TextureView,
    /// The depth texture for depth testing.
    pub depth_texture: Texture,
    /// View into the depth texture.
    pub depth_view: TextureView,
    /// The normal buffer texture for screen-space effects.
    /// Stores world-space normals encoded to [0,1] range.
    pub normal_texture: Texture,
    /// View into the normal texture.
    pub normal_view: TextureView,
    /// Current size of the render target (width, height).
    pub size: (u32, u32),
}

impl HdrRenderTarget {
    /// Creates a new HDR render target with the specified dimensions.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `width` - Width of the render target in pixels
    /// * `height` - Height of the render target in pixels
    ///
    /// # Returns
    ///
    /// A new `HdrRenderTarget` ready for rendering.
    ///
    /// # Panics
    ///
    /// Panics if width or height is 0.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let hdr_target = HdrRenderTarget::new(&device, 1920, 1080);
    /// assert_eq!(hdr_target.size, (1920, 1080));
    /// ```
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        assert!(
            width > 0 && height > 0,
            "Render target dimensions must be non-zero"
        );

        let (texture, view) = Self::create_hdr_texture(device, width, height);
        let (depth_texture, depth_view) = Self::create_depth_texture(device, width, height);
        let (normal_texture, normal_view) = Self::create_normal_texture(device, width, height);

        Self {
            texture,
            view,
            depth_texture,
            depth_view,
            normal_texture,
            normal_view,
            size: (width, height),
        }
    }

    /// Resizes the HDR render target to new dimensions.
    ///
    /// This recreates both the color and depth textures. Call this method
    /// when the window is resized.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `width` - New width in pixels
    /// * `height` - New height in pixels
    ///
    /// # Example
    ///
    /// ```ignore
    /// // On window resize event
    /// hdr_target.resize(&device, new_width, new_height);
    /// ```
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        if self.size == (width, height) {
            return;
        }

        let (texture, view) = Self::create_hdr_texture(device, width, height);
        let (depth_texture, depth_view) = Self::create_depth_texture(device, width, height);
        let (normal_texture, normal_view) = Self::create_normal_texture(device, width, height);

        self.texture = texture;
        self.view = view;
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
        self.normal_texture = normal_texture;
        self.normal_view = normal_view;
        self.size = (width, height);
    }

    /// Returns the width of the render target.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.size.0
    }

    /// Returns the height of the render target.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.size.1
    }

    /// Returns the texture format of the HDR target.
    #[must_use]
    pub fn format(&self) -> TextureFormat {
        HDR_TEXTURE_FORMAT
    }

    /// Returns the depth texture format.
    #[must_use]
    pub fn depth_format(&self) -> TextureFormat {
        HDR_DEPTH_FORMAT
    }

    /// Returns the normal buffer texture format.
    #[must_use]
    pub fn normal_format(&self) -> TextureFormat {
        HDR_NORMAL_FORMAT
    }

    /// Creates the HDR color texture and view.
    fn create_hdr_texture(device: &Device, width: u32, height: u32) -> (Texture, TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HDR Render Target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("HDR Render Target View"),
            format: Some(HDR_TEXTURE_FORMAT),
            dimension: Some(wgpu::TextureViewDimension::D2),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
            usage: None,
        });

        (texture, view)
    }

    /// Creates the depth texture and view.
    fn create_depth_texture(device: &Device, width: u32, height: u32) -> (Texture, TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HDR Depth Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("HDR Depth Texture View"),
            format: Some(HDR_DEPTH_FORMAT),
            dimension: Some(wgpu::TextureViewDimension::D2),
            aspect: wgpu::TextureAspect::DepthOnly,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
            usage: None,
        });

        (texture, view)
    }

    /// Creates the normal buffer texture and view.
    /// Stores world-space normals (xyz) and roughness (w) for screen-space effects.
    fn create_normal_texture(device: &Device, width: u32, height: u32) -> (Texture, TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Normal Buffer Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_NORMAL_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Normal Buffer Texture View"),
            format: Some(HDR_NORMAL_FORMAT),
            dimension: Some(wgpu::TextureViewDimension::D2),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
            usage: None,
        });

        (texture, view)
    }

    /// Creates a color attachment for the HDR render pass.
    ///
    /// This is a convenience method for creating the color attachment
    /// configuration for a render pass.
    ///
    /// # Arguments
    ///
    /// * `clear_color` - Optional clear color. If None, the attachment loads existing data.
    ///
    /// # Returns
    ///
    /// A `RenderPassColorAttachment` configured for HDR rendering.
    #[must_use]
    pub fn color_attachment(
        &self,
        clear_color: Option<wgpu::Color>,
    ) -> wgpu::RenderPassColorAttachment<'_> {
        wgpu::RenderPassColorAttachment {
            view: &self.view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: match clear_color {
                    Some(color) => wgpu::LoadOp::Clear(color),
                    None => wgpu::LoadOp::Load,
                },
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        }
    }

    /// Creates a depth stencil attachment for the HDR render pass.
    ///
    /// # Arguments
    ///
    /// * `clear` - Whether to clear the depth buffer (typically true for first pass)
    ///
    /// # Returns
    ///
    /// A `RenderPassDepthStencilAttachment` configured for depth testing.
    #[must_use]
    pub fn depth_attachment(&self, clear: bool) -> wgpu::RenderPassDepthStencilAttachment<'_> {
        wgpu::RenderPassDepthStencilAttachment {
            view: &self.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: if clear {
                    wgpu::LoadOp::Clear(1.0)
                } else {
                    wgpu::LoadOp::Load
                },
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }
    }

    /// Creates a normal buffer attachment for the render pass.
    ///
    /// This is used as the second color attachment (MRT) for outputting
    /// world-space normals for screen-space effects like SSR and SSAO.
    ///
    /// # Arguments
    ///
    /// * `clear` - Whether to clear the normal buffer (typically true for first pass)
    ///
    /// # Returns
    ///
    /// A `RenderPassColorAttachment` for the normal buffer.
    #[must_use]
    pub fn normal_attachment(&self, clear: bool) -> wgpu::RenderPassColorAttachment<'_> {
        wgpu::RenderPassColorAttachment {
            view: &self.normal_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if clear {
                    // Clear to neutral normal (0.5, 0.5, 1.0) = up in encoded space
                    // and roughness 1.0 (fully rough = no SSR)
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.5,
                        g: 0.5,
                        b: 1.0,
                        a: 1.0,
                    })
                } else {
                    wgpu::LoadOp::Load
                },
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hdr_texture_format() {
        assert_eq!(HDR_TEXTURE_FORMAT, TextureFormat::Rgba16Float);
    }

    #[test]
    fn test_hdr_depth_format() {
        assert_eq!(HDR_DEPTH_FORMAT, TextureFormat::Depth32Float);
    }
}
