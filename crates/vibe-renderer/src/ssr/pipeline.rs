//! SSR ray marching pipeline.
//!
//! Uses HiZ (Hierarchical-Z) traversal for efficient screen-space ray tracing.

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device, Queue, Sampler,
    Texture, TextureView,
};

use crate::depth_prepass::HizPyramid;
use crate::{shader, work::prelude::*};

use super::uniforms::{SsrCameraParams, SsrParams};
use super::{SsrSettings, SSR_WORKGROUP_SIZE};

/// Embedded SSR ray march shader source.
pub const SSR_RAYMARCH_SHADER: &str = include_str!("../shaders/ssr_raymarch.wgsl");

/// SSR output textures for hit positions and confidence mask.
pub struct SsrOutputTextures {
    /// Hit UV texture (RGBA16Float) storing screen coordinates of reflection hits.
    pub hit_uv_texture: Texture,
    /// Hit UV texture view.
    pub hit_uv_view: TextureView,
    /// Confidence mask texture (R8Unorm) storing hit confidence (0 = miss, 1 = confident hit).
    pub mask_texture: Texture,
    /// Mask texture view.
    pub mask_view: TextureView,
    /// Width of output textures.
    pub width: u32,
    /// Height of output textures.
    pub height: u32,
}

impl SsrOutputTextures {
    /// Creates new SSR output textures.
    pub fn new(device: &Device, width: u32, height: u32, half_resolution: bool) -> Self {
        let output_width = if half_resolution { width / 2 } else { width };
        let output_height = if half_resolution { height / 2 } else { height };

        let hit_uv_texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("SSR Hit UV Texture"),
            size: wgpu::Extent3d {
                width: output_width,
                height: output_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let hit_uv_view = hit_uv_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mask_texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("SSR Mask Texture"),
            size: wgpu::Extent3d {
                width: output_width,
                height: output_height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let mask_view = mask_texture.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            hit_uv_texture,
            hit_uv_view,
            mask_texture,
            mask_view,
            width: output_width,
            height: output_height,
        }
    }

    /// Resizes the output textures if dimensions changed.
    pub fn resize(&mut self, device: &Device, width: u32, height: u32, half_resolution: bool) {
        let new_width = if half_resolution { width / 2 } else { width };
        let new_height = if half_resolution { height / 2 } else { height };

        if self.width != new_width || self.height != new_height {
            *self = Self::new(device, width, height, half_resolution);
        }
    }
}

/// SSR ray marching compute pipeline.
pub struct SsrPipeline {
    /// Compute pipeline for ray marching.
    pub pipeline: ComputePipeline,

    /// Bind group layout for SSR params and camera.
    pub params_layout: BindGroupLayout,
    /// Bind group layout for GBuffer inputs.
    pub gbuffer_layout: BindGroupLayout,
    /// Bind group layout for HiZ pyramid.
    pub hiz_layout: BindGroupLayout,
    /// Bind group layout for output textures.
    pub output_layout: BindGroupLayout,

    /// Uniform buffer for SSR parameters.
    pub params_buffer: Buffer,
    /// Uniform buffer for camera parameters.
    pub camera_buffer: Buffer,

    /// Output textures for SSR results.
    pub output_textures: SsrOutputTextures,

    /// Point sampler for SSR result sampling.
    pub result_sampler: Sampler,

