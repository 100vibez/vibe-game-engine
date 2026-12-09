//! Hierarchical-Z (HiZ) pyramid generation.
//!
//! The HiZ pyramid stores minimum depth values at multiple resolutions,
//! enabling efficient hierarchical depth queries for ray marching and culling.

use bytemuck::{Pod, Zeroable};
use std::sync::{Arc, Mutex};
use wgpu::{
    BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device, Queue, RenderPipeline, Sampler,
    Texture, TextureView,
};

use crate::{shader, work::prelude::*};

use super::{HIZ_FORMAT, HIZ_WORKGROUP_SIZE};

/// Embedded HiZ reduction shader source (mip 1+).
pub const HIZ_REDUCE_SHADER: &str = include_str!("../shaders/hiz_generate.wgsl");
/// Embedded HiZ depth copy shader source (mip 0).
pub const HIZ_COPY_SHADER: &str = include_str!("../shaders/hiz_copy_depth.wgsl");

/// Parameters for HiZ mip generation.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HizParams {
    /// Source mip level to read from.
    pub src_mip_level: u32,
    /// Destination mip dimensions.
    pub dst_width: u32,
    pub dst_height: u32,
    /// Padding for 16-byte alignment.
    pub _padding: u32,
}

/// Hierarchical-Z pyramid texture with multiple mip levels.
///
/// Each mip level contains the minimum depth of a 2x2 region from the previous level.
/// This enables efficient screen-space ray marching by allowing large step sizes
/// when far from geometry, and small steps when close.
pub struct HizPyramid {
    /// The HiZ texture with full mip chain.
    pub texture: Texture,
    /// View of the entire texture (all mips).
    pub full_view: TextureView,
    /// Views for each individual mip level (for writing).
    pub mip_views: Vec<TextureView>,
    /// Number of mip levels.
    pub mip_count: u32,
    /// Base width of mip 0.
    pub width: u32,
    /// Base height of mip 0.
    pub height: u32,
    /// Point sampler for HiZ queries (no filtering).
    pub sampler: Sampler,
}

impl HizPyramid {
    /// Creates a new HiZ pyramid texture.
    ///
    /// # Arguments
    /// * `device` - The wgpu device
    /// * `width` - Width of the full-resolution depth buffer
    /// * `height` - Height of the full-resolution depth buffer
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let mip_count = Self::mip_count_for_size(width, height);

        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("HiZ Pyramid"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HIZ_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });

        let full_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("HiZ Pyramid Full View"),
            ..Default::default()
        });

        let mip_views = (0..mip_count)
            .map(|level| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some(&format!("HiZ Mip {level}")),
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("HiZ Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            texture,
            full_view,
            mip_views,
            mip_count,
            width,
            height,
            sampler,
        }
    }

    /// Resizes the HiZ pyramid for a new resolution.
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        if self.width == width && self.height == height {
            return;
        }
        *self = Self::new(device, width, height);
    }

    /// Returns the dimensions of a specific mip level.
    pub fn mip_dimensions(&self, level: u32) -> (u32, u32) {
        let w = (self.width >> level).max(1);
        let h = (self.height >> level).max(1);
        (w, h)
    }

    /// Calculates the number of mip levels needed for the given dimensions.
    #[must_use]
    pub fn mip_count_for_size(width: u32, height: u32) -> u32 {
        let max_dim = width.max(height);
        (max_dim as f32).log2().floor() as u32 + 1
    }
}

/// Pipeline for generating HiZ pyramid mip levels.
pub struct HizPyramidPipeline {
    /// Render pipeline for depth -> mip 0 conversion.
    pub copy_pipeline: RenderPipeline,
    /// Bind group layout for depth copy pass.
    pub copy_layout: BindGroupLayout,
    /// Compute pipeline for mip reduction (mip 1+).
    pub reduce_pipeline: ComputePipeline,
    /// Bind group layout for source float texture (read).
    pub src_layout: BindGroupLayout,
    /// Bind group layout for destination mip (write).
    pub dst_layout: BindGroupLayout,
    /// Bind group layout for parameters uniform.
    pub params_layout: BindGroupLayout,
    /// Uniform buffers for parameters (one per mip).
    pub params_buffers: Vec<Buffer>,
    /// Maximum supported mip levels for parameter buffers.
    pub max_mip_levels: u32,
    /// Scratch texture for mip reduction to avoid read/write hazards.
    scratch: Mutex<Option<ScratchTexture>>,
}

impl HizPyramidPipeline {
    /// Maximum mip levels supported for parameter buffers.
    const MAX_MIP_LEVELS: u32 = 16;

