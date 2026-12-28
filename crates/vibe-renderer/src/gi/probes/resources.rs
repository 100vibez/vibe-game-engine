//! What the surfaces read of the probes: the probes being measured and the copy that the
//! picture passes from (ADR-0140), in the same buffers and pictures.

use std::sync::Arc;

use wgpu::{Buffer, CommandEncoder, Device, Queue, Texture, TextureView};

use super::super::layers::LAYERS;
use super::super::surfaces::TABLES_SIZE;
use super::super::transition::ProbeGrids;
use super::super::volumes::{ProbeVolumeUniform, MAX_VOLUMES};
use crate::work::{CountedDevice, CountedQueue};

/// Probes next to each other in the pictures. The shader has the same number.
pub(super) const COLUMNS: u32 = 64;
pub(super) const LIGHT_PIXELS: u32 = 8;
pub(super) const DEPTH_PIXELS: u32 = 16;
/// Size of a `ProbeState` of the shader.
const STATE_SIZE: u64 = 32;
/// Size of a `LayerPixel` of the shader.
const LAYER_PIXEL: u64 = 20;
/// Sets of probes in the states, each a layer of the picture of the light: the probes being
/// measured, the copy, and the two mixed (`mixed.rs`).
const SETS: u32 = 3;
/// The probes being measured among the sets, the copy, and the set that surfaces read.
const MEASURED: u32 = 0;
pub(super) const COPY: u32 = 1;
pub(super) const SHOWN: u32 = 2;
/// Layers of the picture of the light: after the sets, what was measured last, of the light at
/// rest and of each layer of light that changed.
const LIGHT_SETS: u32 = SETS + 1 + LAYERS as u32;
/// Layers of the picture of the depths, which are not mixed.
const DEPTH_SETS: u32 = 2;

/// What surfaces read. It is the same from frame to frame, apart from `passing`.
///
/// The states hold the probes being measured, followed by the copy; the volumes likewise.
/// After the copy, the states hold the two mixed, then what each probe knows about its
/// measurements, and in the last one where the next choice of probes begins (`probe_turns.wgsl`).
/// The pictures have layers: 0 for the probes being measured, 1 for the copy, and that of the light
/// 2 for the two mixed and from 3 on what was measured last, which only the rays of the probes read.
#[derive(Clone)]
pub struct ProbeResources {
    pub grid: Arc<Buffer>,
    pub states: Arc<Buffer>,
    pub light: Arc<TextureView>,
    pub depth: Arc<TextureView>,
    /// The volumes, in the order in which they are read (`ProbeVolumeUniform`, ADR-0119), and
    /// after them the probes at surfaces with their cells (ADR-0191).
    pub volumes: Arc<Buffer>,
    /// Whether the copy is read in this frame, apart from the probes being measured.
    pub(crate) passing: bool,
    /// Whether the scene has probes at its surfaces, in the same buffer as the volumes.
    pub(crate) at_surfaces: bool,
    /// Probes that they hold, in each set.
    pub(super) capacity: u32,
    /// The pictures, and views of their layer 0 for the passes that measure.
    pictures: Arc<[Texture; 2]>,
    pub(super) measured_light: Arc<TextureView>,
    pub(super) measured_depth: Arc<TextureView>,
    pub(super) last_light: TextureView,
    /// The light of the two sets that are mixed, and the layer of the mixed one.
    pub(super) both_light: TextureView,
    pub(super) mixed_light: TextureView,
    /// The average of the light at rest, for each pixel (`LightMemory`, `probe_update.wgsl`).
    pub(super) light_memory: Buffer,
    /// The light of the layers, one layer after another (`probe_layer_memory.wgsl`).
    pub(super) layer_memory: Buffer,
    /// The light of the mixed set once more, for the pass that goes on from it.
    pub(super) shown: Buffer,
}

