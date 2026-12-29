//! Draws one side of a probe: the sky first, then the still objects that are solid or have
//! holes, lit with the surface shader of the frame.
//!
//! The shader is that of the frame without the slots that read pictures of the camera
//! (contact shadows, ambient occlusion, the air). Its smooth surfaces mirror the probes as they
//! were before, so that a mirror in a room shows the room after the second drawing and not the
//! sky. Its lamps are all lamps of the scene (`ALL_LAMPS`): the lists of the camera's blocks do
//! not cover what a probe sees.

use glam::{Mat4, Vec3};
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Queue, RenderPipeline, Sampler};

use super::maps::{ProbeMaps, DEPTH_FORMAT};
use super::ProbePlace;
use crate::culling::Frustum;
use crate::objects::{
    create_objects_layout, DrawObject, Drawing, ObjectPipelines, ObjectShaders, ObjectTable,
    SurfaceKind, Viewer,
};
use crate::pass::{
    surface_groups, KeptBindGroups, LightBuffers, NodeError, PassResources, SurfaceLayouts,
    SurfaceSamplers,
};
use crate::pbr::{
    camera_bind_group, create_camera_bind_group_layout, create_fog_bind_group_layout,
    create_ibl_bind_group_layout, create_lighting_bind_group_layout,
    create_material_texture_bind_group, create_material_texture_bind_group_layout,
    create_shadow_bind_group_layout, CameraUniformPbr, SurfaceEntry, SurfaceShader,
};
use crate::shader;
use crate::sky::MAP_FORMAT;
use crate::texture_utils::DefaultTextures;
use crate::timing::TimedEncoder;
use crate::vertex::Vertex;
use crate::work::{CountedDevice, CountedQueue};

/// The nearest and the farthest distance that a probe sees, in metres.
const NEAR: f32 = 0.02;
const FAR: f32 = 5000.0;
/// Bytes of a lamp in the buffer of lamps (`LampUniform`).
const LAMP_BYTES: u64 = 64;

/// The directions of the sides of a cube, as `direction_at` of `cube_filter.wgsl` has them:
/// towards the side, up on it, and to the right on it.
const SIDES: [[Vec3; 3]; 6] = [
    [Vec3::X, Vec3::Y, Vec3::NEG_Z],
    [Vec3::NEG_X, Vec3::Y, Vec3::Z],
    [Vec3::Y, Vec3::NEG_Z, Vec3::X],
    [Vec3::NEG_Y, Vec3::Z, Vec3::X],
    [Vec3::Z, Vec3::Y, Vec3::X],
    [Vec3::NEG_Z, Vec3::Y, Vec3::NEG_X],
];

/// From the world to the picture of a side `side` seen from `center`.
///
/// The faces of a cube map are seen from inside, with the right and up of the map: a view that
/// is mirrored against that of a camera. Triangles that face the probe therefore turn
/// clockwise in the picture.
pub(crate) fn side_matrices(center: Vec3, side: usize) -> (Mat4, Mat4) {
    let [forward, up, right] = SIDES[side];
    let row = |axis: Vec3| axis.extend(-axis.dot(center));
    let view = Mat4::from_cols(row(right), row(up), row(-forward), glam::Vec4::W).transpose();
    let projection =
        glam::camera::rh::proj::directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, NEAR, FAR);
    (view, projection)
}

/// The layouts of the groups that the capture binds.
struct Layouts {
    camera: BindGroupLayout,
    lighting: BindGroupLayout,
    shadows: BindGroupLayout,
    effects: BindGroupLayout,
}

/// The pipelines and buffers that draw a side.
pub(crate) struct Capture {
    shader: SurfaceShader,
    layouts: Layouts,
    pipelines: ObjectPipelines,
    source: SideSource,
    camera: Buffer,
    /// The lamps in order, as the list of every block: `ALL_LAMPS` reads the first ones.
    lamp_list: Buffer,
    untextured: BindGroup,
    shadow_sampler: Sampler,
    probe_sampler: Sampler,
}

impl Capture {
    /// The capture for a frame whose surfaces are drawn with `frame`.
    pub fn new(device: &Device, queue: &Queue, frame: SurfaceShader) -> Self {
        Self::with_entry(device, queue, frame, "fs_solid")
    }

    /// The mirrored camera clips all fragments below the water plane.
    pub(crate) fn for_water(device: &Device, queue: &Queue, frame: SurfaceShader) -> Self {
        Self::with_entry(device, queue, frame, "fs_above_water")
    }