    /// Creates a new HiZ generation pipeline.
    pub fn new(device: &Device) -> Self {
        let copy_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HiZ Copy Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let src_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HiZ Source Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });

        let dst_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HiZ Destination Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: HIZ_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            }],
        });

        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HiZ Params Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let reduce_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("HiZ Reduce Pipeline Layout"),
                bind_group_layouts: &[Some(&src_layout), Some(&dst_layout), Some(&params_layout)],
                immediate_size: 0,
            });

        let copy_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HiZ Copy Pipeline Layout"),
            bind_group_layouts: &[Some(&copy_layout)],
            immediate_size: 0,
        });

        let copy_shader =
            shader::create_shader_module(device, HIZ_COPY_SHADER, "HiZ Copy Depth Shader");
        let reduce_shader =
            shader::create_shader_module(device, HIZ_REDUCE_SHADER, "HiZ Generate Shader");

        let copy_pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HiZ Copy Pipeline"),
            layout: Some(&copy_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &copy_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &copy_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HIZ_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let reduce_pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("HiZ Compute Pipeline"),
            layout: Some(&reduce_pipeline_layout),
            module: &reduce_shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        let params_buffers: Vec<Buffer> = (0..Self::MAX_MIP_LEVELS)
            .map(|level| {
                device.make_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("HiZ Params Buffer {level}")),
                    size: std::mem::size_of::<HizParams>() as u64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();

        Self {
            copy_pipeline,
            copy_layout,
            reduce_pipeline,
            src_layout,
            dst_layout,
            params_layout,
            params_buffers,
            max_mip_levels: Self::MAX_MIP_LEVELS,
            scratch: Mutex::new(None),
        }
    }

    /// Generates all mip levels of the HiZ pyramid from a depth buffer.
    ///
    /// # Arguments
    /// * `encoder` - Command encoder to record commands into
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for buffer writes
    /// * `depth_view` - View of the source depth buffer (Depth32Float or R32Float)
    /// * `hiz` - The HiZ pyramid to generate into
    pub fn generate(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        depth_view: &TextureView,
        hiz: &HizPyramid,
    ) {
        let scratch = self.ensure_scratch_texture(device, hiz.width, hiz.height, hiz.mip_count);
        let scratch_view = scratch.create_view(&wgpu::TextureViewDescriptor {
            label: Some("HiZ Scratch Full View"),
            ..Default::default()
        });
        // First pass: copy/convert depth to mip 0
        self.copy_depth_to_mip_0(encoder, device, depth_view, &hiz.mip_views[0]);

        // Subsequent passes: generate each mip level from the previous
        for level in 1..hiz.mip_count {
            let (src_w, src_h) = hiz.mip_dimensions(level - 1);
            self.copy_mip_to_scratch(
                encoder,
                &hiz.texture,
                scratch.as_ref(),
                level - 1,
                src_w,
                src_h,
            );
            self.generate_mip(
                encoder,
                device,
                queue,
                &scratch_view,
                &hiz.mip_views[level as usize],
                level - 1,
                level,
                src_w,
                src_h,
            );
        }
    }

    /// Generates all mip levels of the HiZ pyramid using a raw texture handle.
    ///
    /// This is useful for render-graph transient textures where only the texture
    /// handle is available (no `HizPyramid` struct).
    pub fn generate_from_texture(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        depth_view: &TextureView,
        hiz_texture: &Texture,
        width: u32,
        height: u32,
    ) {
        let mip_count = HizPyramid::mip_count_for_size(width, height);
        let scratch = self.ensure_scratch_texture(device, width, height, mip_count);
        let scratch_view = scratch.create_view(&wgpu::TextureViewDescriptor {
            label: Some("HiZ Scratch Full View"),
            ..Default::default()
        });
        let mip_views: Vec<TextureView> = (0..mip_count)
            .map(|level| {
                hiz_texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some(&format!("HiZ Mip {level}")),
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();

        self.copy_depth_to_mip_0(encoder, device, depth_view, &mip_views[0]);
        for level in 1..mip_views.len() {
            let (src_w, src_h) = mip_dimensions_for_size(width, height, (level - 1) as u32);
            self.copy_mip_to_scratch(
                encoder,
                hiz_texture,
                scratch.as_ref(),
                (level - 1) as u32,
                src_w,
                src_h,
            );
            self.generate_mip(
                encoder,
                device,
                queue,
                &scratch_view,
                &mip_views[level],
                (level - 1) as u32,
                level as u32,
                src_w,
                src_h,
            );
        }
    }

    /// Copies depth into mip 0 using a render pass.
    fn copy_depth_to_mip_0(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        depth_view: &TextureView,
        dst_view: &TextureView,
    ) {
        let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Copy Bind Group"),
            layout: &self.copy_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depth_view),
            }],
        });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("HiZ Copy Mip 0"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        pass.set_pipeline(&self.copy_pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw_counted(0..3, 0..1);
    }

    fn generate_mip(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        src_view: &TextureView,
        dst_view: &TextureView,
        src_mip_level: u32,
        dst_mip_level: u32,
        dst_width: u32,
        dst_height: u32,
    ) {
        self.dispatch_mip_from_float(
            encoder,
            device,
            queue,
            src_view,
            dst_view,
            src_mip_level,
            dst_mip_level,
            dst_width,
            dst_height,
            &format!("HiZ Generate Mip {dst_mip_level}"),
        );
    }

    fn dispatch_mip_from_float(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        src_view: &TextureView,
        dst_view: &TextureView,
        src_mip_level: u32,
        dst_mip_level: u32,
        dst_width: u32,
        dst_height: u32,
        label: &str,
    ) {
        self.dispatch_mip(
            encoder,
            device,
            queue,
            &self.reduce_pipeline,
            &self.src_layout,
            src_view,
            dst_view,
            src_mip_level,
            dst_mip_level,
            dst_width,
            dst_height,
            label,
        );
    }

    fn dispatch_mip(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        pipeline: &ComputePipeline,
        src_layout: &BindGroupLayout,
        src_view: &TextureView,
        dst_view: &TextureView,
        src_mip_level: u32,
        dst_mip_level: u32,
        dst_width: u32,
        dst_height: u32,
        label: &str,
    ) {
        debug_assert!(
            dst_mip_level < self.max_mip_levels,
            "HiZ mip level {} exceeds max {}",
            dst_mip_level,
            self.max_mip_levels
        );
        let params = HizParams {
            src_mip_level,
            dst_width,
            dst_height,
            _padding: 0,
        };
        let params_buffer = self
            .params_buffers
            .get(dst_mip_level as usize)
            .unwrap_or_else(|| {
                self.params_buffers
                    .first()
                    .expect("HiZ params buffers must not be empty")
            });
        queue.upload_buffer(params_buffer, 0, bytemuck::bytes_of(&params));

        let src_bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Src Bind Group"),
            layout: src_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(src_view),
            }],
        });

        let dst_bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Dst Bind Group"),
            layout: &self.dst_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(dst_view),
            }],
        });

        let params_bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("HiZ Params Bind Group Mip {dst_mip_level}")),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: params_buffer.as_entire_binding(),
            }],
        });

        let workgroups_x = (dst_width + HIZ_WORKGROUP_SIZE - 1) / HIZ_WORKGROUP_SIZE;
        let workgroups_y = (dst_height + HIZ_WORKGROUP_SIZE - 1) / HIZ_WORKGROUP_SIZE;

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: None,
        });

        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &src_bind_group, &[]);
        pass.set_bind_group(1, &dst_bind_group, &[]);
        pass.set_bind_group(2, &params_bind_group, &[]);
        pass.dispatch_workgroups(workgroups_x.max(1), workgroups_y.max(1), 1);
    }

    fn ensure_scratch_texture(
        &self,
        device: &Device,
        width: u32,
        height: u32,
        mip_count: u32,
    ) -> Arc<Texture> {
        let mut scratch_guard = self
            .scratch
            .lock()
            .expect("HiZ scratch texture lock poisoned");
        let needs_rebuild = scratch_guard.as_ref().map_or(true, |scratch| {
            scratch.width != width || scratch.height != height || scratch.mip_count != mip_count
        });
        if needs_rebuild {
            let texture = device.make_texture(&wgpu::TextureDescriptor {
                label: Some("HiZ Scratch Texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mip_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HIZ_FORMAT,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            *scratch_guard = Some(ScratchTexture {
                texture: Arc::new(texture),
                width,
                height,
                mip_count,
            });
        }
        scratch_guard
            .as_ref()
            .expect("HiZ scratch texture must be initialized")
            .texture
            .clone()
    }

    fn copy_mip_to_scratch(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        src: &Texture,
        dst: &Texture,
        mip_level: u32,
        width: u32,
        height: u32,
    ) {
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: src,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: dst,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
}

struct ScratchTexture {
    texture: Arc<Texture>,
    width: u32,
    height: u32,
    mip_count: u32,
}

fn mip_dimensions_for_size(width: u32, height: u32, level: u32) -> (u32, u32) {
    let w = (width >> level).max(1);
    let h = (height >> level).max(1);
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mip_count_calculation() {
        // 1920x1080 -> log2(1920) = 10.9 -> 11 mips
        assert_eq!(HizPyramid::mip_count_for_size(1920, 1080), 11);
        // 2048x2048 -> log2(2048) = 11 -> 12 mips
        assert_eq!(HizPyramid::mip_count_for_size(2048, 2048), 12);
        // 1x1 -> 1 mip
        assert_eq!(HizPyramid::mip_count_for_size(1, 1), 1);
        // 256x256 -> 9 mips
        assert_eq!(HizPyramid::mip_count_for_size(256, 256), 9);
    }

    #[test]
    fn test_hiz_params_size() {
        // Should be 16 bytes (4 u32s)
        assert_eq!(std::mem::size_of::<HizParams>(), 16);
    }
}
