//! Drawing a mesh into the render target and reading the picture back.

use glam::{Mat4, Vec3};
use vibe_renderer::mesh::MeshData;
use wgpu::util::DeviceExt;

use super::geometry::studio_lamps;
use super::scene::Part;
use super::{MeshThumbnailRenderer, ThumbnailUniforms, BACKGROUND};

/// The buffers and the bind group of one part, made before the render pass that draws it.
struct GpuPart<'a> {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    uniforms: wgpu::BindGroup,
    texture: &'a wgpu::BindGroup,
}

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
        let part = Part {
            mesh: mesh_data.clone(),
            base_color,
            texture: texture_bind_group,
            alpha_cutoff: 0.0,
        };
        self.render_parts(device, queue, vec![part])
    }

    /// Renders the parts of a model together, framed by all of their points.
    pub(super) fn render_parts(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        parts: Vec<Part<'_>>,
    ) -> Vec<u8> {
        // Bad vertices are left out, and the picture frames the good ones.
        let filtered: Vec<Part<'_>> = parts
            .into_iter()
            .map(|part| Part {
                mesh: Self::filter_and_compute_bounds(&part.mesh).0,
                ..part
            })
            .collect();
        let points: Vec<Vec3> = filtered
            .iter()
            .filter(|part| !part.mesh.indices.is_empty())
            .flat_map(|part| &part.mesh.vertices)
            .map(|vertex| Vec3::from(vertex.position))
            .collect();
        let corners = [Vec3::splat(-0.5), Vec3::splat(0.5)];
        let view_proj = Self::camera_for_points(&points)
            .or_else(|| Self::camera_for_points(&corners))
            .unwrap_or(Mat4::IDENTITY);
        let gpu_parts: Vec<GpuPart<'_>> = filtered
            .iter()
            .filter(|part| !part.mesh.indices.is_empty())
            .map(|part| self.gpu_part(device, part, view_proj))
            .collect();

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Mesh Thumbnail Encoder"),
        });
        self.draw_parts(&mut encoder, &gpu_parts);
        self.copy_to_readback(&mut encoder);
        queue.submit(std::iter::once(encoder.finish()));
        self.read_pixels(device)
    }

    /// The buffers and bind groups of one part.
    fn gpu_part<'a>(
        &'a self,
        device: &wgpu::Device,
        part: &Part<'a>,
        view_proj: Mat4,
    ) -> GpuPart<'a> {
        let has_texture = part.texture.is_some();
        GpuPart {
            vertices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Mesh Thumbnail Vertex Buffer"),
                contents: bytemuck::cast_slice(&part.mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Mesh Thumbnail Index Buffer"),
                contents: bytemuck::cast_slice(&part.mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: part.mesh.indices.len() as u32,
            uniforms: self.uniform_bind_group(device, view_proj, part, has_texture),
            // The binding has to be filled; without a texture the shader does not read it.
            texture: part.texture.unwrap_or(&self.default_texture_bind_group),
        }
    }

    /// Creates the bind group of the uniforms of one part.
    fn uniform_bind_group(
        &self,
        device: &wgpu::Device,
        view_proj: Mat4,
        part: &Part<'_>,
        has_texture: bool,
    ) -> wgpu::BindGroup {
        let [key, fill, rim] = studio_lamps();
        let uniforms = ThumbnailUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            base_color: part.base_color,
            key,
            fill,
            rim,
            flags: [
                f32::from(u8::from(has_texture)),
                part.alpha_cutoff,
                0.0,
                0.0,
            ],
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

    /// Records the render pass that draws the parts into the render target.
    fn draw_parts(&self, encoder: &mut wgpu::CommandEncoder, parts: &[GpuPart<'_>]) {
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Mesh Thumbnail Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.samples_view,
                resolve_target: Some(&self.render_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(BACKGROUND),
                    store: wgpu::StoreOp::Discard,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        render_pass.set_pipeline(&self.pipeline);
        for part in parts {
            render_pass.set_bind_group(0, &part.uniforms, &[]);
            render_pass.set_bind_group(1, part.texture, &[]);
            render_pass.set_vertex_buffer(0, part.vertices.slice(..));
            render_pass.set_index_buffer(part.indices.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.draw_indexed(0..part.count, 0, 0..1);
        }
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
