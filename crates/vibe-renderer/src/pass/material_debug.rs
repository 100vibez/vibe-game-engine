//! Base colours and triangle edges with the camera's lists (REQ-RND-082/083).
use super::kept_bind_groups::KeptBindGroups;
use super::{Node, NodeContext, NodeError, PassResources, HDR_FORMAT};
use crate::objects::{create_objects_layout, DrawObject};
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::texture_utils::DefaultTextures;
use crate::timing::TimedEncoder;
use crate::vertex::Vertex;
use crate::work::CountedDevice;
use crate::{shader, Transparent};
use wgpu::{BindGroup, BindGroupLayout, Device, RenderPipeline, TextureFormat, TextureView};

// wireframe.wgsl reads the vertex as twelve floats.
const _: () = assert!(size_of::<Vertex>() == 48);

pub(crate) struct MaterialDebug {
    camera: BindGroupLayout,
    fallback: BindGroup,
    solid: Faces,
    blended: Faces,
    wire: Option<Wire>,
}

struct Wire {
    limit: u64,
    warning: std::sync::Once,
    layout: BindGroupLayout,
    faces: Faces,
    under: TextureView,
}

struct Faces {
    front: RenderPipeline,
    both: RenderPipeline,
}

#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Solid,
    Blended,
    Edges,
}

struct Setup<'a> {
    device: &'a Device,
    shader: &'a wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    depth: TextureFormat,
}

impl Setup<'_> {
    fn faces(&self, layer: Layer) -> Faces {
        Faces {
            front: self.make(layer, Some(wgpu::Face::Back)),
            both: self.make(layer, None),
        }
    }

    fn make(&self, layer: Layer, cull_mode: Option<wgpu::Face>) -> RenderPipeline {
        let edges = layer == Layer::Edges;
        let buffers = Vertex::with_second_coordinates();
        let blend = (layer == Layer::Blended).then_some(wgpu::BlendState::ALPHA_BLENDING);
        let color = wgpu::ColorTargetState {
            format: HDR_FORMAT,
            blend,
            write_mask: wgpu::ColorWrites::ALL,
        };
        self.device
            .make_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Material view"),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: self.shader,
                    entry_point: Some(if edges { "vs_corner" } else { "vs_main" }),
                    buffers: if edges { &[] } else { &buffers },
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: self.shader,
                    entry_point: Some(if edges { "fs_edge" } else { "fs_color" }),
                    targets: &[Some(color)],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: self.depth,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
    }
}

impl Faces {
    fn choose(&self, object: &DrawObject) -> &RenderPipeline {
        if object.double_sided {
            &self.both
        } else {
            &self.front
        }
    }
}

fn binding(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

impl MaterialDebug {
    pub(crate) fn new(
        device: &Device,
        queue: &wgpu::Queue,
        depth: TextureFormat,
        size: (u32, u32),
        edges: bool,
    ) -> Self {
        let camera = camera_layout(device);
        let objects = create_objects_layout(device);
        let textures = create_material_texture_bind_group_layout(device, "Material colours");
        let blank = DefaultTextures::new(device, queue);
        let fallback = create_material_texture_bind_group(
            device,
            &textures,
            &blank.material_views(),
            "Untextured colour",
        );
        let layout = |last: &BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Material view"),
                bind_group_layouts: &[Some(&camera), Some(&objects), Some(last)],
                immediate_size: 0,
            })
        };
        let shader = &material_shader(device, edges);
        let setup = Setup {
            device,
            shader,
            layout: layout(&textures),
            depth,
        };
        let wire = edges.then(|| {
            let group = wire_layout(device);
            let edge = Setup {
                layout: layout(&group),
                ..setup
            };
            Wire {
                limit: u64::from(device.limits().max_storage_buffer_binding_size),
                warning: std::sync::Once::new(),
                layout: group,
                faces: edge.faces(Layer::Edges),
                under: underlay(device, size),
            }
        });
        Self {
            camera,
            fallback,
            solid: setup.faces(Layer::Solid),
            blended: setup.faces(Layer::Blended),
            wire,
        }
    }
}

fn camera_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Material camera"),
        entries: &[binding(
            0,
            wgpu::ShaderStages::VERTEX_FRAGMENT,
            buffer(wgpu::BufferBindingType::Uniform),
        )],
    })
}

fn material_shader(device: &Device, edges: bool) -> wgpu::ShaderModule {
    let mut source = format!(
        "{}{}\n{}",
        shader::material_reads(false),
        shader::gbuffer(false, false, false),
        shader_file!("material_debug.wgsl")
    );
    if edges {
        source.push_str(&shader_file!("wireframe.wgsl"));
    }
    shader::create_material_shader(device, &source, "Material view")
}

fn wire_layout(device: &Device) -> BindGroupLayout {
    let storage = buffer(wgpu::BufferBindingType::Storage { read_only: true });
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Wireframe geometry"),
        entries: &[
            binding(0, wgpu::ShaderStages::VERTEX, storage),
            binding(1, wgpu::ShaderStages::VERTEX, storage),
            binding(2, wgpu::ShaderStages::FRAGMENT, texture),
        ],
    })
}

