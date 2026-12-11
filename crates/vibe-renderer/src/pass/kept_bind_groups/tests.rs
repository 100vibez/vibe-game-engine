//! What a pass gets again, and what it does not keep (REQ-RND-035). Skipped without a GPU.

use super::*;
use crate::pass::test_device;
use crate::work::WorkCounter;

/// A layout with a texture at binding 0 and a uniform buffer at binding 1.
fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            entry(
                0,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                1,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    })
}

fn picture(device: &Device, size: u32) -> TextureView {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A pass with one picture and a buffer that holds the parameters of two draws.
struct Pass {
    layout: BindGroupLayout,
    params: Buffer,
    groups: KeptBindGroups,
    counter: WorkCounter,
}

impl Pass {
    const PART: u64 = 256;

    fn new(device: &Device) -> Self {
        Self {
            layout: layout(device),
            params: device.make_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 2 * Self::PART,
                usage: wgpu::BufferUsages::UNIFORM,
                mapped_at_creation: false,
            }),
            groups: KeptBindGroups::new(device),
            counter: WorkCounter::new(),
        }
    }

    /// One run that asks for the group of each picture and part of the buffer. Returns the
    /// groups, and how many were made.
    fn run(&mut self, asked: &[(&TextureView, u64)]) -> (Vec<BindGroup>, u64) {
        let frame = self.counter.frame();
        let mut ask = |&(view, part): &(&TextureView, u64)| {
            self.groups.get(&BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.params,
                            offset: part * Self::PART,
                            size: BufferSize::new(Self::PART),
                        }),
                    },
                ],
            })
        };
        let groups = asked.iter().map(&mut ask).collect();
        self.groups.end_run();
        drop(frame);
        (groups, self.counter.last_frame().bind_groups)
    }
}

#[test]
fn the_same_objects_give_the_same_group_in_any_order() {
    let Some(device) = test_device() else {
        return;
    };
    let mut pass = Pass::new(&device);
    let (a, b) = (picture(&device, 4), picture(&device, 4));
    let (first, made) = pass.run(&[(&a, 0), (&b, 0), (&b, 1)]);
    assert_eq!(made, 3, "another picture, and another part of the buffer");
    assert_eq!(pass.run(&[(&a, 0), (&b, 0), (&b, 1)]), (first.clone(), 0));
    let turned = vec![first[2].clone(), first[0].clone(), first[1].clone()];
    assert_eq!(pass.run(&[(&b, 1), (&a, 0), (&b, 0)]), (turned, 0));
    // Twice in one run is the same group.
    let (twice, made) = pass.run(&[(&a, 0), (&a, 0)]);
    assert_eq!((&twice[0], &twice[1], made), (&first[0], &first[0], 0));
}

#[test]
fn another_texture_gets_another_group_also_when_it_looks_the_same() {
    let Some(device) = test_device() else {
        return;
    };
    let mut pass = Pass::new(&device);
    let (a, b) = (picture(&device, 4), picture(&device, 4));
    let (first, _) = pass.run(&[(&a, 0)]);
    let (second, made) = pass.run(&[(&b, 0)]);
    assert_eq!(made, 1);
    assert_ne!(first, second);
}

#[test]
fn a_run_drops_what_it_did_not_ask_for() {
    let Some(device) = test_device() else {
        return;
    };
    let mut pass = Pass::new(&device);
    // A new texture in every run, as after a resize in every frame.
    for size in 1..10 {
        let picture = picture(&device, size);
        pass.run(&[(&picture, 0), (&picture, 1)]);
        assert_eq!(pass.groups.kept.len(), 2);
    }
    pass.run(&[]);
    assert!(pass.groups.kept.is_empty());
}
