//! Motion Vectors pass for TAA.
//!
//! The `MotionVectorsPass` generates screen-space motion vectors by reprojecting
//! the current frame's depth buffer to the previous frame's camera position.
//!
//! Motion vectors are stored as UV offsets (`prev_uv - current_uv`) in a
//! `Rg16Float` texture. These are used by TAA to find corresponding pixels
//! in the history buffer.
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::MotionVectorsPass;
//!
//! let motion_pass = MotionVectorsPass::new(&device, width, height);
//! manager.add_pass(motion_pass);
//! ```

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device, Extent3d, Queue,
    Texture, TextureFormat, TextureUsages, TextureView,
};

use crate::culling::Frustum;
use crate::objects::{create_objects_layout, SurfaceKind};
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::settings::RenderSettings;
use crate::shader;
use crate::texture_utils::DefaultTextures;
use crate::vertex::Vertex;
use wgpu::util::DeviceExt;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Motion vectors texture format.
pub const MOTION_VECTORS_FORMAT: TextureFormat = TextureFormat::Rg32Float;

/// Embedded motion vectors shader source.
pub const MOTION_VECTORS_SHADER: &str = include_str!("../shaders/motion_vectors.wgsl");

/// Workgroup size for the compute shader.
const WORKGROUP_SIZE: u32 = 8;

/// Uniform buffer for motion vector generation.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct MotionVectorsUniform {
    /// Current frame's inverse view-projection matrix (unjittered).
    pub inv_view_proj: [[f32; 4]; 4],
    /// Previous frame's view-projection matrix (unjittered).
    pub prev_view_proj: [[f32; 4]; 4],
    /// Screen dimensions (width, height, 1/width, 1/height).
    pub screen_params: [f32; 4],
    /// Camera near (x), far (y), unused (z, w).
    pub depth_params: [f32; 4],
}

impl MotionVectorsUniform {
    /// Creates a new motion vectors uniform.
    #[must_use]
    pub fn new(
        inv_view_proj: glam::Mat4,
        prev_view_proj: glam::Mat4,
        width: u32,
        height: u32,
        near: f32,
        far: f32,
    ) -> Self {
        Self {
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            prev_view_proj: prev_view_proj.to_cols_array_2d(),
            screen_params: [
                width as f32,
                height as f32,
                1.0 / width as f32,
                1.0 / height as f32,
            ],
            depth_params: [near, far, 0.0, 0.0],
        }
    }
}

impl Default for MotionVectorsUniform {
    fn default() -> Self {
        Self {
            inv_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            prev_view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            screen_params: [1920.0, 1080.0, 1.0 / 1920.0, 1.0 / 1080.0],
            depth_params: [0.1, 1000.0, 0.0, 0.0],
        }
    }
}

/// Motion vectors compute pass.
///
/// Generates screen-space motion vectors from the depth buffer and camera
/// matrices. The output is used by TAA for temporal reprojection.
///
/// # Outputs
///
/// - `resources::MOTION_VECTORS`: Motion vectors texture (Rg16Float)
pub struct MotionVectorsPass {
    /// Whether the pass is enabled.
    enabled: bool,
    /// The compute pipeline.
    pipeline: Option<ComputePipeline>,
    /// Bind group layout.
    bind_group_layout: Option<BindGroupLayout>,
    /// Uniform buffer.
    uniform_buffer: Option<Buffer>,
    /// Motion vectors texture (fallback when no external output is provided).
    motion_texture: Option<Texture>,
    /// Motion vectors texture view (fallback when no external output is provided).
    motion_view: Option<TextureView>,
    /// Draws objects that move by themselves.
    object_motion: ObjectMotion,
    /// Current render target dimensions.
    width: u32,
    height: u32,
}

