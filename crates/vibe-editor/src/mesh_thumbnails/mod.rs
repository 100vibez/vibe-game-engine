//! 3D mesh thumbnail renderer.
//!
//! Renders GLTF/GLB meshes to thumbnail images for display in the Asset Browser.
//! Uses a simple directional + ambient lighting shader for fast rendering.

use std::path::Path;

use vibe_assets::gltf_loader::{GltfLoader, GltfScene};

mod draw;
mod geometry;
mod setup;
mod texture;

/// Size of mesh thumbnails in pixels.
pub const MESH_THUMBNAIL_SIZE: u32 = 128;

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
    /// Render target texture (RGBA8).
    render_texture: wgpu::Texture,
    /// View into render target.
    render_view: wgpu::TextureView,
    /// Depth texture.
    #[allow(dead_code)]
    depth_texture: wgpu::Texture,
    /// View into depth texture.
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
    /// Light direction (normalized).
    light_dir: [f32; 4],
    /// Flags: x = `has_texture` (0.0 or 1.0), y/z/w = unused.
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

        // Create render target texture
        let render_texture = setup::target_texture(
            device,
            "Mesh Thumbnail Render Target",
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let render_view = render_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create depth texture
        let depth_texture = setup::target_texture(
            device,
            "Mesh Thumbnail Depth",
            size,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create readback buffer
        let readback_buffer = setup::readback_buffer(device, size);

        Self {
            pipeline,
            uniform_bind_group_layout,
            texture_bind_group_layout,
            default_texture_bind_group,
            sampler,
            render_texture,
            render_view,
            depth_texture,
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
    pub fn render_scene(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &GltfScene,
    ) -> Option<Vec<u8>> {
        // Get the first mesh and primitive
        let mesh = scene.meshes.first()?;
        let primitive = mesh.primitives.first()?;

        // Convert to MeshData
        let mesh_data = Self::primitive_to_mesh_data(primitive);

        // Get material color and texture
        let (base_color, texture_index) =
            Self::get_material_color_and_texture(scene, primitive.material_index);

        // Try to load texture if available
        let texture_bind_group = texture_index.and_then(|idx| {
            scene
                .textures
                .get(idx)
                .and_then(|tex| self.create_texture_bind_group(device, queue, tex))
        });

        // Render the mesh
        Some(self.render_mesh(
            device,
            queue,
            &mesh_data,
            base_color,
            texture_bind_group.as_ref(),
        ))
    }
}

#[cfg(test)]
mod tests;
