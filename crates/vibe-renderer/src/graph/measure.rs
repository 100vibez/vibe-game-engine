//! Measuring the passes of a graph while it runs.
//!
//! The executor calls a [`PassHook`] around every pass. One hook runs the passes one at a
//! time and waits for the GPU after each ([`GraphExecutor::measure_with_imports`]); the
//! other notes the times of a normal frame without waiting ([`crate::timing`]).

use std::time::Instant;

use wgpu::{CommandEncoder, Device, Queue};

use super::executor::{GraphExecuteError, GraphExecutor, GraphImports};
use super::imports::taken;

/// Is called by the executor around the passes of a graph.
pub(crate) trait PassHook {
    /// Before the first pass.
    fn before_graph(&mut self, _device: &Device, _queue: &Queue, _encoder: &mut CommandEncoder) {}
    /// Before each pass is recorded.
    fn before_pass(&mut self, _encoder: &mut CommandEncoder) {}
    /// After each pass was recorded, with the name of the pass.
    fn after_pass(
        &mut self,
        _name: &str,
        _device: &Device,
        _queue: &Queue,
        _encoder: &mut CommandEncoder,
    ) {
    }
}

/// Does nothing around the passes.
pub(crate) struct NoHook;

impl PassHook for NoHook {}

/// Time of one pass that was run on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct PassTime {
    /// Name of the pass.
    pub name: String,
    /// Time that the CPU took to record it.
    pub record: std::time::Duration,
    /// Time from the beginning of recording until the GPU was done.
    pub total: std::time::Duration,
}

/// Runs every pass on its own and waits for the GPU after it.
#[derive(Default)]
struct WaitEachPass {
    unconfirmed: bool,
    times: Vec<PassTime>,
    start: Option<Instant>,
}

impl PassHook for WaitEachPass {
    fn before_graph(&mut self, device: &Device, queue: &Queue, encoder: &mut CommandEncoder) {
        // What was recorded before the first pass does not belong to it.
        self.unconfirmed |= !finish_and_wait(device, queue, encoder);
    }

    fn before_pass(&mut self, _encoder: &mut CommandEncoder) {
        self.start = Some(Instant::now());
    }

    fn after_pass(
        &mut self,
        name: &str,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
    ) {
        let start = self.start.take().unwrap_or_else(Instant::now);
        let record = start.elapsed();
        self.unconfirmed |= !finish_and_wait(device, queue, encoder);
        self.times.push(PassTime {
            name: name.to_string(),
            record,
            total: start.elapsed(),
        });
    }
}

/// Runs what was recorded, waits for the GPU, and starts a new recording. Whether the queue
/// took the commands and the GPU finished them.
fn finish_and_wait(device: &Device, queue: &Queue, encoder: &mut CommandEncoder) -> bool {
    let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Measured Pass"),
    });
    let submitted = queue.submit([std::mem::replace(encoder, next).finish()]);
    if let Err(err) = device.poll(wgpu::PollType::wait_indefinitely()) {
        log::warn!("The GPU did not finish a measured pass: {err}");
        return false;
    }
    taken(submitted) != Some(false)
}

impl GraphExecutor {
    /// Executes the compiled graph one pass at a time, and measures each.
    ///
    /// Waiting for the GPU after each pass takes time itself, and passes cannot
    /// overlap. The sum is therefore larger than the time of a normal frame.
    pub fn measure_with_imports(
        &mut self,
        device: &Device,
        queue: &Queue,
        imports: &GraphImports<'_>,
    ) -> Result<Vec<PassTime>, GraphExecuteError> {
        let mut hook = WaitEachPass::default();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let (textures, buffers) =
            self.compiled
                .build_resource_maps(device, &mut self.pool, imports)?;
        self.compiled
            .execute_passes(device, queue, &mut encoder, &textures, &buffers, &mut hook);
        let last = taken(queue.submit([encoder.finish()]));
        self.pool.recycle();
        // The times of a frame of which a part did not run are not the times of a frame.
        let all = if hook.unconfirmed { Some(false) } else { last };
        imports.settle(all)?;
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(hook.times)
    }

    /// Executes the compiled graph and notes the times of its passes, without waiting for
    /// the GPU. The report arrives in a later frame ([`crate::timing::PassTimer`]).
    pub(super) fn execute_timed(
        &mut self,
        device: &Device,
        queue: &Queue,
        imports: &GraphImports<'_>,
    ) -> Result<(), GraphExecuteError> {
        let (textures, buffers) =
            self.compiled
                .build_resource_maps(device, &mut self.pool, imports)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Graph Encoder"),
        });
        let passes = self.compiled.pass_count();
        let timer = self.timer_mut();
        let mut recording = timer.start_frame(device, queue, passes);
        self.compiled.execute_passes(
            device,
            queue,
            &mut encoder,
            &textures,
            &buffers,
            &mut recording,
        );
        recording.end(&mut encoder);
        let ran = imports.submit(queue, encoder);
        self.pool.recycle();
        // The timer takes no frame that the queue refused: its timestamps were never
        // written. The recording is dropped with its buffers (REQ-RND-107).
        ran?;
        self.timer_mut().finish_frame(recording);
        self.frame_index = self.frame_index.wrapping_add(1);
        Ok(())
    }
}
