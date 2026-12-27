//! The time of the world, which a game stops, sets and saves (REQ-CORE-035).

use crate::FixedTime;
use std::time::Duration;

/// The time in the world of a game: one clock for everything that depends on time, such as
/// a gust, a ring that closes or the movement of plants.
///
/// It moves on by one step in each run of the phase
/// [`Phase::FixedStep`](crate::Phase::FixedStep), before the systems of that phase, so it
/// does not depend on the rate of the display. A new app has it at zero, running.
///
/// [`Time`](crate::Time) is another thing: the time since the program started, which goes
/// on whatever the game does.
///
/// A thing whose state follows from [`now`](Self::now) alone needs no history: loaded again
/// after a minute, it is where it would be if it had stayed. To save the time of a world,
/// keep `now` and give it to [`set`](Self::set) later.
///
/// ```
/// use std::time::Duration;
/// use vibe_core::{App, Clock, FixedTime, WorldClock};
///
/// let mut app = App::new();
/// let step = app.world().resource::<FixedTime>().step();
/// app.insert_resource(Clock::with_frames_of(step));
///
/// let saved = Duration::from_secs(90);
/// app.world_mut().resource_mut::<WorldClock>().set(saved);
/// app.update();
/// assert_eq!(app.world().resource::<WorldClock>().now(), saved + step);
/// ```
#[derive(Debug, Clone, Default)]
pub struct WorldClock {
    now: Duration,
    /// The time before the last step.
    before: Duration,
    paused: bool,
}
crate::resource!(WorldClock);

impl WorldClock {
    /// The time of the world at the last step. A system of the fixed step reads the time at
    /// the end of its own step.
    #[must_use]
    pub fn now(&self) -> Duration {
        self.now
    }

    /// The time of the world in the picture of this frame, between the last two steps.
    ///
    /// A system that draws uses it, so that what it moves is as smooth as what physics moves
    /// ([`StepPoses`](crate::StepPoses)) and belongs to the same moment.
    #[must_use]
    pub fn drawn(&self, fixed: &FixedTime) -> Duration {
        let passed = self.now.saturating_sub(self.before);
        self.before + passed.mul_f64(f64::from(fixed.interpolation().clamp(0.0, 1.0)))
    }

    /// Sets the time, for example to that of a saved game. It may be earlier than now. The
    /// picture is at that time at once, without a way there.
    pub fn set(&mut self, now: Duration) {
        self.now = now;
        self.before = now;
    }

    /// Stops the clock at the last step. Everything else goes on: physics, systems and
    /// [`Time`](crate::Time).
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Lets a stopped clock go on from where it is.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Whether the clock is stopped.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Moves the clock on by one fixed step, if it is not stopped.
    pub(crate) fn advance(&mut self, step: Duration) {
        self.before = self.now;
        if !self.paused {
            self.now = self.now.saturating_add(step);
        }
    }
}
