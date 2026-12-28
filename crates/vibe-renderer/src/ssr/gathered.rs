//! What the rays of the reflections on the screen brought back, as a picture of its own with
//! smaller sizes (REQ-RND-153, #1318).
//!
//! The search answers hit or no hit along the mirror direction of one normal. The light of a
//! hit was read as wide as the cone of the surface's lobe (REQ-RND-079), but the answer
//! itself was mixed over the four nearest rays at most: the border between a reflection from
//! the screen and the reflection of the sky was one or two pixels wide at every roughness.
//! On a flat surface that is a sharp outline in a blurred image, and on a curved or bumpy one
//! torn islands.
//!
//! This picture has one pixel for each ray: the light it brought back times its confidence,
//! the confidence, the length of the ray on the screen, whether a ray was sent, and how far
//! from the camera it left. Its smaller sizes are the means over the rays around a pixel,
//! each the mean of the four pixels that it covers, with the distances between which those
//! rays left, and the resolve reads the size whose pixels are as wide as the cone, of the
//! pixels that lie in its own surface (`docs/decisions/ADR-0224-what-the-rays-brought-back-is-read-as-wide-as-the-cone.md`).

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, Buffer, Device, Queue, RenderPipeline, Sampler, TextureView};

use super::mirror::Mirror;
use super::scene_mips::level_count;
use crate::pass::KeptBindGroups;
use crate::shader;
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedPass, CountedQueue};
use crate::HDR_FORMAT;

/// The formats of the two parts of the picture: the light with the confidence, and the
/// lengths of the rays with where a ray was sent and between which distances from the
/// camera. A distance in 16 bits is right to one part in 2,048, and the resolve allows
/// that much (`ROUNDED` in `ssr_resolve.wgsl`).
const FORMATS: [wgpu::TextureFormat; 2] = [HDR_FORMAT, wgpu::TextureFormat::Rgba16Float];

/// What the shader of the first size is told.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GatherParams {
    /// The size of the whole picture, in pixels.
    screen_size: [f32; 2],
    /// Which pixel of a block was traced. See [`super::SsrParams::traced_pixel`].
    traced_pixel: [u32; 2],
    /// The four numbers of the inverse of the projection that turn a depth into a distance
    /// from the camera. See [`Brought::inverse_projection`].
    to_view: [f32; 4],
}

impl GatherParams {
    /// What the shader is told for these inputs.
    fn of(brought: &Brought<'_>) -> Self {
        let inverse = brought.inverse_projection;
        let (z, w) = (inverse.z_axis, inverse.w_axis);
        Self {
            screen_size: [brought.screen_size.0 as f32, brought.screen_size.1 as f32],
            traced_pixel: brought.traced_pixel,
            to_view: [z.z, w.z, z.w, w.w],
        }
    }
}

/// What the first size is made from.
pub(crate) struct Brought<'a> {
    /// Where each ray hit, from the search.
    pub hit_uv: &'a TextureView,
    /// The confidence of each ray, from the search.
    pub mask: &'a TextureView,
    /// The roughness of the surfaces.
    pub roughness: &'a TextureView,
    /// The depth of the picture, and the inverse of the projection that it was drawn with.
    pub depth: &'a TextureView,
    /// See [`Self::depth`].
    pub inverse_projection: glam::Mat4,
    /// The copy of the scene with its smaller sizes, and its sampler.
    pub scene: (&'a TextureView, &'a Sampler),
    /// The size of the whole picture, in pixels.
    pub screen_size: (u32, u32),
    /// Which pixel of a block was traced.
    pub traced_pixel: [u32; 2],
}

/// The picture of what the rays brought back, with its smaller sizes, and the passes that
/// make them.
pub(crate) struct Gathered {
    /// Every size of each part: light and confidence, lengths and where a ray was sent.
    parts: [TextureView; 2],
    /// The views of each size, to draw into and to read from.
    levels: Vec<[TextureView; 2]>,
    first: (BindGroupLayout, RenderPipeline),
    smaller: (BindGroupLayout, RenderPipeline),
    params: Buffer,
    /// Bilinear within a size and linear between sizes.
    sampler: Sampler,
}

