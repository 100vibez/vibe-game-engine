//! 3D mesh thumbnail renderer.
//!
//! Renders GLTF/GLB meshes to thumbnail images for display in the Asset Browser.
//! Uses a simple directional + ambient lighting shader for fast rendering.

use std::path::Path;

use glam::{Mat4, Vec3};
use vibe_assets::gltf_loader::{GltfLoader, GltfPrimitive, GltfScene, GltfTexture};
use vibe_renderer::mesh::MeshData;
use vibe_renderer::vertex::Vertex;
use wgpu::util::DeviceExt;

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
    /// Default white texture bind group (for untextured meshes).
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
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/mesh_thumbnail.wgsl").into()),
        });

        // Create uniform bind group layout (group 0)
        let uniform_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Mesh Thumbnail Uniform Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // Create texture bind group layout (group 1)
        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Mesh Thumbnail Texture Bind Group Layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        // Create sampler
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Mesh Thumbnail Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create default white 1x1 texture
        let default_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mesh Thumbnail Default Texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let default_texture_view =
            default_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create default texture bind group
        let default_texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mesh Thumbnail Default Texture Bind Group"),
            layout: &texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&default_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // Create pipeline layout with both bind group layouts
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Mesh Thumbnail Pipeline Layout"),
            bind_group_layouts: &[
                Some(&uniform_bind_group_layout),
                Some(&texture_bind_group_layout),
            ],
            immediate_size: 0,
        });

        // Create render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Mesh Thumbnail Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(Vertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        // Create render target texture
        let render_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mesh Thumbnail Render Target"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });

        let render_view = render_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create depth texture
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Mesh Thumbnail Depth"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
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

        // Create readback buffer
        // Buffer size needs to account for row alignment (256 bytes)
        let bytes_per_row = Self::aligned_bytes_per_row(size);
        let buffer_size = (bytes_per_row * size) as u64;

        let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh Thumbnail Readback Buffer"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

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

    /// Renders a mesh to a thumbnail image.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue
    /// * `mesh_data` - The mesh to render
    /// * `base_color` - The base color for the material (RGBA, 0-1)
    /// * `texture_bind_group` - Optional texture bind group (uses default white if None)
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

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Mesh Thumbnail Uniform Bind Group"),
            layout: &self.uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        // Use provided texture or default
        let tex_bind_group = texture_bind_group.unwrap_or(&self.default_texture_bind_group);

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

        // Render to texture
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Mesh Thumbnail Encoder"),
        });

        {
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
            render_pass.set_bind_group(0, &uniform_bind_group, &[]);
            render_pass.set_bind_group(1, tex_bind_group, &[]);
            render_pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            render_pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.draw_indexed(0..num_indices, 0, 0..1);
        }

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

        queue.submit(std::iter::once(encoder.finish()));

        // Read back pixels
        self.read_pixels(device)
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

    /// Filters bad vertices from a mesh, reindexes, and computes bounds.
    ///
    /// Returns a new mesh with only valid vertices and updated indices,
    /// along with the bounding box (min, max).
    fn filter_and_compute_bounds(mesh_data: &MeshData) -> (MeshData, Vec3, Vec3) {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);

        // Maximum reasonable coordinate value (most models are within -100 to +100)
        const MAX_COORD: f32 = 100.0;

        // First pass: identify valid vertices and create mapping
        let mut old_to_new: Vec<Option<u32>> = vec![None; mesh_data.vertices.len()];
        let mut new_vertices = Vec::new();
        let mut bad_vertex_count = 0;

        for (i, vertex) in mesh_data.vertices.iter().enumerate() {
            let pos = vertex.position;

            // Check for invalid values (NaN, Inf, or unreasonably large)
            let is_bad = !pos[0].is_finite()
                || !pos[1].is_finite()
                || !pos[2].is_finite()
                || pos[0].abs() > MAX_COORD
                || pos[1].abs() > MAX_COORD
                || pos[2].abs() > MAX_COORD;

            if is_bad {
                bad_vertex_count += 1;
                continue;
            }

            // Valid vertex - add to new list
            old_to_new[i] = Some(new_vertices.len() as u32);
            new_vertices.push(*vertex);

            let pos_vec = Vec3::from(pos);
            min = min.min(pos_vec);
            max = max.max(pos_vec);
        }

        if bad_vertex_count > 0 {
            log::debug!(
                "Filtered {} bad vertices out of {}",
                bad_vertex_count,
                mesh_data.vertices.len()
            );
        }

        // Second pass: remap indices, skipping triangles that reference bad vertices
        let mut new_indices = Vec::new();
        let mut skipped_triangles = 0;

        for chunk in mesh_data.indices.chunks(3) {
            if chunk.len() < 3 {
                break;
            }

            let i0 = chunk[0] as usize;
            let i1 = chunk[1] as usize;
            let i2 = chunk[2] as usize;

            // Check if all three vertices are valid
            let new_i0 = old_to_new.get(i0).and_then(|&v| v);
            let new_i1 = old_to_new.get(i1).and_then(|&v| v);
            let new_i2 = old_to_new.get(i2).and_then(|&v| v);

            match (new_i0, new_i1, new_i2) {
                (Some(a), Some(b), Some(c)) => {
                    new_indices.push(a);
                    new_indices.push(b);
                    new_indices.push(c);
                }
                _ => {
                    skipped_triangles += 1;
                }
            }
        }

        if skipped_triangles > 0 {
            log::debug!(
                "Skipped {} triangles referencing bad vertices",
                skipped_triangles
            );
        }

        // Handle empty mesh or all-bad vertices
        if min.x > max.x {
            log::debug!("All vertices were bad, using default bounds");
            min = Vec3::splat(-0.5);
            max = Vec3::splat(0.5);
        }

        let filtered_mesh = MeshData {
            vertices: new_vertices,
            indices: new_indices,
        };

        (filtered_mesh, min, max)
    }

    /// Computes the camera view-projection matrix for thumbnail rendering.
    fn compute_camera(center: Vec3, radius: f32) -> Mat4 {
        // Ensure minimum radius
        let radius = radius.max(0.1);

        // A glTF file is Y-up, with the front of the model towards +Z: the model is seen
        // from the front right, a little from above.
        let distance = radius * 2.5;
        let camera_dir = Vec3::new(0.7, 0.5, 0.7).normalize();
        let eye = center + camera_dir * distance;
        let view = Mat4::look_at_rh(eye, center, Vec3::Y);

        // Orthographic projection for clean look
        let proj = Mat4::orthographic_rh(
            -radius * 1.2,
            radius * 1.2,
            -radius * 1.2,
            radius * 1.2,
            0.01,
            distance * 3.0,
        );

        proj * view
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

    /// Creates a texture bind group from GLTF texture data.
    fn create_texture_bind_group(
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
        });

        // Upload texture data
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            img.data(),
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

    /// Converts a GLTF primitive to `MeshData`.
    fn primitive_to_mesh_data(primitive: &GltfPrimitive) -> MeshData {
        let num_vertices = primitive.positions.len();

        log::debug!(
            "Converting primitive: {} positions, {} normals, {} uvs, {} indices",
            num_vertices,
            primitive.normals.as_ref().map_or(0, Vec::len),
            primitive.uvs.as_ref().map_or(0, Vec::len),
            primitive.indices.as_ref().map_or(0, Vec::len)
        );

        let vertices: Vec<Vertex> = (0..num_vertices)
            .map(|i| {
                let position = primitive.positions[i];
                let normal = primitive.normals.as_ref().map_or([0.0, 1.0, 0.0], |n| n[i]);
                let uv = primitive.uvs.as_ref().map_or([0.0, 0.0], |u| u[i]);

                Vertex {
                    position,
                    normal,
                    uv,
                    tangent: [1.0, 0.0, 0.0, 1.0], // Default tangent
                }
            })
            .collect();

        let indices = primitive.indices.clone().unwrap_or_else(|| {
            // Generate indices if not present
            (0..num_vertices as u32).collect()
        });

        MeshData { vertices, indices }
    }

    /// Gets the material color and texture index for a primitive.
    fn get_material_color_and_texture(
        scene: &GltfScene,
        material_index: Option<usize>,
    ) -> ([f32; 4], Option<usize>) {
        if let Some(idx) = material_index {
            if let Some(material) = scene.materials.get(idx) {
                return (material.base_color, material.base_color_texture_index);
            }
        }
        // Default white color (so texture shows through properly), no texture
        ([1.0, 1.0, 1.0, 1.0], None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aligned_bytes_per_row() {
        // 128 pixels * 4 bytes = 512, which is already aligned
        assert_eq!(MeshThumbnailRenderer::aligned_bytes_per_row(128), 512);

        // 100 pixels * 4 bytes = 400, needs padding to 512
        assert_eq!(MeshThumbnailRenderer::aligned_bytes_per_row(100), 512);

        // 64 pixels * 4 bytes = 256, which is aligned
        assert_eq!(MeshThumbnailRenderer::aligned_bytes_per_row(64), 256);
    }

    /// Creates a simple triangle mesh for testing.
    fn create_test_triangle() -> MeshData {
        let vertices = vec![
            Vertex {
                position: [0.0, 0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.5, 1.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
            },
            Vertex {
                position: [-0.5, -0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
            },
            Vertex {
                position: [0.5, -0.5, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
            },
        ];
        let indices = vec![0, 1, 2];
        MeshData { vertices, indices }
    }

    /// Creates a unit cube mesh for testing.
    fn create_test_cube() -> MeshData {
        MeshData::cube()
    }

    #[test]
    fn test_compute_bounds_triangle() {
        let mesh = create_test_triangle();

        // Manually compute expected bounds
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for v in &mesh.vertices {
            let pos = Vec3::from(v.position);
            min = min.min(pos);
            max = max.max(pos);
        }

        assert_eq!(min, Vec3::new(-0.5, -0.5, 0.0));
        assert_eq!(max, Vec3::new(0.5, 0.5, 0.0));
    }

    #[test]
    fn test_compute_bounds_cube() {
        let mesh = create_test_cube();

        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for v in &mesh.vertices {
            let pos = Vec3::from(v.position);
            min = min.min(pos);
            max = max.max(pos);
        }

        // Cube should be centered at origin with size 1
        assert_eq!(min, Vec3::splat(-0.5));
        assert_eq!(max, Vec3::splat(0.5));
    }

    #[test]
    fn test_compute_camera_matrix() {
        let center = Vec3::ZERO;
        let radius = 1.0;

        // Isometric-ish view
        let distance = radius * 2.5;
        let eye = center + Vec3::new(distance * 0.7, distance * 0.5, distance * 0.7);

        let view = Mat4::look_at_rh(eye, center, Vec3::Y);
        let proj = Mat4::orthographic_rh(
            -radius * 1.2,
            radius * 1.2,
            -radius * 1.2,
            radius * 1.2,
            0.1,
            distance * 3.0,
        );

        let view_proj = proj * view;

        // Transform center point - should be near (0, 0, z) in clip space
        let clip_center = view_proj.project_point3(center);
        assert!(
            clip_center.x.abs() < 0.1,
            "Center X should be near 0, got {}",
            clip_center.x
        );
        assert!(
            clip_center.y.abs() < 0.1,
            "Center Y should be near 0, got {}",
            clip_center.y
        );
    }
}
