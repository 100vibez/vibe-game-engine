//! A trace of the frames around a change of scene, for the measurement of REQ-DEMO-005,
//! criterion 4 (ADR-0166, decision 6).
//!
//! A game that inserts [`FrameTrace`] as a resource gets, for each frame, monotonic
//! nanoseconds at the entry of the frame and just before and after the picture is handed to
//! the window, how long the frame waited for the surface of the window, the matrices of the
//! camera before the jitter of temporal antialiasing, and what happened to changes of scene
//! in that frame. The interval between two pictures is taken between pictures whose
//! matrices differ: a picture with the matrices of the last one shows the same view again. Without the resource the
//! engine records nothing. The records stay in memory; the game writes them after the run.

use std::time::Instant;

use vibe_core::ecs::{ResMut, World};

use crate::scenes::SceneRequest;

/// What happened to a scene in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceEvent {
    /// The scene was asked for in the background.
    Requested(SceneRequest),
    /// The thread returned what it read of the scene.
    Read(SceneRequest),
    /// The last unit of the scene was put into the world.
    LastUnitPut(SceneRequest),
    /// No entity of a staged change waits for an asset any more.
    AssetsReady(SceneRequest),
    /// The change took the place of the scenes before it. The picture may still be the one
    /// of the scenes before.
    HandedOver(SceneRequest),
    /// The picture of this frame is the first of the change.
    Shown(SceneRequest),
}

/// One frame of the trace. The times are nanoseconds since the trace was made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameRecord {
    /// The number of the frame, counted from the first one that was traced.
    pub frame: u64,
    /// The entry of the frame: just after its clock, before what the window reported.
    pub entry_ns: u64,
    /// Just before the picture was handed to the window, if the frame showed one.
    pub before_present_ns: Option<u64>,
    /// Just after the picture was handed to the window.
    pub after_present_ns: Option<u64>,
    /// How long the frame waited for the surface of the window to draw into. It is part of
    /// the interval between pictures, and is reported here on its own as well.
    pub acquire_wait_ns: Option<u64>,
    /// The view matrix of the camera of the picture, columns first.
    pub view: Option<[f32; 16]>,
    /// The projection of the camera of the picture before the jitter of temporal
    /// antialiasing, columns first.
    pub projection: Option<[f32; 16]>,
    /// What happened to scenes in the frame.
    pub events: Vec<TraceEvent>,
}

/// The trace of the frames, while it is a resource.
#[derive(Debug)]
pub struct FrameTrace {
    start: Instant,
    records: Vec<FrameRecord>,
}
vibe_core::resource!(FrameTrace);

impl Default for FrameTrace {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            records: Vec::new(),
        }
    }
}

impl FrameTrace {
    /// The frames traced so far, the first one first.
    #[must_use]
    pub fn records(&self) -> &[FrameRecord] {
        &self.records
    }

    fn now(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }

    fn enter(&mut self) {
        let frame = self.records.len() as u64;
        let entry_ns = self.now();
        self.records.push(FrameRecord {
            frame,
            entry_ns,
            ..FrameRecord::default()
        });
    }

    fn current(&mut self) -> Option<&mut FrameRecord> {
        self.records.last_mut()
    }
}

/// Starts the record of a frame, in the phase `Input` after the clock of the frame.
pub(crate) fn enter_frame(trace: Option<ResMut<FrameTrace>>) {
    if let Some(mut trace) = trace {
        trace.enter();
    }
}

/// Notes an event of a scene in the record of this frame.
pub(crate) fn note(world: &mut World, event: TraceEvent) {
    if let Some(mut trace) = world.get_resource_mut::<FrameTrace>() {
        if let Some(record) = trace.current() {
            record.events.push(event);
        }
    }
}

/// Notes the time just before (`after` false) or just after the picture of this frame is
/// handed to the window.
pub(crate) fn note_present(world: &mut World, after: bool) {
    let Some(mut trace) = world.get_resource_mut::<FrameTrace>() else {
        return;
    };
    let now = trace.now();
    if let Some(record) = trace.current() {
        let slot = if after {
            &mut record.after_present_ns
        } else {
            &mut record.before_present_ns
        };
        *slot = Some(now);
    }
}

/// Notes the matrices of the camera that the picture of this frame is drawn with, before
/// the jitter.
pub(crate) fn note_camera(world: &mut World, view: [f32; 16], projection: [f32; 16]) {
    if let Some(mut trace) = world.get_resource_mut::<FrameTrace>() {
        if let Some(record) = trace.current() {
            record.view = Some(view);
            record.projection = Some(projection);
        }
    }
}

/// Notes how long the frame waited for the surface of the window.
pub(crate) fn note_acquire_wait(world: &mut World, waited: std::time::Duration) {
    if let Some(mut trace) = world.get_resource_mut::<FrameTrace>() {
        if let Some(record) = trace.current() {
            record.acquire_wait_ns = Some(u64::try_from(waited.as_nanos()).unwrap_or(u64::MAX));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-DEMO-005, criterion 4, as G2 rules it: a frame keeps the matrices of its camera
    /// before the jitter and its wait for the surface, and a world without the trace keeps
    /// nothing.
    #[test]
    fn req_demo_005_a_frame_keeps_its_matrices_and_its_wait_for_the_surface() {
        let mut world = World::new();
        note_camera(&mut world, [1.0; 16], [2.0; 16]);
        world.insert_resource(FrameTrace::default());
        world.resource_mut::<FrameTrace>().enter();
        note_camera(&mut world, [1.0; 16], [2.0; 16]);
        note_acquire_wait(&mut world, std::time::Duration::from_micros(3));
        let records = world.resource::<FrameTrace>().records().to_vec();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].view, Some([1.0; 16]));
        assert_eq!(records[0].projection, Some([2.0; 16]));
        assert_eq!(records[0].acquire_wait_ns, Some(3_000));
    }
}
