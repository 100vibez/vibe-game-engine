//! 3D mesh thumbnail renderer.
//!
//! Renders GLTF/GLB meshes to thumbnail images for display in the Asset Browser: the model
//! in the colours of its material, lit by a studio light of three lamps, on a mid-grey
//! background, with smoothed edges (REQ-EDITOR-222).

use std::path::Path;

use vibe_assets::gltf_loader::{GltfLoader, GltfScene};

mod draw;
mod geometry;
mod scene;
mod setup;
mod texture;

/// Size of mesh thumbnails in pixels.
pub const MESH_THUMBNAIL_SIZE: u32 = 256;

/// The background, a neutral mid-grey: linear 0.12, 38% in sRGB.
const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.12,
    g: 0.12,
    b: 0.12,
    a: 1.0,
};

/// Mesh thumbnail renderer.
///
/// Renders 3D meshes to small thumbnail images using a simplified shader.
/// The renderer maintains its own render target and pipeline.
pub struct MeshThumbnailRenderer {
    /// Render pipeline for mesh thumbnails.
    pipeline: wgpu::RenderPipeline,
    /// Bind group layout for camera/material uniforms.
    uniform_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group layout for texture/sampler.
    texture_bind_group_layout: wgpu::BindGroupLayout,
    /// Bind group that fills the texture binding of a mesh without a texture; never sampled.
    default_texture_bind_group: wgpu::BindGroup,
    /// Texture sampler.
    sampler: wgpu::Sampler,
    /// The picture: the samples of the drawing, resolved into one value per pixel.
    render_texture: wgpu::Texture,
    /// The multisampled target that the model is drawn into.
    samples_view: wgpu::TextureView,
    /// View into the picture.
    render_view: wgpu::TextureView,
    /// View into the multisampled depth texture.
    depth_view: wgpu::TextureView,
    /// Buffer for reading back pixels.
    readback_buffer: wgpu::Buffer,
    /// Thumbnail size.
    size: u32,
}

/// Uniform data for thumbnail rendering.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct ThumbnailUniforms {
    /// View-projection matrix.
    view_proj: [[f32; 4]; 4],
    /// Base color (RGBA).
    base_color: [f32; 4],
    /// The key light: the direction towards it, and its strength.
    key: [f32; 4],
    /// The fill light, at the other side of the camera.
    fill: [f32; 4],
    /// The light from behind that draws the outline.
    rim: [f32; 4],
    /// Flags: x = `has_texture` (0.0 or 1.0), y = the alpha below which the surface has a
    /// hole (0.0 for none), z/w = unused.
    flags: [f32; 4],
}

impl MeshThumbnailRenderer {
    /// Creates a new mesh thumbnail renderer.
    pub fn new(device: &wgpu::Device) -> Self {
        let size = MESH_THUMBNAIL_SIZE;

        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mesh Thumbnail Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/mesh_thumbnail.wgsl").into()),
        });

        let uniform_bind_group_layout = setup::uniform_bind_group_layout(device);
        let texture_bind_group_layout = setup::texture_bind_group_layout(device);
        let sampler = setup::sampler(device);
        let default_texture_bind_group =
            setup::default_texture_bind_group(device, &texture_bind_group_layout, &sampler);
        let pipeline = setup::pipeline(
            device,
            &shader,
            &uniform_bind_group_layout,
            &texture_bind_group_layout,
        );

        let setup::Targets {
            picture: render_texture,
            picture_view: render_view,
            samples: samples_view,
            depth: depth_view,
        } = setup::Targets::new(device, size);
        let readback_buffer = setup::readback_buffer(device, size);

        Self {
            pipeline,
            uniform_bind_group_layout,
            texture_bind_group_layout,
            default_texture_bind_group,
            sampler,
            render_texture,
            samples_view,
            render_view,
            depth_view,
            readback_buffer,
            size,
        }
    }

    /// Calculates the aligned bytes per row for texture readback.
    fn aligned_bytes_per_row(width: u32) -> u32 {
        let bytes_per_pixel = 4; // RGBA8
        let unpadded = width * bytes_per_pixel;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        (unpadded + align - 1) / align * align
    }

    /// Loads a GLTF file and renders it to a thumbnail.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue
    /// * `path` - Path to the GLTF/GLB file
    ///
    /// # Returns
    ///
    /// RGBA pixel data for the thumbnail, or None if loading failed.
    pub fn render_gltf(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        path: &Path,
    ) -> Option<Vec<u8>> {
        // Load GLTF file
        let scene = match GltfLoader::load_from_file(path) {
            Ok(scene) => scene,
            Err(e) => {
                log::warn!(
                    "Failed to load GLTF for thumbnail: {}: {}",
                    path.display(),
                    e
                );
                return None;
            }
        };

        self.render_scene(device, queue, &scene)
    }

    /// Renders a model that was already read to a thumbnail: the first primitive of its
    /// first mesh.
    ///
    /// # Returns
    ///
    /// RGBA pixel data for the thumbnail, or None if the model has no mesh.
    /// Draws every part of `scene` (see `scene_parts`). None when it has no part.
    pub fn render_scene(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &GltfScene,
    ) -> Option<Vec<u8>> {
        let textures = self.scene_textures(device, queue, scene);
        let parts = Self::scene_parts(scene, &textures);
        if parts.is_empty() {
            return None;
        }
        Some(self.render_parts(device, queue, parts))
    }
}

#[cfg(test)]
mod tests;