impl ProbeResources {
    pub(super) fn new(device: &Device, probes: u32) -> Self {
        let light = picture(device, "Probe Light", (LIGHT_PIXELS, LIGHT_SETS), probes);
        let depth = picture(device, "Probe Depth", (DEPTH_PIXELS, DEPTH_SETS), probes);
        let grid = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Probe Grid"),
            contents: bytemuck::bytes_of(&ProbeGrids::none()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        // Zeros, as every new buffer, until volumes are set.
        let volumes = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Probe Volumes"),
            size: TABLES_SIZE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let states = |label, count: u64, usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: count * STATE_SIZE,
                usage,
                mapped_at_creation: false,
            })
        };
        let storage =
            |label, size| super::storage(device, label, probes * LIGHT_PIXELS.pow(2), size);
        let copies = wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
        Self {
            grid: Arc::new(grid),
            states: Arc::new(states(
                "Probe States",
                u64::from((SETS + 1) * probes + 1),
                wgpu::BufferUsages::STORAGE | copies,
            )),
            light: Arc::new(view(&light, 0..LIGHT_SETS)),
            depth: Arc::new(view(&depth, 0..DEPTH_SETS)),
            volumes: Arc::new(volumes),
            passing: false,
            at_surfaces: false,
            capacity: probes,
            measured_light: Arc::new(view(&light, 0..1)),
            measured_depth: Arc::new(view(&depth, 0..1)),
            last_light: view(&light, SETS..LIGHT_SETS),
            both_light: view(&light, 0..2),
            mixed_light: view(&light, SHOWN..SETS),
            light_memory: storage("Probe Light Memory", 16),
            layer_memory: storage("Probe Layer Memory", LAYER_PIXEL * LAYERS as u64),
            shown: storage("Shown Light", 12),
            pictures: Arc::new([light, depth]),
        }
    }

    /// Copies a set of probes of `from`, which holds no more, into the set `to` of these. The
    /// shown set has no depths: a copy takes those of the probes being measured. The commands
    /// go before those of the passes that measure, which overwrite `scratch`.
    pub(super) fn copy_from(
        &self,
        encoder: &mut CommandEncoder,
        (from, set): (&Self, u32),
        to: u32,
        scratch: &Buffer,
    ) {
        let size = u64::from(from.capacity) * STATE_SIZE;
        let first = u64::from(set) * size;
        let to_layer = to;
        let to = u64::from(to) * u64::from(self.capacity) * STATE_SIZE;
        if Arc::ptr_eq(&from.states, &self.states) {
            copy_within(encoder, &self.states, (first, to, size), scratch);
        } else {
            encoder.copy_buffer_to_buffer(&from.states, first, &self.states, to, size);
        }
        let depths = (set % DEPTH_SETS, to_layer);
        let layers = [(set, to_layer), depths];
        let pictures = from.pictures.iter().zip(self.pictures.iter());
        for ((source, target), (set, to)) in pictures.zip(layers) {
            if to >= target.depth_or_array_layers() {
                continue;
            }
            let layer = |texture, z| wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: 0, z },
                aspect: wgpu::TextureAspect::All,
            };
            let size = source.size();
            encoder.copy_texture_to_texture(
                layer(source, set),
                layer(target, to),
                wgpu::Extent3d {
                    depth_or_array_layers: 1,
                    ..size
                },
            );
        }
    }

    /// Forgets the shown set from the probe `first` on.
    pub(super) fn forget_shown(&self, encoder: &mut CommandEncoder, first: u32) {
        let from = u64::from(SHOWN * self.capacity + first) * STATE_SIZE;
        let size = u64::from(self.capacity - first) * STATE_SIZE;
        encoder.clear_buffer(&self.states, from, Some(size));
    }

    /// Takes over the probes being measured and the shown set of `from`, whose buffers were too
    /// small. What is shown is read with the depths of the former.
    pub(super) fn go_on_from(&self, encoder: &mut CommandEncoder, from: &Self, scratch: &Buffer) {
        for set in [MEASURED, SHOWN] {
            self.copy_from(encoder, (from, set), set, scratch);
        }
        encoder.copy_buffer_to_buffer(&from.shown, 0, &self.shown, 0, from.shown.size());
    }

    /// Hands the volumes of the copy to the shaders, after those of the probes being measured.
    pub(super) fn set_old_volumes(
        &self,
        queue: &Queue,
        volumes: &[ProbeVolumeUniform; MAX_VOLUMES],
    ) {
        let offset = (MAX_VOLUMES * size_of::<ProbeVolumeUniform>()) as u64;
        queue.upload_buffer(&self.volumes, offset, bytemuck::cast_slice(volumes));
    }
}

/// Copies `size` bytes of `buffer` from `from` to `to`, through `scratch` a part at a time,
/// since a buffer is not copied into itself. No buffer is made for it (REQ-RND-035).
fn copy_within(
    encoder: &mut CommandEncoder,
    buffer: &Buffer,
    (from, to, size): (u64, u64, u64),
    scratch: &Buffer,
) {
    let mut done = 0;
    while done < size {
        let part = (size - done).min(scratch.size());
        encoder.copy_buffer_to_buffer(buffer, from + done, scratch, 0, part);
        encoder.copy_buffer_to_buffer(scratch, 0, buffer, to + done, part);
        done += part;
    }
}

/// A picture of `pixels` × `pixels` for each of `probes` probes, in `layers`.
fn picture(device: &Device, label: &str, (pixels, layers): (u32, u32), probes: u32) -> Texture {
    device.make_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: COLUMNS * pixels,
            height: probes.div_ceil(COLUMNS) * pixels,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// A view of `layers` of a picture: as an array, unless it is one.
fn view(texture: &Texture, layers: std::ops::Range<u32>) -> TextureView {
    let count = layers.end - layers.start;
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(if count == 1 {
            wgpu::TextureViewDimension::D2
        } else {
            wgpu::TextureViewDimension::D2Array
        }),
        base_array_layer: layers.start,
        array_layer_count: Some(count),
        ..Default::default()
    })
}