/// How many sizes the picture of `width` by `height` rays has, and the size of its first.
///
/// The first size is as large as the rays or larger: each side is a multiple of the width of
/// a pixel of the last size, so that every size is exactly half of the one before, and a
/// pixel of any size covers the same rays as the pixel of the depth pyramid at that place.
/// Rounding down, as the sizes of a picture do, leaves rows and columns at the far edges
/// that the smaller sizes do not cover: the lower edge of the screen, where the road is.
/// Where the picture is larger than the rays it holds nothing, as where no ray was sent.
fn sizes(width: u32, height: u32) -> (u32, (u32, u32)) {
    let count = level_count(width, height);
    let multiple = 1 << (count - 1);
    let whole = |side: u32| side.max(1).div_ceil(multiple) * multiple;
    (count, (whole(width), whole(height)))
}

impl Gathered {
    /// The picture for `width` by `height` rays. One by one where the level of the
    /// reflections does without it: the resolve still has something to bind.
    #[must_use]
    pub fn new(device: &Device, (width, height): (u32, u32), mirror: Mirror) -> Self {
        let (count, (width, height)) = sizes(width, height);
        let made = FORMATS.map(|format| texture(device, (width, height), count, format));
        let levels = (0..count as usize).map(|level| {
            let part = |part: usize| made[part].1[level].clone();
            [part(0), part(1)]
        });
        let levels = levels.collect();
        let parts = made.map(|(all, _)| all);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SSR Gathered Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let params = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("SSR Gather Params Buffer"),
            size: std::mem::size_of::<GatherParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            parts,
            levels,
            first: first_pipeline(device, mirror),
            smaller: smaller_pipeline(device),
            params,
            sampler,
        }
    }

    /// The group through which the resolve reads this picture.
    pub fn read_group(
        &self,
        groups: &mut KeptBindGroups,
        layout: &BindGroupLayout,
    ) -> wgpu::BindGroup {
        let view = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("SSR Resolve Gathered Bind Group"),
            layout,
            entries: &[
                view(0, &self.parts[0]),
                view(1, &self.parts[1]),
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// Makes the first size from what the search found, and the smaller sizes from it.
    pub fn gather(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut wgpu::CommandEncoder,
        queue: &Queue,
        brought: &Brought<'_>,
    ) {
        let params = GatherParams::of(brought);
        queue.upload_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let entries = self.first_entries(brought);
        let group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("SSR Gather Bind Group"),
            layout: &self.first.0,
            entries: &entries,
        });
        draw(
            encoder,
            &self.levels[0],
            &self.first.1,
            &group,
            "SSR Gather",
        );
        self.make_smaller_sizes(groups, encoder);
    }

    /// What the shader of the first size binds: the numbers, the four pictures, the sampler
    /// of the copy of the scene, and the depth.
    fn first_entries<'a>(&'a self, brought: &Brought<'a>) -> Vec<wgpu::BindGroupEntry<'a>> {
        let view = wgpu::BindingResource::TextureView;
        let resources = [
            self.params.as_entire_binding(),
            view(brought.hit_uv),
            view(brought.mask),
            view(brought.roughness),
            view(brought.scene.0),
            wgpu::BindingResource::Sampler(brought.scene.1),
            view(brought.depth),
        ];
        let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
        (0..).zip(resources).map(entry).collect()
    }

    /// Makes each smaller size from the one before it.
    fn make_smaller_sizes(&self, groups: &mut KeptBindGroups, encoder: &mut wgpu::CommandEncoder) {
        for pair in self.levels.windows(2) {
            let group = groups.get(&wgpu::BindGroupDescriptor {
                label: Some("SSR Gathered Size Bind Group"),
                layout: &self.smaller.0,
                entries: &[0, 1].map(|part| wgpu::BindGroupEntry {
                    binding: part,
                    resource: wgpu::BindingResource::TextureView(&pair[0][part as usize]),
                }),
            });
            let label = "SSR Gathered Size";
            draw(encoder, &pair[1], &self.smaller.1, &group, label);
        }
    }
}

