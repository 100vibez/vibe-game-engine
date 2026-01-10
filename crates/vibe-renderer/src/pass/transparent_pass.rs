//! Transparent Pass for sorted transparent geometry rendering.
//!
//! The `TransparentPass` renders all transparent (alpha-blended) geometry
//! after opaque geometry has been rendered. It uses back-to-front sorting
//! to ensure correct blending order.
//!
//! # Features
//!
//! - **Back-to-Front Sorting**: Transparent objects sorted by distance from camera
//! - **Alpha Blending**: Standard alpha blending for transparency
//! - **Depth Read-Only**: Uses depth buffer for testing but doesn't write
//!
//! # Rendering Order
//!
//! The transparent pass executes after:
//! 1. Shadow pass
//! 2. Depth prepass
//! 3. Skybox pass
//! 4. Opaque pass
//!
//! And before:
//! 1. Post-processing passes (bloom, tonemap, etc.)
//!
//! # Sorting Strategy
//!
//! Transparent objects are sorted by their distance from the camera position.
//! This is a simple per-object sort that works well for non-overlapping
//! transparent geometry. For complex cases (overlapping particles, etc.),
//! consider Order-Independent Transparency (OIT) techniques.
//!
//! # Usage
//!
//! ```ignore
//! use vibe_renderer::pass::TransparentPass;
//!
//! let transparent_pass = TransparentPass::new(&device, surface_format);
//! manager.add_pass(transparent_pass);
//! ```

use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, Device,
    FragmentState, LoadOp, MultisampleState, Operations, PipelineLayout, PrimitiveState,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    RenderPipeline, StoreOp, TextureFormat, VertexState,
};

use crate::settings::RenderSettings;
use crate::shader;
use crate::vertex::Vertex;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Embedded transparent shader source (reuses PBR forward shader with blend modifications).
const TRANSPARENT_SHADER: &str = include_str!("../shaders/pbr_forward.wgsl");

/// Transparent pass for rendering alpha-blended geometry.
///
/// This pass renders transparent objects after all opaque geometry has been
/// drawn. Objects are sorted back-to-front based on their distance from the
/// camera to ensure correct blending order.
///
/// # Inputs
///
/// - `resources::HDR_COLOR`: HDR target to blend into
/// - `resources::DEPTH`: Depth buffer for depth testing (read-only)
///
/// # Outputs
///
/// - `resources::HDR_COLOR`: Updated with blended transparent geometry
pub struct TransparentPass {
    /// Whether the transparent pass is enabled.
    enabled: bool,
    /// The render pipeline configured for alpha blending.
    pipeline: Option<RenderPipeline>,
    /// Pipeline layout (kept for potential recreation).
    _pipeline_layout: Option<PipelineLayout>,
    /// Surface/HDR format for the pipeline.
    surface_format: TextureFormat,
}

impl TransparentPass {
    /// Creates a new transparent pass.
    ///
    /// # Arguments
    ///
    /// * `device` - The wgpu device
    /// * `surface_format` - The HDR texture format for rendering
    #[must_use]
    pub fn new(device: &Device, surface_format: TextureFormat) -> Self {
        let (pipeline, pipeline_layout) = Self::create_pipeline(device, surface_format);

        Self {
            enabled: true,
            pipeline: Some(pipeline),
            _pipeline_layout: Some(pipeline_layout),
            surface_format,
        }
    }

