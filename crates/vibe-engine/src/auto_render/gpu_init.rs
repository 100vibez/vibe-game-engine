//! GPU resource initialization for auto-render.
//!
//! This module contains the `AutoRenderState::new` constructor and helper
//! functions for creating GPU resources like depth textures and default textures.

use glam::Mat4;
use std::collections::HashMap;
use vibe_renderer::{
    contact_shadows::ContactShadowUniform,
    csm::CsmUniform,
    fog::{FogSettings, FogUniform},
    shadow::{
        ShadowLightUniform, ShadowMap, ShadowModelUniform, ShadowPipeline, DEFAULT_SHADOW_MAP_SIZE,
    },
    skybox::{create_default_cube_map, SkyboxPipeline, SkyboxUniform},
    BrdfLut, CameraUniform, GpuMesh, IrradianceMap, MeshData, PbrPipeline, PostProcessPipeline,
    PrefilterMap, RenderContext, ShadowDataUniform, UnlitPipeline,
};
use vibe_ui::render::text::TextRenderer;
use wgpu::util::DeviceExt;

use super::state::AutoRenderState;
use super::uniforms::{PbrCameraUniform, PbrLightingUniform, PbrModelUniform};

/// Creates a depth texture for the given dimensions.
pub fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Auto-Render Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

