//! The clock of the frame (REQ-CORE-013).

use crate::ecs::{ResMut, World};
use crate::Time;
use std::time::{Duration, Instant};

/// Where the length of a frame comes from.
///
/// An app reads the clock of the machine. A test sets the length of the frames, so that two
/// runs are the same:
///
/// ```
/// use std::time::Duration;
/// use vibe_core::{App, Clock, Time};
///
/// let mut app = App::new();
/// app.insert_resource(Clock::with_frames_of(Duration::from_millis(20)));
/// app.update();
/// app.update();
/// assert_eq!(app.world().resource::<Time>().elapsed(), Duration::from_millis(40));
/// ```
#[derive(Debug, Clone)]
pub struct Clock {
    /// The length of every frame, when a test or a tool has set it.
    set: Option<Duration>,
    /// When the frame before this one started, by the clock of the machine.
    last_frame: Option<Instant>,
    max_frame: Duration,
    /// Whether no time passes.
    held: bool,
}
crate::resource!(Clock);

impl Default for Clock {
    fn default() -> Self {
        Self {
            set: None,
            last_frame: None,
            max_frame: Duration::from_millis(250),
            held: false,
        }
    }
}

impl Clock {
    /// A clock that gives every frame the same length and does not read the machine's.
    #[must_use]
    pub fn with_frames_of(length: Duration) -> Self {
        Self {
            set: Some(length),
            ..Self::default()
        }
    }

    /// Sets the length of the frames from now on. The clock of the machine is not read.
    pub fn set_frame(&mut self, length: Duration) {
        self.set = Some(length);
    }

    /// The length of every frame, when it was set with [`Self::set_frame`] or
    /// [`Self::with_frames_of`]; `None` while the clock of the machine is read.
    #[must_use]
    pub fn frame(&self) -> Option<Duration> {
        self.set
    }

    /// Reads the clock of the machine again, from the next frame on. That frame has a length
    /// of zero, as the first frame of an app has.
    pub fn use_machine(&mut self) {
        self.set = None;
        self.last_frame = None;
    }

    /// The longest frame that systems are told about. The default is 250 ms.
    #[must_use]
    pub fn max_frame(&self) -> Duration {
        self.max_frame
    }

    /// Sets the longest frame that systems are told about. A frame that took longer, such
    /// as one in which the window was moved, counts as this long.
    pub fn set_max_frame(&mut self, max_frame: Duration) {
        self.max_frame = max_frame;
    }

    /// Whether no time passes: every frame has a length of zero, and no fixed step runs.
    /// [`hold_time`] sets it.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Stops the time from the next frame on, or lets it go on. The frame of the call keeps
    /// its length; [`hold_time`] takes it back.
    pub fn hold(&mut self, on: bool) {
        self.held = on;
    }

    /// The length of the frame that starts now.
    fn next_frame(&mut self) -> Duration {
        let length = match self.set {
            Some(length) => length,
            None => {
                let now = Instant::now();
                let last = self.last_frame.replace(now);
                last.map_or(Duration::ZERO, |last| now.duration_since(last))
            }
        };
        if self.held {
            return Duration::ZERO;
        }
        length.min(self.max_frame)
    }
}

/// Stops the time of the world, or lets it go on. While it stands, [`Time::delta`] is zero and
/// no fixed step runs, already in the frame of the call if that is in the phase `Input`. The
/// time that stood is not caught up. The engine holds it while a new scene is prepared behind
/// the picture of the one before.
///
/// ```
/// use std::time::Duration;
/// use vibe_core::{hold_time, App, Clock, Time};
///
/// let mut app = App::new();
/// app.insert_resource(Clock::with_frames_of(Duration::from_millis(20)));
/// hold_time(app.world_mut(), true);
/// app.update();
/// assert_eq!(app.world().resource::<Time>().elapsed(), Duration::ZERO);
/// hold_time(app.world_mut(), false);
/// app.update();
/// assert_eq!(app.world().resource::<Time>().elapsed(), Duration::from_millis(20));
/// ```
pub fn hold_time(world: &mut World, on: bool) {
    if let Some(mut clock) = world.get_resource_mut::<Clock>() {
        clock.held = on;
    }
    if on {
        if let Some(mut time) = world.get_resource_mut::<Time>() {
            time.take_frame_back();
        }
    }
}

/// The system of the phase `Input` that writes [`Time`] for the frame.
pub(crate) fn advance_time(mut clock: ResMut<Clock>, mut time: ResMut<Time>) {
    let length = clock.next_frame();
    time.update(length);
}