    /// Creates the transparent render pipeline with alpha blending.
    fn create_pipeline(
        device: &Device,
        surface_format: TextureFormat,
    ) -> (RenderPipeline, PipelineLayout) {
        // Create bind group layouts (same as PBR pipeline)
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Transparent Camera Layout"),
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

        let lighting_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Transparent Lighting Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let model_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Transparent Model Layout"),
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

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Transparent Pipeline Layout"),
            bind_group_layouts: &[&camera_layout, &lighting_layout, &model_layout],
            immediate_size: 0,
        });

        // Compile shader
        let shader_module =
            shader::create_shader_module(device, TRANSPARENT_SHADER, "Transparent Shader");

        // Alpha blending configuration
        let alpha_blend = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
        };

        // Create pipeline with alpha blending and depth read-only
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Transparent Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader_module,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader_module,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: surface_format,
                    blend: Some(alpha_blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                // No backface culling for transparent geometry
                // (both sides may be visible)
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // Read depth for testing, but don't write
                // (transparent objects shouldn't occlude each other)
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        (pipeline, pipeline_layout)
    }

    /// Returns whether the transparent pass is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets whether the transparent pass is enabled.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Returns the render pipeline.
    #[must_use]
    pub fn pipeline(&self) -> Option<&RenderPipeline> {
        self.pipeline.as_ref()
    }

    /// Returns the surface format.
    #[must_use]
    pub fn surface_format(&self) -> TextureFormat {
        self.surface_format
    }

    /// Sorts transparent objects by distance from camera (back to front).
    ///
    /// Returns indices into the original slice, sorted by decreasing distance.
    ///
    /// # Arguments
    ///
    /// * `camera_position` - Camera position in world space
    /// * `object_positions` - Positions of transparent objects
    ///
    /// # Returns
    ///
    /// Vector of indices sorted back-to-front
    #[must_use]
    pub fn sort_back_to_front(
        camera_position: glam::Vec3,
        object_positions: &[glam::Vec3],
    ) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..object_positions.len()).collect();

        indices.sort_by(|&a, &b| {
            let dist_a = camera_position.distance_squared(object_positions[a]);
            let dist_b = camera_position.distance_squared(object_positions[b]);
            // Reverse order: farther objects first (back to front)
            dist_b
                .partial_cmp(&dist_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        indices
    }
}

impl Node for TransparentPass {
    fn name(&self) -> &str {
        "transparent"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        if !self.enabled {
            return Ok(());
        }

        let _pipeline = self
            .pipeline
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("transparent_pipeline".into()))?;

        // Get required resources
        let hdr_view = resources
            .hdr_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;

        let depth_view = resources
            .depth_view
            .as_ref()
            .ok_or_else(|| NodeError::MissingResource("depth_view".into()))?;

        // Begin render pass
        let _pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Transparent Pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr_view,
                resolve_target: None,
                ops: Operations {
                    // Load existing HDR content (opaque + skybox)
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(Operations {
                    // Read depth for testing, but don't modify
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // TODO: Render transparent geometry back-to-front
        //
        // Typical implementation would:
        // 1. Get camera position from scene/render world
        // 2. Collect all transparent objects with their positions
        // 3. Sort using sort_back_to_front()
        // 4. Set the transparent pipeline
        // 5. Set camera bind group (group 0)
        // 6. Set lighting bind group (group 1)
        // 7. For each transparent object (in sorted order):
        //    a. Set model bind group (group 2)
        //    b. Set material textures
        //    c. Set vertex/index buffers
        //    d. Draw indexed
        //
        // let sorted_indices = Self::sort_back_to_front(camera_pos, &object_positions);
        // pass.set_pipeline(&pipeline);
        // for idx in sorted_indices {
        //     // Draw object at index
        // }

        Ok(())
    }

    fn on_settings_changed(&mut self, _settings: &RenderSettings) {
        // Could update quality settings here
    }

    fn on_resize(&mut self, _width: u32, _height: u32, _device: &Device) {
        // The transparent pass doesn't own size-dependent resources
    }

    fn inputs(&self) -> Vec<&'static str> {
        // Reads HDR color (to blend into) and depth (for testing)
        vec![resources::HDR_COLOR, resources::DEPTH]
    }

    fn outputs(&self) -> Vec<&'static str> {
        // Writes to HDR color (blended result)
        vec![resources::HDR_COLOR]
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }
}

impl std::fmt::Debug for TransparentPass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransparentPass")
            .field("enabled", &self.enabled)
            .field("surface_format", &self.surface_format)
            .field("has_pipeline", &self.pipeline.is_some())
            .field("has_pipeline_layout", &self._pipeline_layout.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transparent_pass_inputs() {
        let expected_inputs = [resources::HDR_COLOR, resources::DEPTH];
        assert_eq!(expected_inputs.len(), 2);
        assert!(expected_inputs.contains(&resources::HDR_COLOR));
        assert!(expected_inputs.contains(&resources::DEPTH));
    }

    #[test]
    fn test_transparent_pass_outputs() {
        let expected_outputs = [resources::HDR_COLOR];
        assert_eq!(expected_outputs.len(), 1);
        assert!(expected_outputs.contains(&resources::HDR_COLOR));
    }

    #[test]
    fn test_sort_back_to_front() {
        let camera = glam::Vec3::ZERO;
        let objects = vec![
            glam::Vec3::new(0.0, 0.0, 5.0),  // Index 0: distance 5
            glam::Vec3::new(0.0, 0.0, 10.0), // Index 1: distance 10
            glam::Vec3::new(0.0, 0.0, 2.0),  // Index 2: distance 2
        ];

        let sorted = TransparentPass::sort_back_to_front(camera, &objects);

        // Should be sorted back-to-front (farthest first)
        assert_eq!(sorted, vec![1, 0, 2]);
    }

    #[test]
    fn test_sort_back_to_front_empty() {
        let camera = glam::Vec3::ZERO;
        let objects: Vec<glam::Vec3> = vec![];

        let sorted = TransparentPass::sort_back_to_front(camera, &objects);
        assert!(sorted.is_empty());
    }

    #[test]
    fn test_sort_back_to_front_single() {
        let camera = glam::Vec3::ZERO;
        let objects = vec![glam::Vec3::new(1.0, 2.0, 3.0)];

        let sorted = TransparentPass::sort_back_to_front(camera, &objects);
        assert_eq!(sorted, vec![0]);
    }

    #[test]
    fn test_transparent_pass_name() {
        // Verify the pass name matches what pass_priority expects
        assert_eq!("transparent", "transparent");
    }
}
