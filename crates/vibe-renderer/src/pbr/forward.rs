//! PBR forward rendering pipeline.
//!
//! This module implements physically-based rendering using a traditional forward
//! rendering approach with per-object uniform buffers.

use crate::pass::{KeptBindGroups, LightBuffers};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, ColorTargetState, Device, FragmentState, MultisampleState,
    PrimitiveState, RenderPipeline, TextureFormat, VertexState,
};

use crate::objects::{create_objects_layout, Drawing, ObjectShaders};
use crate::{shader, vertex::Vertex};

use super::bindings;
use super::{SurfaceEntry, SurfaceShader};
use crate::work::CountedDevice;

/// PBR forward rendering pipeline.
///
/// This pipeline implements physically-based rendering with support for
/// multiple light types using a forward rendering approach. Includes shadow
/// mapping support with PCF (Percentage-Closer Filtering) for soft shadows,
/// material texture support for base color, metallic-roughness, and normal maps,
/// IBL (Image-Based Lighting) for environment reflections on metallic surfaces,
/// and atmospheric fog effects.
///
/// # Bind Groups
///
/// - Group 0: Camera uniform buffer
/// - Group 1: Lighting uniform buffer
/// - Group 2: Model uniform buffer
/// - Group 3: The shadows of the sun and contact shadows, when chosen
/// - Group 4: Material textures (base_color, metallic_roughness, normal, sampler)
/// - Group 5: Skybox cubemap for IBL reflections
/// - Group 6: Fog, and ambient occlusion, lamp shadows and probes when chosen
///
/// # Example
///
/// ```ignore
/// let pipeline = PbrPipeline::new(
///     &device,
///     surface_format,
///     Some(wgpu::TextureFormat::Depth32Float),
///     SurfaceShader::default(),
/// );
/// let solid = pipeline.variant(&device, true, Drawing { double_sided: false, hides_repeats: false });
///
/// // During rendering
/// render_pass.set_pipeline(&solid);
/// render_pass.set_bind_group(0, &camera_bind_group, &[]);
/// render_pass.set_bind_group(1, &lighting_bind_group, &[]);
/// render_pass.set_bind_group(2, &model_bind_group, &[]);
/// render_pass.set_bind_group(3, &shadow_bind_group, &[]);
/// render_pass.set_bind_group(4, &material_texture_bind_group, &[]);
/// render_pass.set_bind_group(5, &skybox_bind_group, &[]);
/// render_pass.set_bind_group(6, &fog_bind_group, &[]);
/// ```
///
/// It makes no pipeline until [`Self::variant`] asks for one, so that a frame that lights its
/// surfaces from the G-buffer compiles none of them.
pub struct PbrPipeline {
    source: PipelineSource,
    /// Bind group layout for camera uniform (group 0).
    pub camera_bind_group_layout: BindGroupLayout,
    /// Bind group layout for lighting uniform (group 1).
    pub lighting_bind_group_layout: BindGroupLayout,
    /// Bind group layout for the table of objects (group 2).
    pub model_bind_group_layout: BindGroupLayout,
    /// Bind group layout for shadow data (group 3).
    pub shadow_bind_group_layout: BindGroupLayout,
    /// Bind group layout for material textures (group 4).
    pub material_texture_bind_group_layout: BindGroupLayout,
    /// Bind group layout for full IBL (group 5): BRDF LUT, irradiance map, prefilter map.
    pub skybox_bind_group_layout: BindGroupLayout,
    /// Bind group layout for fog uniform (group 6).
    pub fog_bind_group_layout: BindGroupLayout,
    /// The versions of the slots that its shader contains.
    shader: SurfaceShader,
}

/// What all variants of the pipeline have in common.
struct PipelineSource {
    layout: wgpu::PipelineLayout,
    /// The shaders of `surface` for drawing objects.
    shaders: ObjectShaders,
    surface: SurfaceShader,
    color_format: TextureFormat,
    depth_format: Option<TextureFormat>,
}

impl PipelineSource {
    /// The layout of the seven groups, for the shader of `surface`.
    fn new(
        device: &Device,
        layouts: [&BindGroupLayout; 7],
        surface: SurfaceShader,
        color_format: TextureFormat,
        depth_format: Option<TextureFormat>,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR Pipeline Layout"),
            bind_group_layouts: &layouts.map(Some),
            immediate_size: 0,
        });
        Self {
            layout,
            shaders: Default::default(),
            surface,
            color_format,
            depth_format,
        }
    }

    fn shader(&self, device: &Device, drawing: Drawing) -> &wgpu::ShaderModule {
        self.shaders.get(drawing, || {
            let entry = SurfaceEntry::objects(drawing.hides_repeats);
            let source = self.surface.source(entry);
            shader::create_shader_module(device, &source, "PBR Forward Shader")
        })
    }

    fn create(&self, device: &Device, writes_depth: bool, drawing: Drawing) -> RenderPipeline {
        let shader = self.shader(device, drawing);
        let depth_stencil = self.depth_format.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(writes_depth),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PBR Render Pipeline"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                buffers: &Vertex::with_second_coordinates(),
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: shader,
                entry_point: Some("fs_solid"),
                targets: &[Some(ColorTargetState {
                    format: self.color_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: (!drawing.double_sided).then_some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil,
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        })
    }
}

