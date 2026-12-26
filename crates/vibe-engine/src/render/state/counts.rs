//! What the renderer did in the last frame, and how long it took.

use std::time::Instant;

use vibe_renderer::graph::{GraphExecuteError, GraphImports, PassTime};
use vibe_renderer::pass::PassResources;
use vibe_renderer::timing::FrameTimes;
use vibe_renderer::work::FrameCounts;

use super::super::extraction::ExtractedSceneData;
use super::{GraphPipelineState, RenderState};
use crate::asset_loading::Stores;

/// The name of the step that reads the scene from the world, in [`FrameTimes::steps`].
pub const READ_WORLD: &str = "read world";
/// The name of the step that prepares the data of the frame for the GPU, in
/// [`FrameTimes::steps`].
pub const PREPARE_FRAME: &str = "prepare frame";

impl RenderState {
    /// Returns how much work the last frame that was drawn gave the GPU.
    ///
    /// The counts include what changing the size or the configuration created before it.
    pub fn frame_counts(&self) -> FrameCounts {
        self.context.work.last_frame()
    }

    /// Switches measuring the times of the frame on or off (REQ-RND-014). It is off at
    /// first, and can be switched between any two frames. Switching it off forgets the times.
    pub fn set_measuring(&mut self, on: bool) {
        self.graph_pipeline.executor.timer_mut().set_on(on);
    }

    /// Returns whether the times of the frame are measured.
    pub fn is_measuring(&self) -> bool {
        self.graph_pipeline.executor.timer().is_on()
    }

    /// Returns the times of the newest frame whose times are known, while measuring is on.
    ///
    /// The report has the CPU times of the steps [`READ_WORLD`] and [`PREPARE_FRAME`], and
    /// the CPU and GPU time of every pass of the render graph in the order in which they ran.
    /// The GPU times come back from the GPU without making a frame wait, so the report is
    /// that of a frame some frames ago; [`FrameTimes::frame`] names it, as a
    /// [`Self::frame_index`]. On a device without GPU timers, the GPU times are `None`.
    /// See [`vibe_renderer::timing`].
    pub fn frame_times(&self) -> Option<&FrameTimes> {
        self.graph_pipeline.executor.timer().last()
    }

    /// Uses a new graph. Measuring stays as it was, with the frames that are measured.
    pub(super) fn set_graph_pipeline(&mut self, mut pipeline: GraphPipelineState) {
        let timer = std::mem::take(self.graph_pipeline.executor.timer_mut());
        *pipeline.executor.timer_mut() = timer;
        self.graph_pipeline = pipeline;
    }

    /// Prepares the data of the frame, and notes how long reading the world and preparing
    /// took, if measuring is on.
    pub(super) fn prepare_timed(
        &mut self,
        scene_data: &ExtractedSceneData,
        stores: Stores<'_>,
        delta_time: f32,
    ) -> PassResources {
        let start = Instant::now();
        let mut prepared = self.prepare_resources(scene_data, stores, delta_time);
        // Every recording has a token: that of the kept lamp maps, where there is one.
        prepared.submission = Some(prepared.shadow_submission.clone().unwrap_or_default());
        let prepare = start.elapsed();
        let frame = self.frame_index();
        let timer = self.graph_pipeline.executor.timer_mut();
        timer.begin_frame(frame);
        timer.add_step(READ_WORLD, scene_data.read_time);
        timer.add_step(PREPARE_FRAME, prepare);
        prepared
    }

    /// Runs the passes of the frame. The answer has the time of each if `measure` is set, and
    /// is empty otherwise.
    pub(super) fn run_passes(
        &mut self,
        imports: &GraphImports<'_>,
        measure: bool,
    ) -> Result<Vec<PassTime>, GraphExecuteError> {
        let (device, queue) = (&self.context.device, &self.context.queue);
        let executor = &mut self.graph_pipeline.executor;
        if measure {
            return executor.measure_with_imports(device, queue, imports);
        }
        executor.execute_with_imports(device, queue, imports)?;
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests;
