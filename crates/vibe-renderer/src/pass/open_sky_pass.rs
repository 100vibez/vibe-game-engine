//! Keeps the volume of how open the sky is around the camera (REQ-RND-156, ADR-0227).
//!
//! The pass gives the GPU no work but the upload of blocks that threads have made.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use glam::{Mat4, Vec3};
use wgpu::{Buffer, Device, Sampler, TextureView};

use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::gi::{scene_triangles, TraceObject};
use crate::light_uniform::LightingUniform;
use crate::objects::ObjectTable;
use crate::sky_openness::{BlockPlace, Detail, Keeper, Occluders, OpenBlock, OpenSkyUniform};
use crate::work::{CountedDevice, CountedQueue};
use crate::QualityTier;

mod cells;

use cells::Cells;

/// Seconds in which a block that has come fades in.
const FADE: f32 = 0.4;

/// What a surface reads: the cells, their sampler and where they are.
#[derive(Clone)]
pub struct OpenSkyOutput {
    pub cells: Arc<TextureView>,
    pub sampler: Arc<Sampler>,
    pub uniform: Arc<Buffer>,
    pub up: Arc<Buffer>,
}

/// An object that hides the sky, by its mesh, its place and its cover, each by its bits.
type Known = HashMap<(usize, [u32; 16], u32), [Vec3; 2]>;

/// The things of a scene, prepared for rays.
struct Prepared {
    occluders: Arc<Occluders>,
    known: Known,
}

struct State {
    keeper: Keeper,
    cells: Cells,
    uniform: Arc<Buffer>,
    written: Option<OpenSkyUniform>,
    /// How far each block that is there has faded in.
    shown: HashMap<BlockPlace, f32>,
    /// The objects of the scene that the blocks are made for.
    known: Known,
    /// A newer scene that is being prepared.
    coming: Option<JoinHandle<Prepared>>,
    /// Whether something changed after that had begun.
    is_outdated: bool,
    has_scene: bool,
    /// The frame of the table of objects that was read last.
    read: u32,
}

/// The pass that keeps the volume.
pub struct OpenSkyPass {
    state: Mutex<State>,
}

/// How often the smallest cell is doubled for the cells of each level.
fn levels(tier: QualityTier) -> &'static [u32] {
    match tier {
        QualityTier::Low => &[2, 4],
        QualityTier::Medium => &[1, 2, 4],
        QualityTier::High | QualityTier::Ultra => &[0, 1, 2, 4],
    }
}

impl OpenSkyPass {
    /// Creates the pass and its texture.
    #[must_use]
    pub fn new(device: &Device, tier: QualityTier) -> Self {
        let (doubled, detail) = (levels(tier), Detail::of(tier));
        let uniform = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Open Sky"),
            size: size_of::<OpenSkyUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            state: Mutex::new(State {
                keeper: Keeper::new(doubled, detail),
                cells: Cells::new(device, doubled, detail),
                uniform: Arc::new(uniform),
                written: None,
                shown: HashMap::new(),
                known: Known::new(),
                coming: None,
                is_outdated: false,
                has_scene: false,
                read: 0,
            }),
        }
    }

    /// Whether every block around the camera is there and shown, for the scene as it is.
    #[must_use]
    pub fn rests(&self) -> bool {
        let state = self.state.lock().expect("open sky lock poisoned");
        let is_made = state.coming.is_none() && !state.is_outdated && state.keeper.rests();
        is_made && state.shown.values().all(|shown| *shown >= 1.0)
    }
}

/// The direction to the first directional light, whose colour the shader takes.
fn to_sun(light: &LightingUniform) -> Option<Vec3> {
    let [sun, ..] = &light.directional_lights;
    let [x, y, z, _] = sun.direction;
    let shines = light.num_directional > 0 && sun.color[..3].iter().any(|part| *part > 0.0);
    let to_sun = -Vec3::new(x, y, z);
    (shines && to_sun != Vec3::ZERO).then_some(to_sun)
}

/// The corners of the box of an object in the world.
fn place_of(object: &TraceObject, transform: &Mat4) -> [Vec3; 2] {
    let bounds = object.mesh.bounds().transformed(transform);
    [
        bounds.center - bounds.half_size,
        bounds.center + bounds.half_size,
    ]
}