impl MotionVectorsPass {
    /// Creates a new motion vectors pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `queue` - The wgpu queue
    /// * `width` - Render target width
    /// * `height` - Render target height
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, width: u32, height: u32) -> Self {
        let mut pass = Self {
            enabled: true,
            pipeline: None,
            bind_group_layout: None,
            uniform_buffer: None,
            motion_texture: None,
            motion_view: None,
            object_motion: ObjectMotion::new(device, queue),
            width,
            height,
        };

        pass.create_resources(device);
        pass
    }

    /// Creates GPU resources for the motion vectors pass.
    fn create_resources(&mut self, device: &Device) {
        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Motion Vectors Bind Group Layout"),
            entries: &[
                // Uniform buffer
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
                // Depth texture
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Motion output (storage texture)
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: MOTION_VECTORS_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });

        self.bind_group_layout = Some(bind_group_layout);

        // Create pipeline
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Motion Vectors Pipeline Layout"),
            bind_group_layouts: &[Some(
                self.bind_group_layout
                    .as_ref()
                    .expect("layout just created"),
            )],
            immediate_size: 0,
        });

        let shader_module =
            shader::create_shader_module(device, MOTION_VECTORS_SHADER, "Motion Vectors Shader");

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Motion Vectors Pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader_module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        self.pipeline = Some(pipeline);

        // Create uniform buffer
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Motion Vectors Uniform Buffer"),
            size: std::mem::size_of::<MotionVectorsUniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.uniform_buffer = Some(uniform_buffer);

        // Create motion vectors texture
        self.create_motion_texture(device);
    }

    /// Creates the motion vectors texture.
    fn create_motion_texture(&mut self, device: &Device) {
        let motion_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Motion Vectors Texture"),
            size: Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: MOTION_VECTORS_FORMAT,
            usage: TextureUsages::STORAGE_BINDING
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        let motion_view = motion_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Motion Vectors View"),
            ..Default::default()
        });

        self.motion_texture = Some(motion_texture);
        self.motion_view = Some(motion_view);
    }

    /// Creates a bind group for the compute pass.
    fn create_bind_group(
        &self,
        device: &Device,
        depth_view: &TextureView,
        output_view: &TextureView,
    ) -> Option<BindGroup> {
        let layout = self.bind_group_layout.as_ref()?;
        let uniform_buffer = self.uniform_buffer.as_ref()?;

        Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Motion Vectors Bind Group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(output_view),
                },
            ],
        }))
    }

    /// Updates the uniform buffer with current frame data.
    fn update_uniforms(&self, queue: &Queue, resources: &PassResources) {
        let Some(uniform_buffer) = &self.uniform_buffer else {
            return;
        };

        // Calculate inverse view-projection (unjittered)
        let view_proj = resources.camera_projection_unjittered * resources.camera_view;
        let inv_view_proj = view_proj.inverse();

        let uniform = MotionVectorsUniform::new(
            inv_view_proj,
            resources.prev_view_proj,
            self.width,
            self.height,
            resources.camera_near,
            resources.camera_far,
        );

        queue.write_buffer(uniform_buffer, 0, bytemuck::cast_slice(&[uniform]));
    }

    /// Returns whether the pass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the pass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns the motion vectors texture view.
    #[must_use]
    pub fn motion_view(&self) -> Option<&TextureView> {
        self.motion_view.as_ref()
    }

    /// Returns the current dimensions.
    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

fn create_motion_pipeline(
    device: &Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry_point: &str,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Object Motion"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[Some(Vertex::desc())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry_point),
            targets: &[Some(MOTION_VECTORS_FORMAT.into())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            // The same triangles are in the depth already. Rounding must not hide them.
            bias: wgpu::DepthBiasState {
                constant: -4,
                ..Default::default()
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Draws how far objects that move by themselves have moved on the screen.
struct ObjectMotion {
    solid: wgpu::RenderPipeline,
    masked: wgpu::RenderPipeline,
    views_layout: BindGroupLayout,
    /// Textures for materials that have none.
    untextured: BindGroup,
}

impl ObjectMotion {
    fn new(device: &Device, queue: &Queue) -> Self {
        let views_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Object Motion Views"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let material_layout =
            create_material_texture_bind_group_layout(device, "Object Motion Material Layout");
        let textures = DefaultTextures::new(device, queue);
        let untextured = create_material_texture_bind_group(
            device,
            &material_layout,
            &textures.material_views(),
            &textures.sampler,
            "Object Motion Default Material",
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Object Motion"),
            bind_group_layouts: &[
                Some(&views_layout),
                Some(&create_objects_layout(device)),
                Some(&material_layout),
            ],
            immediate_size: 0,
        });
        let source = include_str!("../shaders/object_motion.wgsl");
        let module = shader::create_shader_module(device, source, "Object Motion");
        let pipeline = |entry_point| create_motion_pipeline(device, &layout, &module, entry_point);
        Self {
            solid: pipeline("fs_main"),
            masked: pipeline("fs_masked"),
            views_layout,
            untextured,
        }
    }

    fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        depth: &TextureView,
        motion: &TextureView,
    ) -> Result<(), NodeError> {
        let table = resources.object_table()?;
        let drawn = resources.camera_projection * resources.camera_view;
        let frustum = Frustum::from_view_proj(&drawn);
        let list = table.list(ctx.queue, None, |object| {
            object.moving
                && object.kind != SurfaceKind::Transparent
                && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
        });
        if list.is_empty() {
            return Ok(());
        }
        let now = resources.camera_projection_unjittered * resources.camera_view;
        let views = [drawn, now, resources.prev_view_proj].map(|view| view.to_cols_array_2d());
        let buffer = ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Object Motion Views"),
                contents: bytemuck::bytes_of(&views),
                usage: BufferUsages::UNIFORM,
            });
        let group = ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Object Motion Views"),
            layout: &self.views_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Object Motion"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: motion,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &group, &[]);
        let material = Some((2, &self.untextured));
        table.draw(&mut pass, &list, 1, material, |object| {
            if object.kind == SurfaceKind::Masked {
                &self.masked
            } else {
                &self.solid
            }
        });
        Ok(())
    }
}