impl AutoRenderState {
    /// Creates a new auto-render state from a window.
    pub fn new(window: &winit::window::Window) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new(window))
            .map_err(|e| format!("Failed to create render context: {}", e))?;

        let depth_format = wgpu::TextureFormat::Depth32Float;

        // HDR format for post-processing pipeline
        let hdr_format = wgpu::TextureFormat::Rgba16Float;

        // Create PBR pipeline (uses HDR format for post-processing)
        let pbr_pipeline = PbrPipeline::new(&context.device, hdr_format, Some(depth_format));

        // Create PBR camera buffer and bind group
        let pbr_camera_uniform = PbrCameraUniform::new();
        let pbr_camera_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("PBR Camera Buffer"),
                    contents: bytemuck::cast_slice(&[pbr_camera_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let pbr_camera_bind_group =
            pbr_pipeline.create_camera_bind_group(&context.device, &pbr_camera_buffer);

        // Create lighting buffer and bind group
        let lighting_uniform = PbrLightingUniform::new();
        let lighting_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Lighting Buffer"),
                    contents: bytemuck::cast_slice(&[lighting_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let lighting_bind_group =
            pbr_pipeline.create_lighting_bind_group(&context.device, &lighting_buffer);

        // Create PBR model buffer and bind group
        let pbr_model_uniform = PbrModelUniform::new();
        let pbr_model_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("PBR Model Buffer"),
                    contents: bytemuck::cast_slice(&[pbr_model_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let pbr_model_bind_group =
            pbr_pipeline.create_model_bind_group(&context.device, &pbr_model_buffer);

        // Create shadow map and pipeline
        let shadow_map = ShadowMap::new(&context.device, DEFAULT_SHADOW_MAP_SIZE);
        let shadow_pipeline = ShadowPipeline::new(&context.device);

        // Create shadow light uniform buffer and bind group
        let shadow_light_uniform = ShadowLightUniform::default();
        let shadow_light_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Shadow Light Buffer"),
                    contents: bytemuck::cast_slice(&[shadow_light_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let shadow_light_bind_group =
            shadow_pipeline.create_light_bind_group(&context.device, &shadow_light_buffer);

        // Create shadow model uniform buffer and bind group
        let shadow_model_uniform = ShadowModelUniform::default();
        let shadow_model_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Shadow Model Buffer"),
                    contents: bytemuck::cast_slice(&[shadow_model_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let shadow_model_bind_group =
            shadow_pipeline.create_model_bind_group(&context.device, &shadow_model_buffer);

        // Create shadow data buffer for PBR shader
        let shadow_data_uniform = ShadowDataUniform::new();
        let shadow_data_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Shadow Data Buffer"),
                    contents: bytemuck::cast_slice(&[shadow_data_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        // Create contact shadow uniform buffer for PBR shader
        let contact_shadow_uniform = ContactShadowUniform::default();
        let contact_shadow_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Contact Shadow Buffer"),
                    contents: bytemuck::cast_slice(&[contact_shadow_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        // Create depth sampler for contact shadow ray marching
        let depth_sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Contact Shadow Depth Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        // Create CSM (Cascaded Shadow Maps) resources
        // For now, create a minimal placeholder texture that can be upgraded to full CSM later
        let csm_atlas_texture = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("CSM Atlas Texture"),
            size: wgpu::Extent3d {
                width: 1024, // Placeholder size, will be resized when CSM is enabled
                height: 1024,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let csm_atlas_view = csm_atlas_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // CSM comparison sampler for PCF filtering
        let csm_sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("CSM Comparison Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        // CSM uniform buffer (disabled by default)
        let csm_uniform = CsmUniform::default();
        let csm_uniform_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("CSM Uniform Buffer"),
                    contents: bytemuck::cast_slice(&[csm_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        // Create default textures for materials
        let (default_white_texture, default_white_view) =
            create_default_white_texture(&context.device, &context.queue);
        let (default_normal_texture, default_normal_view) =
            create_default_normal_texture(&context.device, &context.queue);
        let (default_mr_texture, default_mr_view) =
            create_default_mr_texture(&context.device, &context.queue);

        // Create material texture sampler
        let material_sampler = context.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Material Texture Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        // Create material texture bind group (group 4)
        let material_texture_bind_group = pbr_pipeline.create_material_texture_bind_group(
            &context.device,
            &default_white_view,
            &default_mr_view,
            &default_normal_view,
            &material_sampler,
        );

        // Create fallback unlit pipeline
        let unlit_pipeline = UnlitPipeline::new_with_depth(
            &context.device,
            context.surface_format(),
            Some(depth_format),
        );

        // Create unlit camera buffer
        let unlit_camera_uniform = CameraUniform::new();
        let unlit_camera_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Unlit Camera Buffer"),
                    contents: bytemuck::cast_slice(&[unlit_camera_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let unlit_camera_bind_group =
            context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Unlit Camera Bind Group"),
                    layout: &unlit_pipeline.camera_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: unlit_camera_buffer.as_entire_binding(),
                    }],
                });

        // Create unlit model buffer
        let unlit_model_uniform = vibe_renderer::ModelUniform::new();
        let unlit_model_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Unlit Model Buffer"),
                    contents: bytemuck::cast_slice(&[unlit_model_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
        let unlit_model_bind_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Unlit Model Bind Group"),
                layout: &unlit_pipeline.model_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: unlit_model_buffer.as_entire_binding(),
                }],
            });

        // Create depth texture
        let depth_texture = create_depth_texture(
            &context.device,
            context.surface_config.width,
            context.surface_config.height,
        );

        // Create shadow bind group (group 3) with contact shadow and CSM support
        // This needs to be after depth texture creation since contact shadows sample the depth buffer
        let shadow_bind_group = pbr_pipeline.create_shadow_bind_group(
            &context.device,
            &shadow_map.view,
            &shadow_map.sampler,
            &shadow_data_buffer,
            &contact_shadow_buffer,
            &depth_texture,
            &depth_sampler,
            &csm_atlas_view,
            &csm_sampler,
            &csm_uniform_buffer,
        );

        // Pre-create common meshes
        let cube_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::cube());
        let sphere_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::sphere_default());
        let plane_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::plane());

        // Create skybox pipeline and resources (uses HDR format for post-processing)
        let skybox_pipeline = SkyboxPipeline::new(&context.device, hdr_format, Some(depth_format));

        let skybox_uniform = SkyboxUniform::new();
        let skybox_uniform_buffer =
            context
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Skybox Uniform Buffer"),
                    contents: bytemuck::cast_slice(&[skybox_uniform]),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

        let skybox_uniform_bind_group =
            context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Skybox Uniform Bind Group"),
                    layout: &skybox_pipeline.uniform_bind_group_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: skybox_uniform_buffer.as_entire_binding(),
                    }],
                });

        // Create default procedural skybox cube map
        let default_cube_map = create_default_cube_map(&context.device, &context.queue);
        let skybox_texture_bind_group =
            context
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Skybox Texture Bind Group"),
                    layout: &skybox_pipeline.texture_bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&default_cube_map.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&default_cube_map.sampler),
                        },
                    ],
                });

        // Generate full IBL textures
        // Note: This takes a few seconds at startup but provides high-quality environment lighting
        log::info!("Generating IBL textures (BRDF LUT, irradiance map, prefilter map)...");

        // BRDF LUT - pre-computed specular BRDF integration (512x512, ~100-500ms)
        let brdf_lut = BrdfLut::generate(&context.device, &context.queue);

        // Irradiance map - diffuse environment lighting (32x32 per face)
        let irradiance_map = IrradianceMap::default_procedural(&context.device, &context.queue);

        // Prefilter map - specular environment with roughness mip levels (256x256 base, 6 mips)
        let prefilter_map =
            PrefilterMap::generate(&context.device, &context.queue, &default_cube_map);

        log::info!("IBL textures generated successfully");

        // Create full IBL bind group for PBR shader (group 5)
        let ibl_bind_group = PbrPipeline::create_ibl_bind_group(
            &context.device,
            &pbr_pipeline.skybox_bind_group_layout,
            &brdf_lut,
            &irradiance_map,
            &prefilter_map,
        );

        // Create fog buffer and bind group (group 6)
        // Default fog settings (disabled)
        let fog_uniform = FogUniform::from(&FogSettings::default());
        let fog_buffer = context
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Fog Buffer"),
                contents: bytemuck::cast_slice(&[fog_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let fog_bind_group = pbr_pipeline.create_fog_bind_group(&context.device, &fog_buffer);

        // Create post-processing pipeline with HDR + bloom
        let post_process = PostProcessPipeline::new(
            &context.device,
            &context.queue,
            context.surface_config.width,
            context.surface_config.height,
            context.surface_format(),
        );
        log::info!("Post-processing pipeline created with bloom support");

        // Create text renderer for debug overlay
        let mut text_renderer =
            TextRenderer::new(&context.device, &context.queue, context.surface_format());
        text_renderer.set_screen_size(context.surface_config.width, context.surface_config.height);
        log::info!("Debug text renderer initialized");

        Ok(Self {
            context,
            pbr_pipeline,
            pbr_camera_buffer,
            pbr_camera_bind_group,
            lighting_buffer,
            lighting_bind_group,
            pbr_model_buffer,
            pbr_model_bind_group,
            shadow_map,
            shadow_pipeline,
            shadow_light_buffer,
            shadow_light_bind_group,
            shadow_model_buffer,
            shadow_model_bind_group,
            shadow_light_view_proj: Mat4::IDENTITY,
            shadow_data_buffer,
            contact_shadow_buffer,
            depth_sampler,
            shadow_bind_group,
            csm_atlas_texture,
            csm_atlas_view,
            csm_sampler,
            csm_uniform_buffer,
            material_texture_bind_group,
            default_white_texture,
            default_white_view,
            default_normal_texture,
            default_normal_view,
            default_mr_texture,
            default_mr_view,
            material_sampler,
            unlit_pipeline,
            unlit_camera_buffer,
            unlit_camera_bind_group,
            unlit_model_buffer,
            unlit_model_bind_group,
            depth_texture,
            cube_mesh,
            sphere_mesh,
            plane_mesh,
            texture_cache: HashMap::new(),
            material_bind_group_cache: HashMap::new(),
            skybox_pipeline,
            skybox_uniform_buffer,
            skybox_uniform_bind_group,
            skybox_default_cube_map: default_cube_map,
            skybox_texture_bind_group,
            brdf_lut,
            irradiance_map,
            prefilter_map,
            ibl_bind_group,
            fog_buffer,
            fog_bind_group,
            post_process,
            text_renderer,
            // GPU-driven rendering (disabled by default)
            gpu_scene: None,
            culling_pipeline: None,
            pbr_indirect_pipeline: None,
            indirect_scene_bind_group: None,
            indirect_empty_model_bind_group: None,
            entity_to_object: HashMap::new(),
            use_gpu_rendering: false,
        })
    }
}

/// Creates a 1x1 white texture for materials without base color textures.
fn create_default_white_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Default White Texture"),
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
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[255u8, 255, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Creates a 1x1 flat normal texture (pointing up: RGB = 0.5, 0.5, 1.0).
fn create_default_normal_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Default Normal Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[128u8, 128, 255, 255], // Flat normal pointing up (0.5, 0.5, 1.0)
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Creates a 1x1 metallic-roughness texture (non-metallic, medium roughness).
/// G channel = roughness = 0.5, B channel = metallic = 0.0
fn create_default_mr_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Default Metallic-Roughness Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[0u8, 128, 0, 255], // R=0 (unused), G=roughness, B=metallic, A=1
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}