    /// Current settings.
    pub settings: SsrSettings,
}

impl SsrPipeline {
    /// Creates a new SSR ray marching pipeline.
    pub fn new(device: &Device, width: u32, height: u32, settings: &SsrSettings) -> Self {
        // Create bind group layouts
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Params Layout"),
            entries: &[
                // SSR params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // Camera params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let gbuffer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR GBuffer Layout"),
            entries: &[
                // Depth texture
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Normal texture
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Roughness texture
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // GBuffer sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let hiz_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR HiZ Layout"),
            entries: &[
                // HiZ pyramid texture
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // HiZ sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });

        let output_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Output Layout"),
            entries: &[
                // Hit UV output (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                // Mask output (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSR Pipeline Layout"),
            bind_group_layouts: &[
                Some(&params_layout),
                Some(&gbuffer_layout),
                Some(&hiz_layout),
                Some(&output_layout),
            ],
            immediate_size: 0,
        });

        // Create shader module
        let shader =
            shader::create_shader_module(device, SSR_RAYMARCH_SHADER, "SSR Raymarch Shader");

        // Create compute pipeline
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("SSR Compute Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        // Create uniform buffers
        let params_buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Params Buffer"),
            size: std::mem::size_of::<SsrParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let camera_buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Camera Buffer"),
            size: std::mem::size_of::<SsrCameraParams>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create output textures
        let output_textures =
            SsrOutputTextures::new(device, width, height, settings.half_resolution);

        // Create result sampler
        let result_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR Result Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            pipeline,
            params_layout,
            gbuffer_layout,
            hiz_layout,
            output_layout,
            params_buffer,
            camera_buffer,
            output_textures,
            result_sampler,
            settings: *settings,
        }
    }

    /// Resizes output textures for new screen dimensions.
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        self.output_textures
            .resize(device, width, height, self.settings.half_resolution);
    }

    /// Updates SSR settings.
    pub fn update_settings(
        &mut self,
        device: &Device,
        width: u32,
        height: u32,
        settings: &SsrSettings,
    ) {
        let needs_resize = settings.half_resolution != self.settings.half_resolution;
        self.settings = *settings;

        if needs_resize {
            self.output_textures
                .resize(device, width, height, settings.half_resolution);
        }
    }

    /// Creates a params bind group.
    pub fn create_params_bind_group(&self, device: &Device) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Params Bind Group"),
            layout: &self.params_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.camera_buffer.as_entire_binding(),
                },
            ],
        })
    }

    /// Creates a GBuffer bind group.
    pub fn create_gbuffer_bind_group(
        &self,
        device: &Device,
        depth_view: &TextureView,
        normal_view: &TextureView,
        roughness_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR GBuffer Bind Group"),
            layout: &self.gbuffer_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(roughness_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Creates a HiZ bind group.
    pub fn create_hiz_bind_group(&self, device: &Device, hiz: &HizPyramid) -> BindGroup {
        self.create_hiz_bind_group_from_view(device, &hiz.full_view, &hiz.sampler)
    }

    /// Creates a HiZ bind group from explicit view and sampler.
    pub fn create_hiz_bind_group_from_view(
        &self,
        device: &Device,
        hiz_view: &TextureView,
        sampler: &Sampler,
    ) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR HiZ Bind Group"),
            layout: &self.hiz_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hiz_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Creates an output bind group.
    pub fn create_output_bind_group(&self, device: &Device) -> BindGroup {
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Output Bind Group"),
            layout: &self.output_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.output_textures.hit_uv_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.output_textures.mask_view),
                },
            ],
        })
    }

    /// Traces reflections using HiZ ray marching.
    ///
    /// # Arguments
    /// * `encoder` - Command encoder to record commands
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue for buffer writes
    /// * `params` - SSR parameters for this frame
    /// * `camera_params` - Camera parameters for this frame
    /// * `params_bind_group` - Bind group for params uniforms
    /// * `gbuffer_bind_group` - Bind group for GBuffer textures
    /// * `hiz_bind_group` - Bind group for HiZ pyramid
    /// * `output_bind_group` - Bind group for output textures
    #[allow(clippy::too_many_arguments)]
    pub fn trace(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        params: &SsrParams,
        camera_params: &SsrCameraParams,
        params_bind_group: &BindGroup,
        gbuffer_bind_group: &BindGroup,
        hiz_bind_group: &BindGroup,
        output_bind_group: &BindGroup,
    ) {
        // Update uniforms
        queue.upload_buffer(&self.params_buffer, 0, bytemuck::bytes_of(params));
        queue.upload_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(camera_params));

        // Calculate workgroup count
        let workgroups_x =
            (self.output_textures.width + SSR_WORKGROUP_SIZE - 1) / SSR_WORKGROUP_SIZE;
        let workgroups_y =
            (self.output_textures.height + SSR_WORKGROUP_SIZE - 1) / SSR_WORKGROUP_SIZE;

        // Dispatch compute shader
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("SSR Ray March Pass"),
            timestamp_writes: None,
        });

        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, params_bind_group, &[]);
        pass.set_bind_group(1, gbuffer_bind_group, &[]);
        pass.set_bind_group(2, hiz_bind_group, &[]);
        pass.set_bind_group(3, output_bind_group, &[]);
        pass.dispatch_workgroups(workgroups_x, workgroups_y, 1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_ssr_output_dimensions_half_res() {
        // Half resolution should divide by 2
        let width = 1920;
        let height = 1080;
        let half_res = true;

        let expected_width = width / 2;
        let expected_height = height / 2;

        // Just test the math, actual texture creation needs a device
        assert_eq!(if half_res { width / 2 } else { width }, expected_width);
        assert_eq!(if half_res { height / 2 } else { height }, expected_height);
    }

    #[test]
    fn test_ssr_output_dimensions_full_res() {
        let width = 1920;
        let height = 1080;
        let half_res = false;

        assert_eq!(if half_res { width / 2 } else { width }, width);
        assert_eq!(if half_res { height / 2 } else { height }, height);
    }
}