impl PbrPipeline {
    /// Creates another variant of the pipeline, for the same bind groups.
    #[must_use]
    pub fn variant(&self, device: &Device, writes_depth: bool, drawing: Drawing) -> RenderPipeline {
        self.source.create(device, writes_depth, drawing)
    }

    /// Creates the bind group layouts of the PBR pipeline. Its variants are made by
    /// [`Self::variant`].
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    /// * `surface_format` - The texture format of the render target
    /// * `depth_format` - Optional depth buffer format (e.g., `Depth32Float`)
    /// * `surface` - The versions of the slots that the shader contains
    pub fn new(
        device: &Device,
        surface_format: TextureFormat,
        depth_format: Option<TextureFormat>,
        surface: SurfaceShader,
    ) -> Self {
        // Create bind group layouts
        let camera_bind_group_layout =
            bindings::create_camera_bind_group_layout(device, "PBR Camera Bind Group Layout");
        let lighting_bind_group_layout =
            bindings::create_lighting_bind_group_layout(device, "PBR Lighting Bind Group Layout");
        let model_bind_group_layout = create_objects_layout(device);
        let shadow_bind_group_layout = bindings::create_shadow_bind_group_layout(
            device,
            "PBR Shadow Bind Group Layout",
            surface,
        );
        let material_texture_bind_group_layout =
            bindings::create_material_texture_bind_group_layout(
                device,
                "PBR Material Texture Bind Group Layout",
            );
        let skybox_bind_group_layout = bindings::create_ibl_bind_group_layout(device);
        let fog_bind_group_layout =
            bindings::create_fog_bind_group_layout(device, "PBR Fog Bind Group Layout", surface);

        let layouts = [
            &camera_bind_group_layout,
            &lighting_bind_group_layout,
            &model_bind_group_layout,
            &shadow_bind_group_layout,
            &material_texture_bind_group_layout,
            &skybox_bind_group_layout,
            &fog_bind_group_layout,
        ];
        let source = PipelineSource::new(device, layouts, surface, surface_format, depth_format);

        Self {
            source,
            camera_bind_group_layout,
            lighting_bind_group_layout,
            model_bind_group_layout,
            shadow_bind_group_layout,
            material_texture_bind_group_layout,
            skybox_bind_group_layout,
            fog_bind_group_layout,
            shader: surface,
        }
    }

    /// The versions of the slots that its shader contains.
    #[must_use]
    pub fn shader(&self) -> SurfaceShader {
        self.shader
    }

    /// The camera bind group of a pass, for group 0. `buffer` contains a `CameraUniformPbr`.
    pub(crate) fn camera_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        buffer: &Buffer,
    ) -> BindGroup {
        bindings::camera_bind_group(
            groups,
            &self.camera_bind_group_layout,
            buffer,
            "PBR Camera Bind Group",
        )
    }

    /// The bind group of a pass for the light of the scene, for group 1.
    pub(crate) fn lighting_bind_group(
        &self,
        groups: &mut KeptBindGroups,
        light: &LightBuffers,
    ) -> BindGroup {
        bindings::lighting_bind_group(
            groups,
            &self.lighting_bind_group_layout,
            light,
            "PBR Lighting Bind Group",
        )
    }

    /// Creates a material texture bind group for group 4.
    pub fn create_material_texture_bind_group(
        &self,
        device: &Device,
        views: &bindings::MaterialTextureViews<'_>,
    ) -> BindGroup {
        bindings::create_material_texture_bind_group(
            device,
            &self.material_texture_bind_group_layout,
            views,
            "PBR Material Texture Bind Group",
        )
    }

    /// Creates a bind group layout for IBL (Image-Based Lighting) textures.
    ///
    /// This layout is designed for use with the BRDF LUT, pre-filtered environment
    /// map, irradiance map, and related samplers for full IBL support (both
    /// diffuse and specular).
    /// It should be used as Group 5 when enabling full IBL support.
    ///
    /// # Arguments
    ///
    /// * `device` - The WebGPU device
    ///
    /// # Returns
    ///
    /// A bind group layout for IBL textures.
    ///
    /// # Bind Group Layout
    ///
    /// - Binding 0: BRDF LUT texture (`texture_2d<f32>`)
    /// - Binding 1: BRDF LUT sampler (sampler)
    /// - Binding 2: Irradiance map (`texture_cube<f32>`) for diffuse IBL
    /// - Binding 3: IBL sampler (sampler) - shared sampler for IBL cube maps
    /// - Binding 4: Pre-filtered environment map (`texture_cube<f32>`) for specular IBL
    ///
    /// # Note
    ///
    /// This is a standalone layout, not part of the default PbrPipeline.
    /// Users must create a new pipeline with this layout added if they want
    /// to use full IBL rendering.
    pub fn create_ibl_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        bindings::create_ibl_bind_group_layout(device)
    }
}
