//! What the last pass of the picture reads for the film grain: the tile of random numbers and
//! the numbers of the frame.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroup, BindGroupLayout, Buffer, Device, Queue, Texture, TextureView};

use super::tile::{Making, SIDE, SPREAD};
use super::{FilmFrame, GRAIN_SPREAD};
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::work::{CountedDevice, CountedQueue};

/// The lines of the picture for which the size of a grain is given.
const LINES: f32 = 1080.0;
/// The bind group of the grain in the shaders.
const GROUP: &str = "Film Grain";

/// The grain of a frame, kept while the scene has it: the passes that can be the last share
/// it, so that a change of the size of the picture keeps the tile until a new one is there.
#[derive(Clone, Default)]
pub(crate) struct Grain(Arc<Mutex<Option<Source>>>);

impl FilmOfPass {
    /// The shader part of the grain, or the one that stands in its place.
    pub fn grain_shader(&self) -> Cow<'static, str> {
        if self.grain.is_some() {
            shader_file!("grain.wgsl")
        } else {
            shader_file!("grain_none.wgsl")
        }
    }

    /// The bind group of the grain, if this pass adds it, for a target of `height` lines whose
    /// colours are light, or `encoded` values of the display.
    pub fn grain_group(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        height: u32,
        encoded: bool,
    ) -> Result<Option<BindGroup>, NodeError> {
        let Some(grain) = &self.grain else {
            return Ok(None);
        };
        let frame = resources.film;
        let frame = frame.ok_or_else(|| NodeError::MissingResource("film".into()))?;
        Ok(Some(grain.bind_group(ctx, &frame, height, encoded)))
    }
}

impl PartialEq for Grain {
    /// Whether both are the same grain, and not only grain of the same size.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The film that a pass is made for.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct FilmOfPass {
    /// The grain, when this pass is the last one of a frame with grain.
    pub grain: Option<Grain>,
    pub vignette: bool,
}

struct Source {
    layout: BindGroupLayout,
    params: Buffer,
    tile: Texture,
    view: TextureView,
    /// How wide the grains of the tile are, in pixels. `None` before the first tile.
    pixels: Option<f32>,
    making: Option<Making>,
}

/// What `grain.wgsl` reads.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct GrainParams {
    pub strength: f32,
    pub fade: f32,
    pub first_block: [u32; 2],
    pub encoded: u32,
    padding: [u32; 3],
}

impl GrainParams {
    /// The numbers for grains that are `pixels` wide.
    pub fn new(frame: &FilmFrame, pixels: f32, encoded: bool) -> Self {
        // The pattern is mixed, so that no pattern is a neighbour's moved by a block.
        let mut bits = frame.pattern.wrapping_add(1);
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self {
            // The grain is largest where value * (1 - value) is a quarter.
            strength: frame.film.grain * GRAIN_SPREAD * 4.0 / SPREAD,
            fade: (5.0 * pixels).ceil().clamp(1.0, 64.0).recip(),
            first_block: [(bits >> 32) as u32, bits as u32],
            encoded: u32::from(encoded),
            padding: [0; 3],
        }
    }
}

impl Grain {
    /// Whether a tile for another size of the grains is being made, one step in each frame.
    pub fn is_making(&self) -> bool {
        let source = self.0.lock().expect("grain lock poisoned");
        source
            .as_ref()
            .is_some_and(|source| source.making.is_some())
    }

    /// The layout of the bind group.
    pub fn layout(&self, device: &Device) -> BindGroupLayout {
        let mut source = self.0.lock().expect("grain lock poisoned");
        source
            .get_or_insert_with(|| Source::new(device))
            .layout
            .clone()
    }

    /// The bind group for `frame` in a picture of `height` lines, for a pass whose colours are
    /// light, or `encoded` values of the display.
    fn bind_group(
        &self,
        ctx: &mut NodeContext<'_>,
        frame: &FilmFrame,
        height: u32,
        encoded: bool,
    ) -> BindGroup {
        let mut source = self.0.lock().expect("grain lock poisoned");
        let source = source.get_or_insert_with(|| Source::new(ctx.device));
        let pixels = source.follow(ctx.queue, frame.film.grain_size * height as f32 / LINES);
        let params = GrainParams::new(frame, pixels, encoded);
        ctx.queue
            .upload_buffer(&source.params, 0, bytemuck::bytes_of(&params));
        ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some(GROUP),
            layout: &source.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: source.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&source.view),
                },
            ],
        })
    }
}

impl Source {
    fn new(device: &Device) -> Self {
        let tile = device.make_texture(&wgpu::TextureDescriptor {
            label: Some(GROUP),
            size: extent(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Snorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            layout: layout(device),
            params: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(GROUP),
                size: std::mem::size_of::<GrainParams>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            view: tile.create_view(&wgpu::TextureViewDescriptor::default()),
            tile,
            pixels: None,
            making: None,
        }
    }

    /// Works towards a tile whose grains are `pixels` wide, and returns how wide those of the
    /// tile are now. The first tile is made at once, in the frame that also makes the
    /// pipeline. A later one takes four frames, and starts again when the size changes
    /// meanwhile, as it does while a window is dragged.
    fn follow(&mut self, queue: &Queue, pixels: f32) -> f32 {
        #[allow(clippy::float_cmp)]
        if self.pixels == Some(pixels) {
            self.making = None;
            return pixels;
        }
        #[allow(clippy::float_cmp)]
        let making = self.making.take().filter(|making| making.pixels == pixels);
        let mut making = making.unwrap_or_else(|| Making::new(pixels));
        let texels = match self.pixels {
            Some(_) => making.step(),
            None => std::iter::repeat_with(|| making.step()).flatten().next(),
        };
        if let Some(texels) = texels {
            self.write(queue, &texels);
            self.pixels = Some(pixels);
        } else {
            self.making = Some(making);
        }
        self.pixels.unwrap_or(pixels)
    }

    fn write(&self, queue: &Queue, texels: &[i8]) {
        let side = SIDE as u32;
        queue.upload_texture(
            self.tile.as_image_copy(),
            bytemuck::cast_slice(texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * side),
                rows_per_image: Some(side),
            },
            extent(),
        );
    }
}

fn extent() -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: SIDE as u32,
        height: SIDE as u32,
        depth_or_array_layers: 1,
    }
}

fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(GROUP),
        entries: &[
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(
                1,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
        ],
    })
}
