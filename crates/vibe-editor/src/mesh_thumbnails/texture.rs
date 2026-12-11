//! The texture of a model's material, made ready for the thumbnail shader.

use vibe_assets::gltf_loader::GltfTexture;

use super::MeshThumbnailRenderer;

impl MeshThumbnailRenderer {
    /// Creates a texture bind group from GLTF texture data.
    pub(super) fn create_texture_bind_group(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        gltf_texture: &GltfTexture,
    ) -> Option<wgpu::BindGroup> {
        // Decode image data
        let img = match gltf_texture.decode() {
            Ok(img) => img,
            Err(e) => {
                log::warn!("Failed to decode texture: {}", e);
                return None;
            }
        };

        let (width, height) = img.size();

        let texture = Self::upload_texture(device, queue, width, height, img.data());

        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create bind group
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mesh Thumbnail Material Texture Bind Group"),
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });

        log::debug!("Created texture bind group: {}x{}", width, height);
        Some(bind_group)
    }

    /// Creates a GPU texture and writes the RGBA pixels of a picture into it.
    fn upload_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        data: &[u8],
    ) -> wgpu::Texture {
        // Create wgpu texture
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mesh Thumbnail Material Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        // Upload texture data
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        texture
    }
}