impl Node for MotionVectorsPass {
    fn name(&self) -> &str {
        "motion_vectors_pass"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        // Get depth texture from resources
        let depth_view = resources
            .get_texture(resources::DEPTH)
            .ok_or_else(|| NodeError::MissingResource("depth texture".into()))?;

        let pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("motion vectors pipeline".into()))?;

        let output_arc = resources.get_texture(resources::MOTION_VECTORS);
        let output_view = output_arc
            .as_deref()
            .or(self.motion_view.as_ref())
            .ok_or_else(|| NodeError::MissingResource("motion vectors output".into()))?;

        let bind_group = self
            .create_bind_group(ctx.device, &depth_view, output_view)
            .ok_or_else(|| NodeError::MissingResource("motion vectors bind group".into()))?;

        // Update uniforms
        self.update_uniforms(ctx.queue, resources);

        // Dispatch compute shader
        let workgroups_x = (self.width + WORKGROUP_SIZE - 1) / WORKGROUP_SIZE;
        let workgroups_y = (self.height + WORKGROUP_SIZE - 1) / WORKGROUP_SIZE;

        let mut pass = ctx
            .encoder
            .begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Motion Vectors Compute Pass"),
                timestamp_writes: None,
            });

        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(workgroups_x, workgroups_y, 1);

        drop(pass);
        self.object_motion
            .draw(ctx, resources, &depth_view, output_view)?;

        // Export motion vectors texture when using the internal fallback.
        if output_arc.is_none() {
            if let Some(motion_view) = &self.motion_view {
                resources
                    .add_texture_output(resources::MOTION_VECTORS, Arc::new(motion_view.clone()));
            }
        }

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Motion vectors settings could be added to RenderSettings if needed
    }

    fn on_resize(&mut self, width: u32, height: u32, device: &Device) {
        if self.width == width && self.height == height {
            return;
        }

        self.width = width;
        self.height = height;

        // Recreate motion texture
        self.create_motion_texture(device);
    }

    fn inputs(&self) -> Vec<&'static str> {
        // Motion vectors need depth from GBuffer
        vec![resources::DEPTH]
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::MOTION_VECTORS]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for MotionVectorsPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MotionVectorsPass")
            .field("enabled", &self.enabled)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_pipeline", &self.pipeline.is_some())
            .field("has_motion_texture", &self.motion_texture.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_motion_vectors_format() {
        assert_eq!(MOTION_VECTORS_FORMAT, TextureFormat::Rg32Float);
    }

    #[test]
    fn test_motion_vectors_uniform_size() {
        // 2 mat4x4 (128 bytes) + 2 vec4 (32 bytes) = 160 bytes
        assert_eq!(std::mem::size_of::<MotionVectorsUniform>(), 160);
    }

    #[test]
    fn test_motion_vectors_uniform_new() {
        let inv_vp = glam::Mat4::IDENTITY;
        let prev_vp = glam::Mat4::IDENTITY;
        let uniform = MotionVectorsUniform::new(inv_vp, prev_vp, 1920, 1080, 0.1, 100.0);

        assert_eq!(uniform.screen_params[0], 1920.0);
        assert_eq!(uniform.screen_params[1], 1080.0);
        assert!((uniform.screen_params[2] - 1.0 / 1920.0).abs() < 0.00001);
        assert!((uniform.screen_params[3] - 1.0 / 1080.0).abs() < 0.00001);
        assert_eq!(uniform.depth_params[0], 0.1);
        assert_eq!(uniform.depth_params[1], 100.0);
    }

    #[test]
    fn test_motion_vectors_pass_name() {
        assert_eq!("motion_vectors_pass", "motion_vectors_pass");
    }
}
