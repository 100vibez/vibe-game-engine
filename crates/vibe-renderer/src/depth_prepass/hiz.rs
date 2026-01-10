//! Hierarchical-Z (HiZ) pyramid generation.
//!
//! The HiZ pyramid stores minimum depth values at multiple resolutions,
//! enabling efficient hierarchical depth queries for ray marching and culling.

use bytemuck::{Pod, Zeroable};
use wgpu::{
    BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device, Queue, Sampler, Texture,
    TextureView,
};

use crate::shader;

use super::{HIZ_FORMAT, HIZ_WORKGROUP_SIZE};

/// Embedded HiZ generation shader source.
pub const HIZ_SHADER: &str = include_str!("../shaders/hiz_generate.wgsl");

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
        let mip_count = Self::calculate_mip_count(width, height);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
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
                | wgpu::TextureUsages::COPY_DST,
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
    fn calculate_mip_count(width: u32, height: u32) -> u32 {
        let max_dim = width.max(height);
        (max_dim as f32).log2().floor() as u32 + 1
    }
}

/// Pipeline for generating HiZ pyramid mip levels.
pub struct HizPyramidPipeline {
    /// Compute pipeline for mip reduction.
    pub pipeline: ComputePipeline,
    /// Bind group layout for source texture (read).
    pub src_layout: BindGroupLayout,
    /// Bind group layout for destination mip (write).
    pub dst_layout: BindGroupLayout,
    /// Bind group layout for parameters uniform.
    pub params_layout: BindGroupLayout,
    /// Uniform buffer for parameters.
    pub params_buffer: Buffer,
}

impl HizPyramidPipeline {
    /// Creates a new HiZ generation pipeline.
    pub fn new(device: &Device) -> Self {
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

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HiZ Pipeline Layout"),
            bind_group_layouts: &[&src_layout, &dst_layout, &params_layout],
            immediate_size: 0,
        });

        let shader = shader::create_shader_module(device, HIZ_SHADER, "HiZ Generate Shader");

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("HiZ Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HiZ Params Buffer"),
            size: std::mem::size_of::<HizParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            src_layout,
            dst_layout,
            params_layout,
            params_buffer,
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
        // First pass: copy/convert depth to mip 0
        self.generate_mip_0(encoder, device, queue, depth_view, hiz);

        // Subsequent passes: generate each mip level from the previous
        for level in 1..hiz.mip_count {
            self.generate_mip(encoder, device, queue, hiz, level);
        }
    }

    /// Generates mip 0 from the depth buffer.
    fn generate_mip_0(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        depth_view: &TextureView,
        hiz: &HizPyramid,
    ) {
        let (dst_w, dst_h) = hiz.mip_dimensions(0);

        let params = HizParams {
            src_mip_level: 0,
            dst_width: dst_w,
            dst_height: dst_h,
            _padding: 0,
        };
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        let src_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Src Bind Group Mip 0"),
            layout: &self.src_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depth_view),
            }],
        });

        let dst_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Dst Bind Group Mip 0"),
            layout: &self.dst_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&hiz.mip_views[0]),
            }],
        });

        let params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Params Bind Group"),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.params_buffer.as_entire_binding(),
            }],
        });

        let workgroups_x = (dst_w + HIZ_WORKGROUP_SIZE - 1) / HIZ_WORKGROUP_SIZE;
        let workgroups_y = (dst_h + HIZ_WORKGROUP_SIZE - 1) / HIZ_WORKGROUP_SIZE;

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("HiZ Generate Mip 0"),
            timestamp_writes: None,
        });

        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &src_bind_group, &[]);
        pass.set_bind_group(1, &dst_bind_group, &[]);
        pass.set_bind_group(2, &params_bind_group, &[]);
        pass.dispatch_workgroups(workgroups_x, workgroups_y, 1);
    }

    /// Generates a single mip level from the previous level.
    fn generate_mip(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        device: &Device,
        queue: &Queue,
        hiz: &HizPyramid,
        level: u32,
    ) {
        let (dst_w, dst_h) = hiz.mip_dimensions(level);

        let params = HizParams {
            src_mip_level: level - 1,
            dst_width: dst_w,
            dst_height: dst_h,
            _padding: 0,
        };
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&params));

        let src_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("HiZ Src Bind Group Mip {}", level - 1)),
            layout: &self.src_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&hiz.mip_views[(level - 1) as usize]),
            }],
        });

        let dst_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("HiZ Dst Bind Group Mip {level}")),
            layout: &self.dst_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&hiz.mip_views[level as usize]),
            }],
        });

        let params_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HiZ Params Bind Group"),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.params_buffer.as_entire_binding(),
            }],
        });

        let workgroups_x = (dst_w + HIZ_WORKGROUP_SIZE - 1) / HIZ_WORKGROUP_SIZE;
        let workgroups_y = (dst_h + HIZ_WORKGROUP_SIZE - 1) / HIZ_WORKGROUP_SIZE;

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(&format!("HiZ Generate Mip {level}")),
            timestamp_writes: None,
        });

        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &src_bind_group, &[]);
        pass.set_bind_group(1, &dst_bind_group, &[]);
        pass.set_bind_group(2, &params_bind_group, &[]);
        pass.dispatch_workgroups(workgroups_x.max(1), workgroups_y.max(1), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mip_count_calculation() {
        // 1920x1080 -> log2(1920) = 10.9 -> 11 mips
        assert_eq!(HizPyramid::calculate_mip_count(1920, 1080), 11);
        // 2048x2048 -> log2(2048) = 11 -> 12 mips
        assert_eq!(HizPyramid::calculate_mip_count(2048, 2048), 12);
        // 1x1 -> 1 mip
        assert_eq!(HizPyramid::calculate_mip_count(1, 1), 1);
        // 256x256 -> 9 mips
        assert_eq!(HizPyramid::calculate_mip_count(256, 256), 9);
    }

    #[test]
    fn test_hiz_params_size() {
        // Should be 16 bytes (4 u32s)
        assert_eq!(std::mem::size_of::<HizParams>(), 16);
    }
}
