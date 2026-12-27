//! The fixed step of the frame (REQ-CORE-002).

use crate::step_poses::{note_end_of_steps, note_start_of_steps};
use crate::{Time, WorldClock};
use std::time::Duration;

/// The rate of the phase [`Phase::FixedStep`](crate::Phase::FixedStep).
///
/// The phase runs zero or more times in a frame, so that its systems run once for each
/// `step` of time whatever the rate of the display. A system of that phase reads the step
/// from [`Time::delta`].
///
/// ```
/// use std::time::Duration;
/// use vibe_core::{App, FixedTime};
///
/// let mut app = App::new();
/// app.world_mut()
///     .resource_mut::<FixedTime>()
///     .set_step(Duration::from_secs_f64(1.0 / 120.0));
/// ```
#[derive(Debug, Clone)]
pub struct FixedTime {
    step: Duration,
    max_steps: u32,
    /// Time of past frames that no step has used yet. Always less than `step` after a frame.
    waiting: Duration,
}
crate::resource!(FixedTime);

impl Default for FixedTime {
    fn default() -> Self {
        Self {
            step: Duration::from_secs(1) / 60,
            max_steps: 8,
            waiting: Duration::ZERO,
        }
    }
}

impl FixedTime {
    /// The length of one step. The default is 1/60 of a second.
    #[must_use]
    pub fn step(&self) -> Duration {
        self.step
    }

    /// Sets the length of one step.
    ///
    /// # Panics
    ///
    /// Panics when the step is zero.
    pub fn set_step(&mut self, step: Duration) {
        assert!(!step.is_zero(), "the fixed step cannot be zero");
        self.step = step;
    }

    /// The largest number of steps in one frame. The default is 8.
    #[must_use]
    pub fn max_steps(&self) -> u32 {
        self.max_steps
    }

    /// Sets the largest number of steps in one frame. After a frame that is longer than
    /// that many steps, the rest of its time is dropped: the game slows down and does not
    /// try to catch up.
    pub fn set_max_steps(&mut self, max_steps: u32) {
        self.max_steps = max_steps;
    }

    /// How far the frame is between the last step and the next one, from 0 to 1.
    ///
    /// A system that draws uses it to place a thing between its last two fixed states. The
    /// renderer does this for what physics moves; see [`StepPoses`](crate::StepPoses).
    #[must_use]
    pub fn interpolation(&self) -> f32 {
        self.waiting.as_secs_f32() / self.step.as_secs_f32()
    }

    /// Adds the time of a frame, and gives the number of steps to run in it.
    pub(crate) fn take_steps(&mut self, frame: Duration) -> u32 {
        self.waiting += frame;
        let due = self.waiting.as_nanos() / self.step.as_nanos();
        if due > u128::from(self.max_steps) {
            self.waiting = Duration::ZERO;
            return self.max_steps;
        }
        let steps = due as u32;
        self.waiting -= self.step * steps;
        steps
    }
}

/// Runs `run_step` for each fixed step of this frame, with the step as the time that systems
/// read from [`Time`]. Gives the number of steps.
pub(crate) fn run_fixed_steps(
    world: &mut crate::World,
    mut run_step: impl FnMut(&mut crate::World),
) -> u32 {
    let frame = world.resource::<Time>().delta();
    let (steps, step) = {
        let mut fixed = world.resource_mut::<FixedTime>();
        (fixed.take_steps(frame), fixed.step())
    };
    if steps == 0 {
        return 0;
    }
    world.resource_mut::<Time>().set_delta(step);
    note_start_of_steps(world);
    for _ in 0..steps {
        if let Some(mut clock) = world.get_resource_mut::<WorldClock>() {
            clock.advance(step);
        }
        run_step(world);
    }
    note_end_of_steps(world);
    world.resource_mut::<Time>().set_delta(frame);
    steps
}
