//! Drawing a mesh into the render target and reading the picture back.

use glam::Mat4;
use vibe_renderer::mesh::MeshData;
use wgpu::util::DeviceExt;

use super::{MeshThumbnailRenderer, ThumbnailUniforms};

impl MeshThumbnailRenderer {
    /// Renders a mesh to a thumbnail image.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue
    /// * `mesh_data` - The mesh to render
    /// * `base_color` - The base color for the material (RGBA, 0-1)
    /// * `texture_bind_group` - Optional texture bind group (with `None` the base colour is used and no texture is sampled)
    ///
    /// # Returns
    ///
    /// RGBA pixel data for the thumbnail image.
    pub fn render_mesh(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh_data: &MeshData,
        base_color: [f32; 4],
        texture_bind_group: Option<&wgpu::BindGroup>,
    ) -> Vec<u8> {
        // Filter out bad vertices and reindex
        let (filtered_mesh, min, max) = Self::filter_and_compute_bounds(mesh_data);

        log::debug!(
            "Mesh thumbnail: {} -> {} vertices, {} indices",
            mesh_data.vertices.len(),
            filtered_mesh.vertices.len(),
            filtered_mesh.indices.len()
        );

        // Use filtered mesh for rendering
        let mesh_data = &filtered_mesh;

        let center = (min + max) * 0.5;
        let extent = max - min;
        let radius = extent.length() * 0.5;

        // Compute view-projection matrix
        let view_proj = Self::compute_camera(center, radius);

        // Determine if we have a texture
        let has_texture = texture_bind_group.is_some();
        let uniform_bind_group =
            self.uniform_bind_group(device, view_proj, base_color, has_texture);

        // The binding has to be filled; without a texture the shader does not read it.
        let tex_bind_group = texture_bind_group.unwrap_or(&self.default_texture_bind_group);

        // Render to texture
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Mesh Thumbnail Encoder"),
        });
        self.draw_mesh(
            device,
            &mut encoder,
            mesh_data,
            &uniform_bind_group,
            tex_bind_group,
        );
        self.copy_to_readback(&mut encoder);

        queue.submit(std::iter::once(encoder.finish()));

        // Read back pixels
        self.read_pixels(device)
    }

    /// Creates the bind group of the uniforms of one picture.
    fn uniform_bind_group(
        &self,
        device: &wgpu::Device,
        view_proj: Mat4,
        base_color: [f32; 4],
        has_texture: bool,
    ) -> wgpu::BindGroup {
        // Create uniforms
        let uniforms = ThumbnailUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            base_color,
            light_dir: [0.5, 0.8, 0.3, 0.0], // Normalized in shader
            flags: [if has_texture { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
        };

        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mesh Thumbnail Uniforms"),
            contents: bytemuck::cast_slice(&[uniforms]),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mesh Thumbnail Uniform Bind Group"),
            layout: &self.uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        })
    }

    /// Records the render pass that draws the mesh into the render target.
    fn draw_mesh(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        mesh_data: &MeshData,
        uniform_bind_group: &wgpu::BindGroup,
        tex_bind_group: &wgpu::BindGroup,
    ) {
        // Create GPU mesh
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mesh Thumbnail Vertex Buffer"),
            contents: bytemuck::cast_slice(&mesh_data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Mesh Thumbnail Index Buffer"),
            contents: bytemuck::cast_slice(&mesh_data.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let num_indices = mesh_data.indices.len() as u32;

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Mesh Thumbnail Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.render_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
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

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, uniform_bind_group, &[]);
        render_pass.set_bind_group(1, tex_bind_group, &[]);
        render_pass.set_vertex_buffer(0, vertex_buffer.slice(..));
        render_pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.draw_indexed(0..num_indices, 0, 0..1);
    }

    /// Records the copy of the render target to the readback buffer.
    fn copy_to_readback(&self, encoder: &mut wgpu::CommandEncoder) {
        // Copy texture to readback buffer
        let bytes_per_row = Self::aligned_bytes_per_row(self.size);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.render_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.size),
                },
            },
            wgpu::Extent3d {
                width: self.size,
                height: self.size,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Reads pixels from the readback buffer.
    fn read_pixels(&self, device: &wgpu::Device) -> Vec<u8> {
        let buffer_slice = self.readback_buffer.slice(..);

        // Map the buffer
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });

        // Wait for GPU to finish
        let _ = device.poll(wgpu::PollType::wait_indefinitely());

        // Check mapping result
        if receiver.recv().is_err() {
            log::error!("Failed to map thumbnail readback buffer");
            return vec![0u8; (self.size * self.size * 4) as usize];
        }

        // Read the data
        let data = buffer_slice
            .get_mapped_range()
            .expect("buffer was mapped above");
        let bytes_per_row = Self::aligned_bytes_per_row(self.size) as usize;
        let actual_bytes_per_row = (self.size * 4) as usize;

        // Copy data, removing row padding
        let mut result = Vec::with_capacity((self.size * self.size * 4) as usize);
        for row in 0..self.size as usize {
            let start = row * bytes_per_row;
            let end = start + actual_bytes_per_row;
            result.extend_from_slice(&data[start..end]);
        }

        drop(data);
        self.readback_buffer.unmap();

        result
    }
}