    fn with_entry(
        device: &Device,
        queue: &Queue,
        frame: SurfaceShader,
        entry: &'static str,
    ) -> Self {
        // What the frame found for the pixels of its camera does not fit those of this one.
        let shader = SurfaceShader {
            ray_shadows: false,
            contact_shadows: false,
            occlusion: false,
            air: false,
            lit_air: false,
            ..frame
        };
        let layouts = Layouts {
            camera: create_camera_bind_group_layout(device, "Reflection Probe Camera"),
            lighting: create_lighting_bind_group_layout(device, "Reflection Probe Lighting"),
            shadows: create_shadow_bind_group_layout(device, "Reflection Probe Shadows", shader),
            effects: create_fog_bind_group_layout(device, "Reflection Probe Effects", shader),
        };
        let material = create_material_texture_bind_group_layout(device, "Reflection Probe");
        let source = SideSource::new(device, shader, &layouts, &material, entry);
        let default_textures = DefaultTextures::new(device, queue);
        let untextured = create_material_texture_bind_group(
            device,
            &material,
            &default_textures.material_views(),
            "Reflection Probe Material",
        );
        let camera = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Reflection Probe Camera"),
            size: std::mem::size_of::<CameraUniformPbr>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Reflection Probe Shadows"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            shader,
            layouts,
            pipelines: ObjectPipelines::new(|drawing| source.create(device, drawing)),
            source,
            camera,
            lamp_list: lamp_list(device, 1),
            untextured,
            shadow_sampler,
            probe_sampler: default_textures.sampler.clone(),
        }
    }

    /// Draws the still objects that are solid or have holes into the side `side` of the drawn
    /// cube, over the sky that is there.
    pub fn draw(
        &mut self,
        ctx: (&Device, &Queue, &mut KeptBindGroups),
        encoder: &mut wgpu::CommandEncoder,
        resources: &PassResources,
        (maps, place, side): (&ProbeMaps, &ProbePlace, usize),
        table: &ObjectTable,
    ) -> Result<(), NodeError> {
        let (device, queue, bind_groups) = ctx;
        let (view, projection) = side_matrices(place.center, side);
        let frustum = Frustum::from_view_proj(&(projection * view));
        let sees = |object: &DrawObject| {
            !object.moving
                && object.kind != SurfaceKind::Transparent
                && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
        };
        let viewer = Viewer::Place {
            eye: place.center,
            focal: 1.0,
        };
        let list = table.list_for(queue, Some(place.center), viewer, sees);
        let mut pass = begin_capture(
            encoder,
            &maps.sides[side],
            &maps.depth,
            wgpu::LoadOp::Load,
            wgpu::StoreOp::Discard,
        );
        let camera = CameraUniformPbr::from_matrices(view, projection, place.center);
        self.draw_list(
            (device, queue, bind_groups),
            resources,
            table,
            &list,
            camera,
            &mut pass,
        )
    }

    /// Draw a reflected view with its own camera and visibility, reading the main view's lights.
    pub(crate) fn draw_list(
        &mut self,
        ctx: (&Device, &Queue, &mut KeptBindGroups),
        resources: &PassResources,
        table: &ObjectTable,
        list: &crate::objects::DrawList,
        mut camera: CameraUniformPbr,
        pass: &mut wgpu::RenderPass<'_>,
    ) -> Result<(), NodeError> {
        let (device, queue, bind_groups) = ctx;
        camera.camera_position[3] = 0.0;
        camera.exposure[0] = resources.reflection_probes.exposure;
        queue.upload_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        let light = resources.light_buffers()?;
        let groups = self.groups(device, bind_groups, resources, &light)?;

        for (index, group) in groups.iter().enumerate() {
            if let Some(group) = group {
                pass.set_bind_group(index as u32, group, &[]);
            }
        }
        if let Some(ibl) = resources.ibl_bind_group() {
            pass.set_bind_group(5, ibl.as_ref(), &[]);
        }
        let material = Some((4, &self.untextured));
        table.draw(pass, list, 2, material, |object| {
            self.pipelines
                .choose(object, |drawing| self.source.create(device, drawing))
        });
        Ok(())
    }

    /// Groups 0, 1, 3 and 6 at their numbers.
    fn groups(
        &mut self,
        device: &Device,
        bind_groups: &mut KeptBindGroups,
        resources: &PassResources,
        light: &LightBuffers,
    ) -> Result<[Option<BindGroup>; 7], NodeError> {
        let lamps = light.lamps.size() / LAMP_BYTES;
        if self.lamp_list.size() / 4 < lamps {
            self.lamp_list = lamp_list(device, lamps);
        }
        let camera = camera_bind_group(bind_groups, &self.layouts.camera, &self.camera, "Probe");
        let lighting = bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Reflection Probe Lighting"),
            layout: &self.layouts.lighting,
            entries: &[
                entry(0, &light.lighting),
                entry(1, &light.lamps),
                entry(2, &self.lamp_list),
            ],
        });
        let [shadows, effects] = surface_groups(
            bind_groups,
            self.shader,
            &SurfaceLayouts {
                shadows: &self.layouts.shadows,
                effects: &self.layouts.effects,
            },
            &SurfaceSamplers {
                shadow: &self.shadow_sampler,
                probes: &self.probe_sampler,
            },
            resources,
        )?;
        Ok([
            Some(camera),
            Some(lighting),
            None,
            Some(shadows),
            None,
            None,
            Some(effects),
        ])
    }
}

