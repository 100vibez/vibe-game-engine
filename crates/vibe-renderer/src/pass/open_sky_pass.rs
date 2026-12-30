//! Keeps the volume of how open the sky is around the camera (REQ-RND-156, ADR-0227).
//!
//! The pass gives the GPU no work but the upload of blocks that threads have made.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use glam::Vec3;
use wgpu::{Buffer, Device, Sampler, TextureView};

use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::light_uniform::LightingUniform;
use crate::objects::ObjectTable;
use crate::sky_openness::{BlockPlace, Detail, Keeper, OpenSkyUniform};
use crate::work::{CountedDevice, CountedQueue};
use crate::QualityTier;

mod cells;
mod scene;

use cells::Cells;
use scene::{to_prepare, Known, Prepared};

/// Seconds in which a block that has come fades in, if the camera stands or drives slowly.
const FADE: f32 = 0.4;

/// The way of the camera, in cells of the block, in which it has faded in at the latest. Blocks
/// come at 22 cells or more from the camera, so they are there before it is.
const FADE_CELLS: f32 = 8.0;

/// How far a block has faded in after another frame, in which the camera went `gone` metres.
fn faded(shown: f32, seconds: f32, gone: f32, cell: f32) -> f32 {
    (shown + (seconds / FADE).max(gone / (FADE_CELLS * cell))).min(1.0)
}

/// What a surface reads: the cells, their sampler and where they are.
#[derive(Clone)]
pub struct OpenSkyOutput {
    pub cells: Arc<TextureView>,
    pub sampler: Arc<Sampler>,
    pub uniform: Arc<Buffer>,
    pub up: Arc<Buffer>,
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
    /// Where the camera was in the last frame.
    eye: Option<Vec3>,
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
                known: Known::default(),
                coming: None,
                is_outdated: false,
                has_scene: false,
                read: 0,
                eye: None,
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

impl State {
    /// Brings the things of the scene up to date. At the start and after a cut of the camera the
    /// frame waits for them, and else they are prepared beside it.
    fn follow_scene(&mut self, table: &ObjectTable) {
        let missed = table.missed_since(&mut self.read);
        self.is_outdated |= missed || table.trace_changed() || table.covers_changed();
        let done = self.coming.take_if(|coming| coming.is_finished());
        match done.map(JoinHandle::join) {
            Some(Ok(prepared)) => self.take(prepared),
            Some(Err(_)) => {
                log::error!("The scene for the openness of the sky could not be prepared");
                self.is_outdated = true;
            }
            None => {}
        }
        let is_late = self.is_outdated || self.coming.is_some();
        // After a cut the blocks can be those of a scene that is no more, so they do not tell.
        let must_wait = self.keeper.has_cut() || self.keeper.must_wait();
        if !self.has_scene || (is_late && must_wait) {
            self.has_scene = true;
            self.is_outdated = false;
            self.coming = None;
            self.take(to_prepare(table)());
        } else if self.is_outdated && self.coming.is_none() {
            self.is_outdated = false;
            self.coming = Some(std::thread::spawn(to_prepare(table)));
        }
    }

    fn take(&mut self, prepared: Prepared) {
        let changed = prepared.known.changes_since(&self.known);
        self.known = prepared.known;
        if !changed.is_empty() || self.shown.is_empty() {
            self.keeper.take_scene(prepared.occluders, &changed);
        }
    }

    /// Takes the blocks that are done. Those of the first picture of a place are shown at once, and
    /// so are the widest: they would fade in from the full sky.
    fn follow_blocks(&mut self, queue: &wgpu::Queue, delta_time: f32, eye: Vec3) {
        let before = self.eye.replace(eye).unwrap_or(eye);
        let gone = eye.distance(before);
        if self.shown.is_empty() {
            self.cells.begin(queue);
        }
        let is_first = self.keeper.must_wait();
        let new = if is_first {
            self.keeper.wait()
        } else {
            self.keeper.update()
        };
        for (block, shown) in &mut self.shown {
            *shown = faded(*shown, delta_time, gone, block.cell_size());
        }
        for block in &new {
            let at_once = is_first || self.keeper.is_widest(block.place);
            let first = if at_once { 1.0 } else { 0.0 };
            self.cells.write(queue, block);
            self.shown.entry(block.place).or_insert(first);
        }
        let keeper = &self.keeper;
        self.shown.retain(|block, _| keeper.is_shown(*block));
        if std::env::var_os("OPEN_SKY_TELL").is_some() {
            let mut line = format!("CELLS waited {}", u8::from(is_first));
            for window in self.keeper.windows() {
                let cell = window.cell_size();
                let at = eye + Vec3::new(-0.2, 0.75 * cell - 2.0, -2.4);
                let own = window.blocks().find(|block| {
                    let low = block.number.as_vec3() * block.size();
                    at.cmpge(low).all() && at.cmplt(low + block.size()).all()
                });
                let shown = own
                    .and_then(|block| self.shown.get(&block))
                    .copied()
                    .unwrap_or(0.0);
                let ready = own.is_some_and(|block| self.keeper.is_ready(block));
                line += &format!(" | {cell} m shown {shown:.2} own {}", u8::from(ready));
            }
            println!("{line}");
        }
    }

    fn write_uniform(&mut self, queue: &wgpu::Queue) {
        let shown = |block| self.shown.get(&block).copied().unwrap_or_default();
        let (sunlit, detail) = (self.keeper.sunlit(), self.keeper.detail());
        let eye = self.eye.unwrap_or_default();
        let uniform = OpenSkyUniform::new(eye, self.keeper.windows(), shown, sunlit, detail);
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
        state.follow_blocks(ctx.queue, ctx.delta_time, resources.camera_position);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// How far a camera goes, and how long it takes, until a block has faded in.
    fn until_shown(cell: f32, speed: f32) -> [f32; 2] {
        let (mut shown, mut frames) = (0.0, 0.0);
        while shown < 1.0 {
            shown = faded(shown, 1.0 / 60.0, speed / 60.0, cell);
            frames += 1.0;
        }
        [frames * speed / 60.0, frames / 60.0]
    }

    // REQ-RND-156, criterion 5
    #[test]
    fn req_rnd_156_a_block_has_faded_in_before_a_fast_camera_reaches_it() {
        for cell in [0.25, 0.5, 1.0] {
            for speed in [0.0, 5.0, 30.0, 80.0, 160.0] {
                let [gone, seconds] = until_shown(cell, speed);
                assert!(
                    gone < 11.0 * cell,
                    "{gone} m at {speed} m/s, cells of {cell} m"
                );
                let is_slow = speed * FADE < FADE_CELLS * cell;
                assert!(
                    !is_slow || seconds > 0.9 * FADE,
                    "{seconds} s at {speed} m/s"
                );
            }
        }
    }
}
