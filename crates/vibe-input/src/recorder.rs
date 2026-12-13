//! The recorder of input (REQ-INPUT-013).

use std::time::{Duration, Instant};

use vibe_core::ecs::{EventReader, OptionalRes, Res, ResMut};
use vibe_core::{Clock, FixedTime, WindowHandle, WindowReport};

use crate::InputRecording;

/// Records the input of a run, frame by frame, for [`InputPlayer`](crate::InputPlayer) to
/// play again.
///
/// From the first frame after [`Self::start`] until [`Self::stop`], each frame keeps the
/// reports of input that its systems see, and is one fixed step long
/// ([`FixedTime::step`]), whatever the clock of the machine says. With a window, a frame that
/// took less than one step waits for the rest, so that the game runs at its real speed on a
/// fast display; without one, no frame waits.
///
/// ```
/// use vibe_core::{App, KeyCode, WindowReport};
/// use vibe_input::{InputPlugin, InputRecorder};
///
/// let mut app = App::new();
/// app.add_plugin(InputPlugin);
/// app.world_mut().resource_mut::<InputRecorder>().start();
/// app.world_mut().send_event(WindowReport::Key { key: KeyCode::W, pressed: true });
/// app.update();
/// app.update();
///
/// let recording = app.world_mut().resource_mut::<InputRecorder>().stop();
/// assert_eq!(recording.frame_count(), 2);
/// assert_eq!(recording.reports(0).len(), 1);
/// ```
#[derive(Debug, Default)]
pub struct InputRecorder {
    state: State,
    /// The lengths of the frames of the clock before the start, to put back after the stop.
    clock_before: Option<ClockFrames>,
    /// The lengths to put back into the clock in the next frame, after a stop.
    put_back: Option<ClockFrames>,
    /// When the last recorded frame started, by the clock of the machine.
    last_frame: Option<Instant>,
}
vibe_core::resource!(InputRecorder);

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    Starting,
    Recording(InputRecording),
}

impl InputRecorder {
    /// Starts a recording with the next frame. During a recording, starts a new one.
    pub fn start(&mut self) {
        self.state = State::Starting;
    }

    /// Ends the recording and gives it: every frame since the start. Without a recording, a
    /// recording of no frames. From the next frame, the clock gives the frames the lengths
    /// that it gave before the start.
    pub fn stop(&mut self) -> InputRecording {
        let recording = match std::mem::take(&mut self.state) {
            State::Recording(recording) => recording,
            State::Idle | State::Starting => InputRecording::new(FixedTime::default().step()),
        };
        if let Some(before) = self.clock_before.take() {
            self.put_back = Some(before);
        }
        self.last_frame = None;
        recording
    }

    /// Whether a recording runs, or starts with the next frame.
    #[must_use]
    pub fn is_recording(&self) -> bool {
        !matches!(self.state, State::Idle)
    }

    /// Waits until one step has passed since the last recorded frame started.
    fn pace(&mut self, step: Duration) {
        let took = self.last_frame.map(|last| last.elapsed());
        if let Some(rest) = took.and_then(|took| step.checked_sub(took)) {
            std::thread::sleep(rest);
        }
        self.last_frame = Some(Instant::now());
    }
}

/// The lengths that a clock gives the frames: one set length, or those of the machine.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClockFrames(Option<Duration>);

impl ClockFrames {
    /// The lengths that the clock gives now.
    pub(crate) fn of(clock: &Clock) -> Self {
        Self(clock.frame())
    }

    /// Gives the clock these lengths again.
    pub(crate) fn put_back(self, clock: &mut Clock) {
        match self.0 {
            Some(length) => clock.set_frame(length),
            None => clock.use_machine(),
        }
    }
}

/// The system at the start of the phase `Input`, before the clock, that records the reports of
/// input of the frame.
pub(crate) fn record_input(
    mut recorder: ResMut<InputRecorder>,
    mut clock: ResMut<Clock>,
    fixed: Res<FixedTime>,
    window: OptionalRes<WindowHandle>,
    mut reports: EventReader<WindowReport>,
) {
    // Read in every frame, so that a recording starts with the reports of its own frame.
    let input: Vec<WindowReport> = reports.read().filter(|r| r.is_input()).copied().collect();
    let recorder = &mut *recorder;
    if let Some(frames) = recorder.put_back.take() {
        frames.put_back(&mut clock);
    }
    if matches!(recorder.state, State::Starting) {
        recorder.clock_before.get_or_insert(ClockFrames::of(&clock));
        recorder.state = State::Recording(InputRecording::new(fixed.step()));
    }
    let State::Recording(recording) = &mut recorder.state else {
        return;
    };
    let step = recording.step();
    clock.set_frame(step);
    recording.push_frame(input);
    if window.get().is_some() {
        recorder.pace(step);
    }
}
