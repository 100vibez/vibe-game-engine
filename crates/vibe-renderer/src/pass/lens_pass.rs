//! The lens of the camera: things out of focus get soft, and lamps become discs (REQ-RND-099,
//! ADR-0179).

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use wgpu::{
    BindGroupLayout, BindingResource, Buffer, BufferUsages, ComputePipeline, Device, TextureView,
};

mod discs;

use self::discs::Discs;
use super::kept_uniform::KeptUniform;
use super::node::{NodeContext, NodeError, PassResources};
use crate::graph::TextureHandle;
use crate::lens::LensBlur;
use crate::pipeline_config::RenderConfig;
use crate::slots::Smoothing;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// The sides of a tile, in pixels of the picture and in half pixels.
pub(crate) const TILE: u32 = 16;
const HALF_TILE: u32 = 8;
/// The most rings of samples of a gather, and how many samples they have together.
const RINGS: usize = 3;
const SAMPLES: usize = 48;

/// The textures of the pass, which the graph makes for the frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LensTextures {
    /// The largest and smallest blur of each tile, and then with the tiles around it.
    pub tiles: [TextureHandle; 2],
    /// Behind and before the focus at half size, and then the same gathered.
    pub layers: [TextureHandle; 2],
    pub gathered: [TextureHandle; 2],
    /// The picture through the lens.
    pub picture: TextureHandle,
}

impl LensTextures {
    pub fn all(&self) -> [TextureHandle; 7] {
        let ([a, b], [c, d], [e, f]) = (self.tiles, self.layers, self.gathered);
        [a, b, c, d, e, f, self.picture]
    }
}

/// The numbers of a frame as the shaders read them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Params {
    size: [f32; 2],
    half_size: [f32; 2],
    /// The radius infinitely far away in half pixels, the focus in metres, and the largest
    /// radius in half pixels.
    lens: [f32; 3],
    rings: f32,
    planes: [f32; 2],
    unused: [f32; 2],
    turns: [[f32; 4]; SAMPLES],
}

impl Params {
    fn new(blur: &LensBlur, resources: &PassResources) -> Self {
        let (width, height) = resources.target_size;
        let half = [width.div_ceil(2) as f32, height.div_ceil(2) as f32];
        // From a diameter in parts of the height to a radius in half pixels.
        let radius = |part: f32| part * height as f32 / 4.0;
        let mixes = mixes_frames(&resources.settings.config);
        // The smoothing after the lens takes the mean of two frames with half of the samples
        // each. Without it, each frame has to do.
        let (rings, turn) = if mixes {
            (2.0, (resources.frame_index % 2) as f32 * 0.5)
        } else {
            (3.0, 0.0)
        };
        Self {
            size: [width as f32, height as f32],
            half_size: half,
            lens: [radius(blur.far), blur.focus, radius(blur.largest)],
            rings,
            planes: [resources.camera_near, resources.camera_far],
            unused: [0.0; 2],
            turns: turns(turn),
        }
    }
}

fn mixes_frames(config: &RenderConfig) -> bool {
    config.smoothing == Smoothing::Temporal
}

/// The directions of the samples: rings of 8, 16 and 24, so that each stands for the same area.
/// `turn` moves them along their ring, in steps between two samples.
fn turns(turn: f32) -> [[f32; 4]; SAMPLES] {
    let mut turns = [[0.0; 4]; SAMPLES];
    let mut rest = turns.iter_mut();
    for ring in 1..=RINGS {
        let count = (8 * ring) as f32;
        // Every second ring stands between the samples of the one inside it.
        let start = 0.5 * (ring % 2) as f32 + turn;
        for (i, place) in rest.by_ref().take(8 * ring).enumerate() {
            let (y, x) = ((i as f32 + start) / count * std::f32::consts::TAU).sin_cos();
            *place = [x, y, ring as f32, 0.0];
        }
    }
    turns
}

/// What a step binds.
#[derive(Clone, Copy)]
enum Bound {
    Params,
    Scene,
    Depth,
    Linear,
    Nearest,
    /// One of [`LensTextures::all`], by its place there.
    Texture(usize),
    Lists,
    TileWork,
    DiscWork,
    Discs,
}

