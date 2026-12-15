//! What the resolve pass knows of the light that the surfaces mirrored where no ray hits: the
//! prefiltered sky, the reflection probes, and the depth that tells where a pixel is (group 4).

use wgpu::{BindGroupLayout, Buffer, Device, Sampler, TextureView};

use crate::pass::KeptBindGroups;
use crate::reflection_probes::{ProbesUniform, Reflections};
use crate::work::CountedDevice;

/// The layout of group 4: the prefiltered sky (0) and its sampler (1), the boxes of the probes
/// (2), their cubes (3) and sampler (4), and the depth of the picture (5).
pub(super) fn layout(device: &Device) -> BindGroupLayout {
    use wgpu::BindingType::{Buffer as Uniform, Sampler as Filter, Texture};
    use wgpu::TextureViewDimension::{Cube, CubeArray, D2};
    let filtered = wgpu::TextureSampleType::Float { filterable: true };
    let texture = |sample_type, view_dimension| Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let sampler = Filter(wgpu::SamplerBindingType::Filtering);
    let uniform = Uniform {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let types = [
        texture(filtered, Cube),
        sampler,
        uniform,
        texture(filtered, CubeArray),
        sampler,
        texture(wgpu::TextureSampleType::Depth, D2),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("SSR Resolve Surroundings Layout"),
        entries: &entries,
    })
}

/// No probes: none to read, and an empty cube in place of theirs.
pub(super) struct NoProbes {
    boxes: Buffer,
    maps: TextureView,
    sampler: Sampler,
}

impl NoProbes {
    pub(super) fn new(device: &Device) -> Self {
        let boxes = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("SSR Resolve No Probes"),
            contents: bytemuck::bytes_of(&ProbesUniform::of(&[])),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let maps = device
            .make_texture(&wgpu::TextureDescriptor {
                label: Some("SSR Resolve No Probes"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 6,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::CubeArray),
            })
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::CubeArray),
                ..Default::default()
            });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        Self {
            boxes,
            maps,
            sampler,
        }
    }
}

/// What group 4 holds.
pub(crate) struct Surroundings<'a> {
    /// The prefiltered sky, and its sampler.
    pub sky: (&'a TextureView, &'a Sampler),
    /// The reflection probes, if the frame has them.
    pub probes: Option<&'a Reflections>,
    /// The depth of the picture.
    pub depth: &'a TextureView,
}

/// Group 4 for `surroundings`, with `none` where the frame has no probes.
pub(super) fn bind_group(
    groups: &mut KeptBindGroups,
    layout: &BindGroupLayout,
    surroundings: &Surroundings<'_>,
    none: &NoProbes,
) -> wgpu::BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    let (boxes, maps, sampler) = match surroundings.probes {
        Some(probes) => (&*probes.boxes, &*probes.maps, &*probes.sampler),
        None => (&none.boxes, &none.maps, &none.sampler),
    };
    let resources = [
        TextureView(surroundings.sky.0),
        Sampler(surroundings.sky.1),
        boxes.as_entire_binding(),
        TextureView(maps),
        Sampler(sampler),
        TextureView(surroundings.depth),
    ];
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    groups.get(&wgpu::BindGroupDescriptor {
        label: Some("SSR Resolve Surroundings"),
        layout,
        entries: &entries,
    })
}
