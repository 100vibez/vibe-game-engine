//! The recorder of input (REQ-INPUT-013).

use std::time::{Duration, Instant};

use vibe_core::ecs::{EventReader, OptionalRes, Res, ResMut};
use vibe_core::{Clock, FixedTime, GamepadChange, TouchPhase, WindowHandle, WindowReport};

use crate::gamepad::is_valid;
use crate::{InputLoads, InputRecording};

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
    loads: InputLoads,
    /// The lengths of the frames of the clock before the start, to put back after the stop.
    clock_before: Option<ClockFrames>,
    /// The lengths to put back into the clock in the next frame, after a stop.
    put_back: Option<ClockFrames>,
    /// When the last recorded frame started, by the clock of the machine.
    last_frame: Option<Instant>,
    /// What was let go of while the steps waited, and where the pointer went, for the next step.
    waited: Vec<WindowReport>,
}
vibe_core::resource!(InputRecorder);

/// While this is there, a recording takes no step: neither the recorder nor the player. The
/// engine puts it into the world while the first picture of a game is prepared, which takes
/// another number of frames on every computer.
#[derive(Debug, Default)]
pub struct StepsWait;
vibe_core::resource!(StepsWait);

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
        self.loads = InputLoads::default();
        self.waited.clear();
        self.state = State::Starting;
    }

    /// Record game steps in version 2. Declare each load through [Self::loads].
    pub fn start_with_loads(&mut self) {
        self.start();
        self.loads = InputLoads::new();
    }

    /// Requests, live loading controls and the reason for an interrupted run.
    pub fn loads(&mut self) -> &mut InputLoads {
        &mut self.loads
    }

    pub(crate) fn steps(&self) -> bool {
        self.loads.enabled && self.is_recording()
    }

    /// Whether the next frame is the first one of a recording.
    pub(crate) fn is_starting(&self) -> bool {
        matches!(self.state, State::Starting) && self.is_recording()
    }

    /// Ends the recording and gives it: every frame since the start. Without a recording, a
    /// recording of no frames. From the next frame, the clock gives the frames the lengths
    /// that it gave before the start.
    pub fn stop(&mut self) -> InputRecording {
        let mut recording = match std::mem::take(&mut self.state) {
            State::Recording(recording) => recording,
            State::Idle | State::Starting => InputRecording::new(FixedTime::default().step()),
        };
        if self.loads.enabled {
            recording
                .waits
                .get_or_insert_default()
                .extend(self.loads.take_wait());
            self.loads.stop();
        }
        if let Some(before) = self.clock_before.take() {
            self.put_back = Some(before);
        }
        self.last_frame = None;
        self.waited.clear();
        recording
    }

    /// Whether a recording runs, or starts with the next frame.
    #[must_use]
    pub fn is_recording(&self) -> bool {
        !matches!(self.state, State::Idle) && self.loads.failure().is_none()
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

/// Whether the report still counts after a wait: the end of a press or a touch, and the place
/// of the pointer. A press does not: the engine lets go of everything when the wait ends.
pub(crate) fn outlasts_wait(report: &WindowReport) -> bool {
    match report {
        WindowReport::Key { pressed, .. } | WindowReport::MouseButton { pressed, .. } => !pressed,
        WindowReport::Touch { phase, .. } => {
            matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
        }
        WindowReport::Focused(focused) => !focused,
        WindowReport::PointerMoved { .. } => true,
        // Where its sticks and triggers stand is asked for again after the wait.
        WindowReport::Gamepad { change, .. } => matches!(
            change,
            GamepadChange::Connected
                | GamepadChange::Removed
                | GamepadChange::Button { pressed: false, .. }
        ),
        _ => false,
    }
}

/// Whether a report is input that a recording can keep. A value that is no number changes
/// nothing in the game, and a file has no way to write it.
fn counts(report: &WindowReport) -> bool {
    match report {
        WindowReport::Gamepad { change, .. } => is_valid(change),
        report => report.is_input(),
    }
}

/// The system at the start of the phase `Input`, before the clock, that records the reports of
/// input of the frame.
pub(crate) fn record_input(
    mut recorder: ResMut<InputRecorder>,
    mut clock: ResMut<Clock>,
    fixed: Res<FixedTime>,
    window: OptionalRes<WindowHandle>,
    wait: OptionalRes<StepsWait>,
    mut reports: EventReader<WindowReport>,
) {
    // Read in every frame, so that a recording starts with the reports of its own frame.
    let input: Vec<WindowReport> = reports.read().filter(|r| counts(r)).copied().collect();
    let recorder = &mut *recorder;
    if let Some(frames) = recorder.put_back.take() {
        frames.put_back(&mut clock);
    }
    if recorder.loads.failure().is_some() {
        if let Some(before) = recorder.clock_before.take() {
            before.put_back(&mut clock);
        }
        return;
    }
    if matches!(recorder.state, State::Starting) {
        recorder.clock_before.get_or_insert(ClockFrames::of(&clock));
        recorder.state = State::Recording(InputRecording::new(fixed.step()));
    }
    let State::Recording(recording) = &mut recorder.state else {
        return;
    };
    if recorder.loads.enabled && recorder.loads.waiting() {
        clock.set_frame(Duration::ZERO);
        recorder.last_frame = None;
        return;
    }
    if wait.get().is_some() {
        recorder
            .waited
            .extend(input.into_iter().filter(outlasts_wait));
        recorder.last_frame = None;
        return;
    }
    if recorder.loads.enabled {
        recording
            .waits
            .get_or_insert_default()
            .extend(recorder.loads.advance());
    }
    let step = recording.step();
    clock.set_frame(step);
    let mut reports = std::mem::take(&mut recorder.waited);
    reports.extend(input);
    recording.push_frame(reports);
    if window.get().is_some() {
        recorder.pace(step);
    }
}