/// What is needed to prepare the scene of a table on a thread.
fn to_prepare(table: &ObjectTable) -> impl FnOnce() -> Prepared + Send + 'static {
    let triangles = scene_triangles(table.trace_objects());
    let covers: Vec<f32> = table
        .trace_objects()
        .map(|(object, _)| object.cover)
        .collect();
    let known = table.trace_objects().map(|(object, transform)| {
        let mesh = Arc::as_ptr(&object.mesh) as usize;
        let place = transform.to_cols_array().map(f32::to_bits);
        let key = (mesh, place, object.cover.to_bits());
        (key, place_of(object, &transform))
    });
    let known = known.collect();
    move || Prepared {
        occluders: Arc::new(Occluders::of_objects(triangles, &covers)),
        known,
    }
}

/// The boxes of what is in one of the scenes alone.
fn changes(before: &Known, after: &Known) -> Vec<[Vec3; 2]> {
    let gone = before.iter().filter(|(key, _)| !after.contains_key(*key));
    let new = after.iter().filter(|(key, _)| !before.contains_key(*key));
    gone.chain(new).map(|(_, corners)| *corners).collect()
}

impl State {
    /// Brings the things of the scene up to date. The first time the frame waits for them, and
    /// later they are prepared beside it.
    fn follow_scene(&mut self, table: &ObjectTable) {
        let missed = table.missed_since(&mut self.read);
        self.is_outdated |= missed || table.trace_changed();
        let done = self.coming.take_if(|coming| coming.is_finished());
        match done.map(JoinHandle::join) {
            Some(Ok(prepared)) => self.take(prepared),
            Some(Err(_)) => {
                log::error!("The scene for the openness of the sky could not be prepared");
                self.is_outdated = true;
            }
            None => {}
        }
        if !self.has_scene {
            self.has_scene = true;
            self.is_outdated = false;
            self.take(to_prepare(table)());
        } else if self.is_outdated && self.coming.is_none() {
            self.is_outdated = false;
            self.coming = Some(std::thread::spawn(to_prepare(table)));
        }
    }

    fn take(&mut self, prepared: Prepared) {
        let changed = changes(&self.known, &prepared.known);
        self.known = prepared.known;
        if !changed.is_empty() || self.shown.is_empty() {
            self.keeper.take_scene(prepared.occluders, &changed);
        }
    }

    /// Takes the blocks that are done. Those of the first picture are shown at once.
    fn follow_blocks(&mut self, queue: &wgpu::Queue, delta_time: f32) {
        let is_first = self.shown.is_empty();
        let new = if is_first {
            self.cells.begin(queue);
            self.keeper.wait_for_widest()
        } else {
            self.keeper.update()
        };
        for shown in self.shown.values_mut() {
            *shown = (*shown + delta_time / FADE).min(1.0);
        }
        let first = if is_first { 1.0 } else { 0.0 };
        for block in &new {
            self.cells.write(queue, block);
            self.shown.entry(block.place).or_insert(first);
        }
        let keeper = &self.keeper;
        self.shown.retain(|block, _| keeper.is_ready(*block));
    }

    fn write_uniform(&mut self, queue: &wgpu::Queue) {
        let shown = |block| self.shown.get(&block).copied().unwrap_or_default();
        let (sunlit, detail) = (self.keeper.sunlit(), self.keeper.detail());
        let uniform = OpenSkyUniform::new(self.keeper.windows(), shown, sunlit, detail);
        if self.written != Some(uniform) {
            queue.upload_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
            self.written = Some(uniform);
        }
    }
}

impl Node for OpenSkyPass {
    fn name(&self) -> &str {
        "open_sky"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let table = resources.object_table()?;
        let mut state = self.state.lock().expect("open sky lock poisoned");
        state.keeper.follow(resources.camera_position);
        state
            .keeper
            .take_sun(to_sun(&resources.scene_light.lights.uniform));
        state.follow_scene(&table);
        state.follow_blocks(ctx.queue, ctx.delta_time);
        state.write_uniform(ctx.queue);
        resources.outputs.borrow_mut().open_sky = Some(OpenSkyOutput {
            cells: Arc::clone(&state.cells.view),
            sampler: Arc::clone(&state.cells.sampler),
            uniform: Arc::clone(&state.uniform),
            up: Arc::clone(&state.cells.up),
        });
        Ok(())
    }
}