fn underlay(device: &Device, (width, height): (u32, u32)) -> TextureView {
    device
        .make_texture(&wgpu::TextureDescriptor {
            label: Some("Colours behind the edges"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

fn draw<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    hdr: &TextureView,
    depth: &TextureView,
    clear: bool,
) -> wgpu::RenderPass<'a> {
    let background = wgpu::Color {
        r: 0.125,
        g: 0.125,
        b: 0.125,
        a: 1.0,
    };
    let load = if clear {
        wgpu::LoadOp::Clear(background)
    } else {
        wgpu::LoadOp::Load
    };
    encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Material view"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: hdr,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: None,
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

impl Node for MaterialDebug {
    fn name(&self) -> &'static str {
        if self.wire.is_some() {
            "wireframe_debug"
        } else {
            "unlit_debug"
        }
    }
    fn run(&self, ctx: &mut NodeContext<'_>, r: &PassResources) -> Result<(), NodeError> {
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let hdr = r.targets.hdr.as_deref().ok_or_else(|| missing("hdr"))?;
        let depth = r.targets.depth.as_deref().ok_or_else(|| missing("depth"))?;
        let camera = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Material view"),
            layout: &self.camera,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: r.view()?.camera.as_entire_binding(),
            }],
        });
        let table = r.object_table()?;
        let lists = &r.camera_lists;
        let mut pass = draw(ctx.encoder, hdr, depth, true);
        pass.set_bind_group(0, &camera, &[]);
        let material = Some((2, &self.fallback));
        if r.settings.draws_solid() {
            for list in [&lists.opaque, &lists.masked] {
                table.draw(&mut pass, list, 1, material, |obj| self.solid.choose(obj));
            }
        }
        if r.settings.config.transparent == Transparent::SortedBlended {
            table.draw(&mut pass, &lists.transparent, 1, material, |obj| {
                self.blended.choose(obj)
            });
        }
        drop(pass);
        if let Some(wire) = &self.wire {
            wire.draw(ctx, r, &camera, hdr, depth, &table);
        }
        Ok(())
    }
}

impl Wire {
    fn bind(
        &self,
        groups: &mut KeptBindGroups,
        vertices: &wgpu::Buffer,
        indices: &wgpu::Buffer,
    ) -> Option<BindGroup> {
        if vertices.size() > self.limit || indices.size() > self.limit {
            self.warning.call_once(|| {
                log::warn!(
                    "Wireframe skips edges above the {} byte binding limit",
                    self.limit
                );
            });
            return None;
        }
        Some(groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Mesh corners"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: vertices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: indices.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.under),
                },
            ],
        }))
    }

    fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        r: &PassResources,
        camera: &BindGroup,
        hdr: &TextureView,
        depth: &TextureView,
        table: &crate::objects::ObjectTable,
    ) {
        let under = self.under.texture();
        ctx.encoder.copy_texture_to_texture(
            hdr.texture().as_image_copy(),
            under.as_image_copy(),
            under.size(),
        );
        // Keep every resident mesh ready, even while the camera faces away.
        let mut groups = std::collections::HashMap::new();
        for obj in table.objects() {
            groups.entry(buffers(obj)).or_insert_with(|| {
                self.bind(ctx.bind_groups, &obj.vertex_buffer, &obj.index_buffer)
            });
        }
        let mut pass = draw(ctx.encoder, hdr, depth, false);
        pass.set_bind_group(0, camera, &[]);
        let lists = &r.camera_lists;
        let solid = [&lists.opaque, &lists.masked]
            .into_iter()
            .filter(|_| r.settings.draws_solid());
        let transparent = (r.settings.config.transparent == Transparent::SortedBlended)
            .then_some(&lists.transparent);
        for list in solid.chain(transparent) {
            table.draw_corners(
                &mut pass,
                list,
                |obj| self.faces.choose(obj),
                |obj| groups[&buffers(obj)].clone(),
            );
        }
    }
}

fn buffers(obj: &DrawObject) -> (*const wgpu::Buffer, *const wgpu::Buffer) {
    (
        std::sync::Arc::as_ptr(&obj.vertex_buffer),
        std::sync::Arc::as_ptr(&obj.index_buffer),
    )
}

#[test]
fn req_rnd_083_skip_oversized_edge_buffers() {
    crate::test_gpu::keep_driver_loaded();
    let instance = crate::RenderContext::instance().unwrap_or_else(|error| panic!("{error}"));
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        assert!(std::env::var_os("VIBE_REQUIRE_GPU").is_none(), "no adapter");
        return;
    };
    let descriptor = wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits {
            max_storage_buffer_binding_size: 65536,
            ..Default::default()
        },
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).expect("device");
    let view = MaterialDebug::new(&device, &queue, TextureFormat::Depth32Float, (8, 8), true);
    let wire = view.wire.expect("edge pass");
    assert_eq!(wire.limit, 65536);
    let buffer = |size| {
        device.make_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        })
    };
    let full = buffer(65536);
    let large = buffer(65540);
    let mut groups = KeptBindGroups::new(&device);
    assert!(wire.bind(&mut groups, &full, &full).is_some());
    assert!(wire.bind(&mut groups, &large, &full).is_none());
    assert!(wire.bind(&mut groups, &full, &large).is_none());
}
