//! Layers of scanned ground on the GPU (REQ-RND-167, ADR-0235).
//!
//! A set of layers is one object, however many materials show it: two texture arrays, one with
//! the colours and heights and one with the normals, roughness and occlusion.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Queue, Texture, TextureView};

use crate::work::CountedDevice;

/// The most layers of a set.
pub const LAYERS_OF_A_SET: usize = 16;

/// The heights in which two layers mix, of the whole height of a layer. A narrow band keeps the
/// edge of a stone or a leaf sharp.
const BAND: f32 = 0.05;

/// One layer: its two pictures, and how many metres of ground they show.
#[derive(Clone, Copy)]
pub struct SetLayer<'a> {
    /// The colour, with the height in alpha.
    pub colour: &'a Texture,
    /// X and Y of the normal, the roughness and the occlusion.
    pub detail: &'a Texture,
    /// Metres of ground, across and down.
    pub metres: f32,
    /// The average of the colour, in linear light, and of the height.
    pub mean: glam::Vec4,
}

// NOTE: This struct must match GroundSet in ground_layers.wgsl exactly!
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SetUniform {
    repeats: [f32; LAYERS_OF_A_SET],
    means: [[f32; 4]; LAYERS_OF_A_SET],
    band: [f32; 4],
}

// NOTE: This struct must match MeshGround in gbuffer_ground.wgsl exactly!
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GroundUniform {
    layers: [u32; 4],
    metres: [f32; 4],
    start: [f32; 4],
}

/// The layers of a material.
#[derive(Clone, Copy)]
pub struct MeshGround<'a> {
    /// The share of a layer in each channel, on the first texture coordinates.
    pub mask: &'a TextureView,
    /// Which layer of the set each channel is.
    pub channels: [usize; 4],
    /// How much of the broad tone of the baked colour the layers take, from 0 to 1.
    pub tone: f32,
    /// How the metres on the ground follow from the second texture coordinate of a vertex.
    pub metres: glam::Affine2,
}

/// A set of layers.
#[derive(Debug)]
pub struct GroundSet {
    colours: TextureView,
    details: TextureView,
    uniform: Buffer,
    count: usize,
}

impl GroundSet {
    /// Copies the pictures of the layers into two arrays.
    ///
    /// # Errors
    ///
    /// Says which layer has a picture that does not fit to that of the first one: all colours, and
    /// all details, need one size and one format.
    pub fn new(device: &Device, queue: &Queue, layers: &[SetLayer<'_>]) -> Result<Self, String> {
        if layers.is_empty() || layers.len() > LAYERS_OF_A_SET {
            return Err(format!("a set has 1 to {LAYERS_OF_A_SET} layers"));
        }
        let colours: Vec<_> = layers.iter().map(|layer| layer.colour).collect();
        let details: Vec<_> = layers.iter().map(|layer| layer.detail).collect();
        let mut set = SetUniform {
            repeats: [0.0; LAYERS_OF_A_SET],
            means: [[0.0; 4]; LAYERS_OF_A_SET],
            band: [BAND, 0.0, 0.0, 0.0],
        };
        for (index, layer) in layers.iter().enumerate() {
            set.repeats[index] = 1.0 / layer.metres;
            set.means[index] = layer.mean.to_array();
        }
        Ok(Self {
            colours: array_of(device, queue, "Ground Colours", &colours)?,
            details: array_of(device, queue, "Ground Details", &details)?,
            uniform: device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Ground Set"),
                contents: bytemuck::bytes_of(&set),
                usage: wgpu::BufferUsages::UNIFORM,
            }),
            count: layers.len(),
        })
    }

    /// The group of a material that mixes layers of the set.
    #[must_use]
    pub fn bind(&self, device: &Device, ground: MeshGround<'_>) -> BindGroup {
        let last = self.count - 1;
        let start = ground.metres.translation;
        let uniform = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Ground of a Mesh"),
            contents: bytemuck::bytes_of(&GroundUniform {
                layers: ground.channels.map(|layer| layer.min(last) as u32),
                metres: ground.metres.matrix2.to_cols_array(),
                start: [start.x, start.y, ground.tone, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let linear = wgpu::FilterMode::Linear;
        let edges = [wgpu::AddressMode::Repeat, wgpu::AddressMode::ClampToEdge];
        let [repeats, ends] =
            edges.map(|edges| crate::create_material_sampler(device, linear, edges));
        let resources = [
            wgpu::BindingResource::TextureView(&self.colours),
            wgpu::BindingResource::TextureView(&self.details),
            wgpu::BindingResource::Sampler(&repeats),
            self.uniform.as_entire_binding(),
            wgpu::BindingResource::TextureView(ground.mask),
            wgpu::BindingResource::Sampler(&ends),
            uniform.as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ground Layers"),
            layout: &ground_layout(device),
            entries: &entries,
        })
    }
}

/// What [`GroundSet::bind`] makes. An object holds it beside the textures of its baked maps.
pub type GroundGroup = Arc<BindGroup>;

/// The layout of the group of a material with layers.
pub(crate) fn ground_layout(device: &Device) -> BindGroupLayout {
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let array = texture(wgpu::TextureViewDimension::D2Array);
    let mask = texture(wgpu::TextureViewDimension::D2);
    let entries: Vec<_> = (0..)
        .zip([array, array, sampler, uniform, mask, sampler, uniform])
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ground Layers Layout"),
        entries: &entries,
    })
}

/// An array with all sizes of the pictures.
fn array_of(
    device: &Device,
    queue: &Queue,
    label: &str,
    pictures: &[&Texture],
) -> Result<TextureView, String> {
    let kind = |picture: &Texture| (picture.size(), picture.mip_level_count(), picture.format());
    let first = pictures[0];
    if let Some(other) = pictures.iter().position(|one| kind(one) != kind(first)) {
        let describe = |picture: &Texture| {
            let (size, levels, format) = kind(picture);
            let (width, height) = (size.width, size.height);
            format!("{width}x{height} pixels in {levels} sizes as {format:?}")
        };
        return Err(format!(
            "the pictures of a set need one size and one format: that of layer {other} has {}, \
             and that of layer 0 {}",
            describe(pictures[other]),
            describe(first)
        ));
    }
    let array = device.make_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            depth_or_array_layers: pictures.len() as u32,
            ..first.size()
        },
        mip_level_count: first.mip_level_count(),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: first.format(),
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
    for (layer, picture) in (0..).zip(pictures) {
        for mip_level in 0..first.mip_level_count() {
            copy_size(&mut encoder, picture, (&array, layer), mip_level);
        }
    }
    queue.submit([encoder.finish()]);
    Ok(array.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    }))
}

/// Copies one size of a picture into a layer of an array.
fn copy_size(
    encoder: &mut wgpu::CommandEncoder,
    picture: &Texture,
    (array, layer): (&Texture, u32),
    mip_level: u32,
) {
    let place = |texture, z| wgpu::TexelCopyTextureInfo {
        texture,
        mip_level,
        origin: wgpu::Origin3d { x: 0, y: 0, z },
        aspect: wgpu::TextureAspect::All,
    };
    // Whole blocks, also where a size is smaller than one.
    let size = picture
        .size()
        .mip_level_size(mip_level, wgpu::TextureDimension::D2);
    let size = size.physical_size(picture.format());
    encoder.copy_texture_to_texture(place(picture, 0), place(array, layer), size);
}