/// How many work groups a step runs.
#[derive(Clone, Copy)]
enum Groups {
    One,
    /// One for each square of this many pixels.
    Per(u32),
    /// As many as the step `widen` listed, from this offset of its counts.
    Listed(u64),
}

/// A step of the pass: its entry point, what it binds, and how often it runs.
struct Step {
    entry: &'static str,
    bindings: &'static [(u32, Bound)],
    groups: Groups,
}

// The places of the textures in `LensTextures::all`.
const MEASURED: Bound = Bound::Texture(0);
const TILES: Bound = Bound::Texture(1);
const FAR: Bound = Bound::Texture(2);
const NEAR: Bound = Bound::Texture(3);
const BEHIND: Bound = Bound::Texture(4);
const BEFORE: Bound = Bound::Texture(5);
const PICTURE: Bound = Bound::Texture(6);

const STEPS: [Step; 6] = [
    Step {
        entry: "begin",
        bindings: &[
            (10, Bound::Lists),
            (11, Bound::TileWork),
            (12, Bound::DiscWork),
            (13, Bound::Discs),
        ],
        groups: Groups::One,
    },
    Step {
        entry: "measure",
        bindings: &[
            (0, Bound::Params),
            (2, Bound::Depth),
            (4, Bound::Nearest),
            (8, MEASURED),
        ],
        groups: Groups::Per(TILE),
    },
    Step {
        entry: "widen",
        bindings: &[
            (0, Bound::Params),
            (5, MEASURED),
            (8, TILES),
            (10, Bound::Lists),
            (11, Bound::TileWork),
        ],
        groups: Groups::Per(TILE * HALF_TILE),
    },
    Step {
        entry: "halve",
        bindings: &[
            (0, Bound::Params),
            (1, Bound::Scene),
            (2, Bound::Depth),
            (3, Bound::Linear),
            (4, Bound::Nearest),
            (5, TILES),
            (8, FAR),
            (9, NEAR),
            (10, Bound::Lists),
            (12, Bound::DiscWork),
            (13, Bound::Discs),
        ],
        groups: Groups::Listed(0),
    },
    Step {
        entry: "gather",
        bindings: &[
            (0, Bound::Params),
            (3, Bound::Linear),
            (5, TILES),
            (6, FAR),
            (7, NEAR),
            (8, BEHIND),
            (9, BEFORE),
            (10, Bound::Lists),
        ],
        groups: Groups::Listed(16),
    },
    // The discs are drawn between these two.
    Step {
        entry: "combine",
        bindings: &[
            (0, Bound::Params),
            (1, Bound::Scene),
            (2, Bound::Depth),
            (3, Bound::Linear),
            (5, TILES),
            (6, BEHIND),
            (7, BEFORE),
            (8, PICTURE),
        ],
        groups: Groups::Per(HALF_TILE),
    },
];

/// The views of a frame.
struct Views {
    scene: Arc<TextureView>,
    depth: Arc<TextureView>,
    own: [Arc<TextureView>; 7],
}

impl Views {
    fn of(resources: &PassResources, textures: &LensTextures) -> Result<Self, NodeError> {
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let targets = &resources.targets;
        let [a, b, c, d, e, f, g] = textures.all().map(|handle| resources.texture(handle));
        Ok(Self {
            scene: targets.hdr.clone().ok_or_else(|| missing("hdr"))?,
            depth: targets.depth.clone().ok_or_else(|| missing("depth"))?,
            own: [a?, b?, c?, d?, e?, f?, g?],
        })
    }
}

/// Draws the picture as a lens shows it.
pub struct LensPass {
    /// Of [`STEPS`]. Each layout has what the entry point reads and nothing else.
    pipelines: [(ComputePipeline, BindGroupLayout); 6],
    discs: Discs,
    linear: wgpu::Sampler,
    nearest: wgpu::Sampler,
    lists: Buffer,
    tile_work: Buffer,
    params: Mutex<KeptUniform>,
}

