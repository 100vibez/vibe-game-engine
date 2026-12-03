//! Entity renderer for the editor viewport.
//!
//! Renders scene entities as colored cubes based on their transforms.

#![allow(dead_code, clippy::vec_init_then_push)]

use glam::Mat4;
use vibe_scene::SceneDocument;
use wgpu::util::DeviceExt;

/// Maximum number of entities that can be rendered.
const MAX_ENTITIES: usize = 256;

/// Vertex data for entity rendering.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EntityVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

impl EntityVertex {
    fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<EntityVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
            ],
        }
    }
}

/// Camera uniform data.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
}

/// Model uniform data (per-entity) - padded to 256 bytes for dynamic offset alignment.
/// model: 64 bytes, color: 16 bytes, padding: 176 bytes = 256 total
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelUniform {
    pub model: [[f32; 4]; 4], // 64 bytes
    pub color: [f32; 4],      // 16 bytes
    pub _padding: [f32; 44],  // 176 bytes (to reach 256 total)
}

impl Default for ModelUniform {
    fn default() -> Self {
        Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            color: [1.0, 1.0, 1.0, 1.0],
            _padding: [0.0; 44],
        }
    }
}

/// Entity renderer shader source.
const ENTITY_SHADER: &str = r#"
struct CameraUniform {
    view_proj: mat4x4<f32>,
}

struct ModelUniform {
    model: mat4x4<f32>,
    color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<uniform> model: ModelUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) normal: vec3<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * model.model * vec4<f32>(in.position, 1.0);
    out.color = model.color;
    // Transform normal (simplified - should use normal matrix for non-uniform scaling)
    out.normal = normalize((model.model * vec4<f32>(in.normal, 0.0)).xyz);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Simple directional lighting
    let light_dir = normalize(vec3<f32>(0.5, 1.0, 0.3));
    let ambient = 0.3;
    let diffuse = max(dot(in.normal, light_dir), 0.0) * 0.7;
    let lighting = ambient + diffuse;
    return vec4<f32>(in.color.rgb * lighting, in.color.a);
}
"#;

/// Renders entities in the editor viewport.
pub struct EntityRenderer {
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    model_buffer: wgpu::Buffer,
    model_bind_group: wgpu::BindGroup,
    cube_vertex_buffer: wgpu::Buffer,
    cube_index_buffer: wgpu::Buffer,
    cube_index_count: u32,
    /// Number of entities prepared for rendering.
    prepared_entity_count: usize,
}

impl EntityRenderer {
    /// Creates a new entity renderer.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Entity Shader"),
            source: wgpu::ShaderSource::Wgsl(ENTITY_SHADER.into()),
        });

        // Create bind group layouts
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Entity Camera Bind Group Layout"),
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

        // Model bind group uses dynamic offset for per-entity data
        let model_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Entity Model Bind Group Layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<ModelUniform>() as u64,
                        ),
                    },
                    count: None,
                }],
            });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Entity Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&model_bind_group_layout),
            ],
            immediate_size: 0,
        });

        // Create render pipeline with depth testing
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Entity Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(EntityVertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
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
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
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

        // Create camera uniform buffer
        let camera_uniform = CameraUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Entity Camera Buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Entity Camera Bind Group"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // Create model uniform buffer - large enough for MAX_ENTITIES
        // Each ModelUniform is 256 bytes (padded for alignment)
        let model_uniforms: Vec<ModelUniform> =
            (0..MAX_ENTITIES).map(|_| ModelUniform::default()).collect();
        let model_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Entity Model Buffer"),
            contents: bytemuck::cast_slice(&model_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // For dynamic uniform buffers, we need to specify the size of one uniform
        let model_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Entity Model Bind Group"),
            layout: &model_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &model_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ModelUniform>() as u64),
                }),
            }],
        });

        // Create cube mesh
        let (vertices, indices) = create_cube_mesh();
        let cube_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Entity Cube Vertex Buffer"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let cube_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Entity Cube Index Buffer"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        Self {
            pipeline,
            camera_buffer,
            camera_bind_group,
            model_buffer,
            model_bind_group,
            cube_vertex_buffer,
            cube_index_buffer,
            cube_index_count: indices.len() as u32,
            prepared_entity_count: 0,
        }
    }

    /// Updates the camera uniform.
    pub fn update_camera(&self, queue: &wgpu::Queue, view_proj: Mat4) {
        let camera_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
        };
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::cast_slice(&[camera_uniform]),
        );
    }

    /// Prepares entity data for rendering. Must be called BEFORE the render pass.
    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        scene: &SceneDocument,
        selection: &[uuid::Uuid],
    ) {
        let mut model_uniforms = Vec::with_capacity(scene.entities.len().min(MAX_ENTITIES));

        for entity in scene.entities.iter().take(MAX_ENTITIES) {
            if !entity.enabled {
                continue;
            }

            // Build model matrix from transform
            let translation = Mat4::from_translation(entity.transform.position);
            let rotation = Mat4::from_quat(entity.transform.rotation);
            let scale = Mat4::from_scale(entity.transform.scale);
            let model_matrix = translation * rotation * scale;

            // Get color from material component or use default
            let color = if let Some(material_data) = entity.components.get("Material") {
                if let Some(color_arr) = material_data.get("color") {
                    if let Some(arr) = color_arr.as_array() {
                        let r = arr
                            .first()
                            .and_then(serde_json::Value::as_f64)
                            .unwrap_or(0.5) as f32;
                        let g = arr
                            .get(1)
                            .and_then(serde_json::Value::as_f64)
                            .unwrap_or(0.5) as f32;
                        let b = arr
                            .get(2)
                            .and_then(serde_json::Value::as_f64)
                            .unwrap_or(0.5) as f32;
                        let a = arr
                            .get(3)
                            .and_then(serde_json::Value::as_f64)
                            .unwrap_or(1.0) as f32;
                        [r, g, b, a]
                    } else {
                        [0.5, 0.5, 0.5, 1.0]
                    }
                } else {
                    [0.5, 0.5, 0.5, 1.0]
                }
            } else {
                // Default color - gray for entities without material
                [0.5, 0.5, 0.5, 1.0]
            };

            // Brighten selected entities
            let is_selected = selection.contains(&entity.id);
            let final_color = if is_selected {
                [
                    (color[0] * 1.3).min(1.0),
                    (color[1] * 1.3).min(1.0),
                    (color[2] * 1.3).min(1.0),
                    color[3],
                ]
            } else {
                color
            };

            model_uniforms.push(ModelUniform {
                model: model_matrix.to_cols_array_2d(),
                color: final_color,
                _padding: [0.0; 44],
            });
        }

        self.prepared_entity_count = model_uniforms.len();

        if !model_uniforms.is_empty() {
            queue.write_buffer(&self.model_buffer, 0, bytemuck::cast_slice(&model_uniforms));
        }
    }

    /// Renders all prepared entities. Must call `prepare()` before the render pass.
    pub fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        if self.prepared_entity_count == 0 {
            return;
        }

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
        render_pass.set_vertex_buffer(0, self.cube_vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.cube_index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        // Render each prepared entity with dynamic offset
        let uniform_size = std::mem::size_of::<ModelUniform>() as u32;
        for i in 0..self.prepared_entity_count {
            let offset = (i as u32) * uniform_size;
            render_pass.set_bind_group(1, &self.model_bind_group, &[offset]);
            render_pass.draw_indexed(0..self.cube_index_count, 0, 0..1);
        }
    }
}

