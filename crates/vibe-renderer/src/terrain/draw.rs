//! The pipelines that draw a terrain in the passes of a frame.

use wgpu::{BindGroupLayout, ColorTargetState, Device, RenderPipeline, TextureFormat};

use super::gpu::{terrain_layout, TerrainOnGpu};
use crate::work::CountedDevice;

/// The shader of the ground in the G-buffer pass, for a frame that is lit afterwards or not,
/// with clear coats or without: the second picture is filled as for other surfaces
/// (ADR-0223).
fn gbuffer_source(deferred: bool, coats: bool) -> String {
    let reflectance = match (deferred, coats) {
        (_, false) => shader_file!("gbuffer_f0.wgsl"),
        (true, true) => shader_file!("gbuffer_coat.wgsl"),
        (false, true) => shader_file!("gbuffer_share.wgsl"),
    };
    [
        shader_file!("terrain.wgsl"),
        shader_file!("terrain_gbuffer.wgsl"),
        shader_file!("octahedral.wgsl"),
        shader_file!("environment_brdf.wgsl"),
        reflectance,
    ]
    .concat()
}

fn shadow_source() -> String {
    [
        shader_file!("terrain.wgsl"),
        shader_file!("terrain_shadow.wgsl"),
    ]
    .concat()
}

/// What the pipelines of the ground differ in.
struct Kind<'a> {
    label: &'static str,
    source: String,
    /// The layout of the first group: the camera, or the matrix of a light.
    first: &'a BindGroupLayout,
    /// The entry points: of the corners, and of the pixels if they have a shader.
    entries: (&'static str, Option<&'static str>),
    targets: &'a [Option<ColorTargetState>],
    depth_format: TextureFormat,
    unclipped_depth: bool,
}

fn pipeline(device: &Device, kind: &Kind<'_>) -> RenderPipeline {
    let shader = crate::shader::create_shader_module(device, &kind.source, kind.label);
    let terrain = terrain_layout(device);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(kind.label),
        bind_group_layouts: &[Some(kind.first), Some(&terrain)],
        immediate_size: 0,
    });
    let fragment = kind.entries.1.map(|entry| wgpu::FragmentState {
        module: &shader,
        entry_point: Some(entry),
        targets: kind.targets,
        compilation_options: Default::default(),
    });
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(kind.entries.0),
            buffers: &[Some(TerrainOnGpu::piece_layout())],
            compilation_options: Default::default(),
        },
        fragment,
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            // The ground is drawn from both sides: under a lip of a coarse triangle the eye
            // sees ground and not through it.
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: kind.unclipped_depth,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: kind.depth_format,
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

/// The pipeline of the ground in the G-buffer pass, with the layout of the camera and the
/// pictures of that pass.
pub(crate) fn gbuffer_pipeline(
    device: &Device,
    camera: &BindGroupLayout,
    targets: &[Option<ColorTargetState>],
    depth_format: TextureFormat,
    (deferred, coats): (bool, bool),
) -> RenderPipeline {
    let kind = Kind {
        label: "Terrain GBuffer",
        source: gbuffer_source(deferred, coats),
        first: camera,
        entries: ("vs_main", Some("fs_main")),
        targets,
        depth_format,
        unclipped_depth: false,
    };
    pipeline(device, &kind)
}

/// The pipeline of the ground in a map of shadows, with the layout of the light's matrix.
/// With `cut`, the ground under a road is left out, as in the picture.
pub(crate) fn shadow_pipeline(
    device: &Device,
    light: &BindGroupLayout,
    depth_format: TextureFormat,
    (unclipped_depth, cut): (bool, bool),
) -> RenderPipeline {
    let kind = Kind {
        label: "Terrain Shadow",
        source: shadow_source(),
        first: light,
        entries: if cut {
            ("vs_cut", Some("fs_cut"))
        } else {
            ("vs_main", None)
        },
        targets: &[],
        depth_format,
        unclipped_depth,
    };
    pipeline(device, &kind)
}

#[cfg(test)]
mod tests {
    use wgpu::naga::{front::wgsl, valid};

    // Without a GPU, as the passes put the shaders together.
    #[test]
    fn req_rnd_161_every_shader_of_the_ground_is_valid() {
        let frames = [(false, false), (true, false), (false, true), (true, true)];
        let gbuffer = frames.map(|(deferred, coats)| super::gbuffer_source(deferred, coats));
        let others = [super::shadow_source()];
        for source in gbuffer.iter().chain(&others) {
            let module = wgsl::parse_str(source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
            let mut validator = valid::Validator::new(Default::default(), Default::default());
            let checked = validator.validate(&module);
            assert!(checked.is_ok(), "{checked:?}");
        }
    }
}