impl LensPass {
    /// Creates the pass for pictures of a size.
    #[must_use]
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let module = shader_module!(device, "lens.wgsl", "Lens");
        let pipeline = |step: Step| {
            let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Lens"),
                layout: None,
                module: &module,
                entry_point: Some(step.entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });
            let layout = pipeline.get_bind_group_layout(0);
            (pipeline, layout)
        };
        let sampler = |filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Lens"),
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        let buffer = |size: u64, usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Lens Tiles"),
                size,
                usage: BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let tiles = u64::from(width.div_ceil(TILE)) * u64::from(height.div_ceil(TILE));
        Self {
            pipelines: STEPS.map(pipeline),
            discs: Discs::new(device),
            linear: sampler(wgpu::FilterMode::Linear),
            nearest: sampler(wgpu::FilterMode::Nearest),
            lists: buffer(8 + 2 * 4 * tiles, BufferUsages::empty()),
            tile_work: buffer(32, BufferUsages::INDIRECT),
            params: Mutex::new(KeptUniform::new(
                device,
                "Lens",
                std::mem::size_of::<Params>(),
            )),
        }
    }

    /// Records the pass, from the light of the scene into `textures.picture`.
    pub(crate) fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        textures: &LensTextures,
    ) -> Result<(), NodeError> {
        let blur = resources.lens.as_ref();
        let blur = blur.ok_or_else(|| NodeError::MissingResource("lens".into()))?;
        let views = Views::of(resources, textures)?;
        let mut params = self.params.lock().expect("lens lock poisoned");
        let values = Params::new(blur, resources);
        params.write(ctx.queue, bytemuck::bytes_of(&values));
        let params = params.buffer();
        for (step, kept) in STEPS.iter().zip(&self.pipelines) {
            if step.entry == "combine" {
                let [_, tiles, far, near, behind, before, _] = &views.own;
                let hiding = [far, near, before, tiles].map(|view| &**view);
                self.discs
                    .draw(ctx, (params, &self.nearest), hiding, behind);
            }
            self.run(ctx, (step, kept), &views, (params, resources.target_size));
        }
        Ok(())
    }

    fn run(
        &self,
        ctx: &mut NodeContext<'_>,
        (step, (pipeline, layout)): (&Step, &(ComputePipeline, BindGroupLayout)),
        views: &Views,
        (params, (width, height)): (&Buffer, (u32, u32)),
    ) {
        let resource = |bound| match bound {
            Bound::Params => params.as_entire_binding(),
            Bound::Scene => BindingResource::TextureView(&views.scene),
            Bound::Depth => BindingResource::TextureView(&views.depth),
            Bound::Linear => BindingResource::Sampler(&self.linear),
            Bound::Nearest => BindingResource::Sampler(&self.nearest),
            Bound::Texture(place) => BindingResource::TextureView(&views.own[place]),
            Bound::Lists => self.lists.as_entire_binding(),
            Bound::TileWork => self.tile_work.as_entire_binding(),
            Bound::DiscWork => self.discs.work.as_entire_binding(),
            Bound::Discs => self.discs.list.as_entire_binding(),
        };
        let entries: Vec<_> = step
            .bindings
            .iter()
            .map(|&(binding, bound)| wgpu::BindGroupEntry {
                binding,
                resource: resource(bound),
            })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Lens"),
            layout,
            entries: &entries,
        });
        let mut pass = ctx
            .encoder
            .start_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Lens"),
                timestamp_writes: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        match step.groups {
            Groups::One => pass.dispatch_workgroups(1, 1, 1),
            Groups::Per(side) => {
                pass.dispatch_workgroups(width.div_ceil(side), height.div_ceil(side), 1);
            }
            Groups::Listed(offset) => pass.dispatch_workgroups_indirect(&self.tile_work, offset),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_frames_have_their_samples_between_each_other() {
        let [first, second] = [turns(0.0), turns(0.5)];
        for (start, count) in [(0, 8), (8, 16), (24, 24)] {
            let angle = |turn: &[f32; 4]| turn[1].atan2(turn[0]);
            let step = std::f32::consts::TAU / count as f32;
            for i in start..start + count {
                let apart = (angle(&second[i]) - angle(&first[i])).rem_euclid(step);
                assert!((apart - step / 2.0).abs() < 1e-4, "sample {i}: {apart}");
            }
        }
    }
}