/// Creates a unit cube mesh centered at origin.
fn create_cube_mesh() -> (Vec<EntityVertex>, Vec<u32>) {
    let positions = [
        [-0.5, -0.5, -0.5], // 0: left-bottom-back
        [0.5, -0.5, -0.5],  // 1: right-bottom-back
        [0.5, 0.5, -0.5],   // 2: right-top-back
        [-0.5, 0.5, -0.5],  // 3: left-top-back
        [-0.5, -0.5, 0.5],  // 4: left-bottom-front
        [0.5, -0.5, 0.5],   // 5: right-bottom-front
        [0.5, 0.5, 0.5],    // 6: right-top-front
        [-0.5, 0.5, 0.5],   // 7: left-top-front
    ];

    let mut vertices = Vec::with_capacity(24);

    // Front face (+Z)
    vertices.push(EntityVertex {
        position: positions[4],
        normal: [0.0, 0.0, 1.0],
    });
    vertices.push(EntityVertex {
        position: positions[5],
        normal: [0.0, 0.0, 1.0],
    });
    vertices.push(EntityVertex {
        position: positions[6],
        normal: [0.0, 0.0, 1.0],
    });
    vertices.push(EntityVertex {
        position: positions[7],
        normal: [0.0, 0.0, 1.0],
    });

    // Back face (-Z)
    vertices.push(EntityVertex {
        position: positions[1],
        normal: [0.0, 0.0, -1.0],
    });
    vertices.push(EntityVertex {
        position: positions[0],
        normal: [0.0, 0.0, -1.0],
    });
    vertices.push(EntityVertex {
        position: positions[3],
        normal: [0.0, 0.0, -1.0],
    });
    vertices.push(EntityVertex {
        position: positions[2],
        normal: [0.0, 0.0, -1.0],
    });

    // Right face (+X)
    vertices.push(EntityVertex {
        position: positions[5],
        normal: [1.0, 0.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[1],
        normal: [1.0, 0.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[2],
        normal: [1.0, 0.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[6],
        normal: [1.0, 0.0, 0.0],
    });

    // Left face (-X)
    vertices.push(EntityVertex {
        position: positions[0],
        normal: [-1.0, 0.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[4],
        normal: [-1.0, 0.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[7],
        normal: [-1.0, 0.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[3],
        normal: [-1.0, 0.0, 0.0],
    });

    // Top face (+Y)
    vertices.push(EntityVertex {
        position: positions[7],
        normal: [0.0, 1.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[6],
        normal: [0.0, 1.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[2],
        normal: [0.0, 1.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[3],
        normal: [0.0, 1.0, 0.0],
    });

    // Bottom face (-Y)
    vertices.push(EntityVertex {
        position: positions[0],
        normal: [0.0, -1.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[1],
        normal: [0.0, -1.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[5],
        normal: [0.0, -1.0, 0.0],
    });
    vertices.push(EntityVertex {
        position: positions[4],
        normal: [0.0, -1.0, 0.0],
    });

    // Generate indices (6 faces * 2 triangles * 3 vertices = 36 indices)
    let mut indices = Vec::with_capacity(36);
    for face in 0..6 {
        let base = face * 4;
        // First triangle
        indices.push(base);
        indices.push(base + 1);
        indices.push(base + 2);
        // Second triangle
        indices.push(base);
        indices.push(base + 2);
        indices.push(base + 3);
    }

    (vertices, indices)
}