/// Draws one size of the picture: its two parts.
fn draw(
    encoder: &mut wgpu::CommandEncoder,
    into: &[TextureView; 2],
    pipeline: &RenderPipeline,
    group: &wgpu::BindGroup,
    label: &'static str,
) {
    let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[attachment(&into[0]), attachment(&into[1])],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw_counted(0..3, 0..1);
}

/// A size that is drawn anew.
fn attachment(view: &TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
        depth_slice: None,
    })
}

/// A picture with `count` sizes: the view of all of them, and one view for each.
fn texture(
    device: &Device,
    (width, height): (u32, u32),
    count: u32,
    format: wgpu::TextureFormat,
) -> (TextureView, Vec<TextureView>) {
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("SSR Gathered"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let levels = (0..count).map(|level| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("SSR Gathered Size"),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    });
    let levels = levels.collect();
    let all = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (all, levels)
}

/// A texture that a fragment shader reads, at a binding.
fn read(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// A sampler that filters, at a binding.
fn filtering(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

/// The layout through which the resolve reads the picture: its two parts and their
/// sampler.
pub(crate) fn read_layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("SSR Resolve Gathered Layout"),
        entries: &[read(0), read(1), filtering(2)],
    })
}

/// The layout and the pipeline of the first size: what each ray brought back.
fn first_pipeline(device: &Device, mirror: Mirror) -> (BindGroupLayout, RenderPipeline) {
    let params = wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let mut depth = read(6);
    depth.ty = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("SSR Gather Layout"),
        entries: &[
            params,
            read(1),
            read(2),
            read(3),
            read(4),
            filtering(5),
            depth,
        ],
    });
    let source = mirror.gather_source();
    let shader = shader::create_shader_module(device, &source, "SSR Gather Shader");
    let pipeline = pipeline(device, &layout, &shader, "SSR Gather Pipeline");
    (layout, pipeline)
}

/// The layout and the pipeline that draw a size from the one before it.
fn smaller_pipeline(device: &Device) -> (BindGroupLayout, RenderPipeline) {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("SSR Gathered Size Layout"),
        entries: &[read(0), read(1)],
    });
    let shader = shader_module!(device, "ssr_gathered_mips.wgsl", "SSR Gathered Size Shader");
    let pipeline = pipeline(device, &layout, &shader, "SSR Gathered Size Pipeline");
    (layout, pipeline)
}

/// A pipeline that draws one size of the picture with a triangle over all of it.
fn pipeline(
    device: &Device,
    layout: &BindGroupLayout,
    shader: &wgpu::ShaderModule,
    label: &'static str,
) -> RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let target = |format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            targets: &FORMATS.map(target),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    fn check(source: &str) {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{error:?}"));
    }

    // REQ-RND-153
    #[test]
    fn the_shaders_of_the_gathered_picture_are_valid() {
        check(&super::Mirror::Surface.gather_source());
        check(include_str!("../shaders/ssr_gathered_mips.wgsl"));
    }

    // REQ-RND-153
    #[test]
    fn every_size_is_half_of_the_one_before_and_none_leaves_rays_out() {
        for (width, height) in [(240, 135), (960, 540), (1920, 1080), (2560, 1440), (1, 1)] {
            let (count, (wide, high)) = super::sizes(width, height);
            assert!(wide >= width && high >= height);
            assert!(wide < width * 2 && high < height * 2);
            let last = 1 << (count - 1);
            assert_eq!((wide % last, high % last), (0, 0), "{width} by {height}");
        }
        assert_eq!(super::sizes(960, 540), (8, (1024, 640)));
    }

    // REQ-RND-153
    #[test]
    fn the_two_blurs_together_are_as_wide_as_the_cone() {
        let cone = include_str!("../shaders/ssr_cone.wgsl");
        let part = |name: &str| -> f32 {
            let line = cone
                .lines()
                .find(|line| line.starts_with(&format!("const {name}")));
            let value = line.and_then(|line| line.split('=').nth(1));
            value
                .and_then(|value| value.trim().trim_end_matches(';').parse().ok())
                .expect("the shader has the constant")
        };
        let (scene, rays) = (part("IN_THE_SCENE"), part("IN_THE_RAYS"));
        assert!((scene * scene + rays * rays - 1.0).abs() < 1e-6);
        assert!(rays > scene);
    }
}