/// Colour and cleared depth for a reflected view. Water reads the captured depth in its lookup.
pub(crate) fn begin_capture<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    color_load: wgpu::LoadOp<wgpu::Color>,
    depth_store: wgpu::StoreOp,
) -> wgpu::RenderPass<'a> {
    encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Reflection Probe Side"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            resolve_target: None,
            ops: wgpu::Operations {
                load: color_load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: depth_store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn entry(binding: u32, buffer: &Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

/// The numbers 0 to `lamps` - 1, as a list of lamps.
fn lamp_list(device: &Device, lamps: u64) -> Buffer {
    let numbers: Vec<u32> = (0..lamps.max(1) as u32).collect();
    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Reflection Probe Lamps"),
        contents: bytemuck::cast_slice(&numbers),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

/// What all pipelines of a side have in common.
struct SideSource {
    shader: SurfaceShader,
    shaders: ObjectShaders,
    layout: wgpu::PipelineLayout,
    entry: &'static str,
}

impl SideSource {
    fn new(
        device: &Device,
        shader: SurfaceShader,
        layouts: &Layouts,
        material: &BindGroupLayout,
        entry: &'static str,
    ) -> Self {
        let objects = create_objects_layout(device);
        let ibl = create_ibl_bind_group_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Reflection Probe Side"),
            bind_group_layouts: &[
                Some(&layouts.camera),
                Some(&layouts.lighting),
                Some(&objects),
                Some(&layouts.shadows),
                Some(material),
                Some(&ibl),
                Some(&layouts.effects),
            ],
            immediate_size: 0,
        });
        Self {
            shader,
            shaders: ObjectShaders::default(),
            layout,
            entry,
        }
    }

    /// The pipeline that draws objects into a side.
    fn create(&self, device: &Device, drawing: Drawing) -> RenderPipeline {
        let module = self.shaders.get(drawing, || {
            let entry = SurfaceEntry::objects(drawing.hides_repeats);
            let source = self.shader.source(entry);
            shader::create_shader_module(device, &source, "Reflection Probe Side")
        });
        let constants = [
            ("ALL_LAMPS", 1.0),
            ("WHOLE_LEVELS", 1.0),
            ("FOG_FROM_WATER", f64::from(self.entry == "fs_above_water")),
        ];
        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Reflection Probe Side"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                buffers: &Vertex::with_second_coordinates(),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(self.entry),
                targets: &[Some(MAP_FORMAT.into())],
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                front_face: wgpu::FrontFace::Cw,
                cull_mode: (!drawing.double_sided).then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The direction that `direction_at` of `cube_filter.wgsl` gives a place on a side.
    fn direction_at(place: glam::Vec2, side: usize) -> Vec3 {
        let [forward, up, right] = SIDES[side];
        (forward + up * place.y + right * place.x).normalize()
    }

    #[test]
    fn a_side_shows_each_direction_where_the_cube_map_keeps_it() {
        let center = Vec3::new(1.0, 2.0, -3.0);
        for side in 0..6 {
            let (view, projection) = side_matrices(center, side);
            for place in [glam::Vec2::ZERO, glam::Vec2::new(0.5, -0.25)] {
                let point = center + direction_at(place, side) * 4.0;
                let found = (projection * view).project_point3(point);
                assert!(found.truncate().abs_diff_eq(place, 1e-4), "{side}: {found}");
                assert!((0.0..1.0).contains(&found.z), "{side}: {found}");
            }
        }
    }

    #[test]
    fn the_sides_are_those_of_the_shader() {
        let source = include_str!("../shaders/cube_filter.wgsl");
        let expected = [
            "case 0u: { direction = vec3<f32>(1.0, place.y, -place.x); }",
            "case 1u: { direction = vec3<f32>(-1.0, place.y, place.x); }",
            "case 2u: { direction = vec3<f32>(place.x, 1.0, -place.y); }",
            "case 3u: { direction = vec3<f32>(place.x, -1.0, place.y); }",
            "case 4u: { direction = vec3<f32>(place.x, place.y, 1.0); }",
        ];
        for line in expected {
            assert!(source.contains(line), "{line}");
        }
        let place = glam::Vec2::new(0.3, 0.7);
        let checks = [
            (0, Vec3::new(1.0, place.y, -place.x)),
            (1, Vec3::new(-1.0, place.y, place.x)),
            (2, Vec3::new(place.x, 1.0, -place.y)),
            (3, Vec3::new(place.x, -1.0, place.y)),
            (4, Vec3::new(place.x, place.y, 1.0)),
            (5, Vec3::new(-place.x, place.y, -1.0)),
        ];
        for (side, expected) in checks {
            assert!(direction_at(place, side).abs_diff_eq(expected.normalize(), 1e-6));
        }
    }
}
