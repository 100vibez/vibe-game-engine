//! The player of recorded input (REQ-INPUT-015, REQ-INPUT-016).

use std::path::Path;
use std::time::Duration;

use vibe_core::ecs::{EventWriter, OptionalRes, ResMut};
use vibe_core::{Clock, FixedTime, InputSource, KeyCode, MouseButton, TouchPhase, WindowReport};

use crate::gamepad_line::GamepadLine;
use crate::recorder::{ClockFrames, StepsWait};
use crate::{Gamepads, InputLoads, InputRecording, RecordingError};

/// Plays a recording of input in place of the devices of the window, one frame of the
/// recording in each frame, and each frame one fixed step of the recording long.
///
/// The reports of frame n of the recording reach the systems in the n-th frame after
/// [`Self::play`], counted from 0, as if the window had given them. While it plays, the
/// window's reports of input are held back ([`InputSource`]), `FixedTime::step` is the step of
/// the recording, and the clock of the machine is not read. In the frame after the last one,
/// the window's input comes back, the keys, buttons and touches that the recording left down
/// are released, and the clock and the step are as they were.
///
/// ```
/// use vibe_core::App;
/// use vibe_input::{InputPlayer, InputPlugin, InputRecording};
///
/// let text = r#"{"step_nanos": 16666666, "frame_count": 3, "frames": []}"#;
/// let recording = InputRecording::from_json(text).expect("a recording");
///
/// let mut app = App::new();
/// app.add_plugin(InputPlugin);
/// app.world_mut().resource_mut::<InputPlayer>().play(recording);
/// while !app.world().resource::<InputPlayer>().has_ended() {
///     app.update();
/// }
/// assert_eq!(app.world().resource::<InputPlayer>().frames_played(), 3);
/// ```
#[derive(Debug, Default)]
pub struct InputPlayer {
    recording: Option<InputRecording>,
    /// Whether `play` was called and its first frame has not started yet.
    starting: bool,
    played: u64,
    ended: bool,
    /// The clock's frame length and the fixed step before the playing, while it holds them.
    before: Option<(ClockFrames, Duration, InputSource)>,
    held: Held,
    pub(crate) returning: Vec<WindowReport>,
    loads: InputLoads,
    /// How often a playing was asked for.
    asked: u64,
}
vibe_core::resource!(InputPlayer);

impl InputPlayer {
    /// Plays a recording from the next frame on. A recording that plays already is dropped.
    /// For version 2 this refuses playback and sets [InputLoads::failure].
    pub fn play(&mut self, recording: InputRecording) {
        self.begin(recording, false);
    }

    /// Play a version 2 recording. Declare each load through [Self::loads].
    /// Check its failure as well as [Self::has_ended].
    pub fn play_with_loads(&mut self, recording: InputRecording) {
        self.begin(recording, true);
    }

    fn begin(&mut self, recording: InputRecording, loads: bool) {
        self.stop();
        self.returning.clear();
        self.loads = InputLoads::default();
        self.played = 0;
        if loads != recording.waits.is_some() {
            self.loads.reject("recording", "wrong playback mode");
            return;
        }
        if let Err(reason) = recording.validate() {
            self.loads.reject("recording", &reason);
            return;
        }
        if loads {
            self.loads = InputLoads::new();
        }
        self.recording = Some(recording);
        self.starting = true;
        self.asked += 1;
    }

    /// Reads a recording from a file and plays it from the next frame on. When the file cannot
    /// be read, nothing changes and the reason is returned.
    pub fn play_file(&mut self, path: impl AsRef<Path>) -> Result<(), RecordingError> {
        let recording = InputRecording::read_file(path)?;
        if recording.waits.is_some() {
            return Err(RecordingError::Invalid(
                "use play_with_loads for version 2".into(),
            ));
        }
        self.play(recording);
        Ok(())
    }

    /// Ends the playing. From the next frame on, the input comes from the window again.
    pub fn stop(&mut self) {
        if self.steps() {
            self.loads.stop();
        }
        self.recording = None;
        self.starting = false;
        self.ended = false;
    }

    /// Requests, live loading controls and the reason for an interrupted run.
    pub fn loads(&mut self) -> &mut InputLoads {
        &mut self.loads
    }

    pub(crate) fn returning_to_window(&self) -> bool {
        self.loads.was_started()
            && !self.is_playing()
            && matches!(self.before, Some((_, _, InputSource::Window)))
    }

    /// The number of the playing that was asked for and did not end.
    pub(crate) fn playing(&self) -> Option<u64> {
        self.is_playing().then_some(self.asked)
    }

    /// Whether the next frame is the first one that plays.
    // Nothing reads a gamepad in a browser yet (ADR-0238), or without the feature.
    #[cfg(all(feature = "gamepad", not(target_arch = "wasm32")))]
    pub(crate) fn is_starting(&self) -> bool {
        self.starting
    }

    /// Whether a load begins in this frame.
    pub(crate) fn enters_load(&self) -> bool {
        self.steps() && self.loads.enters()
    }

    /// Whether this frame is one of a load.
    pub(crate) fn waits(&self) -> bool {
        self.steps() && self.loads.waiting()
    }

    pub(crate) fn steps(&self) -> bool {
        self.loads.enabled && self.is_playing()
    }

    pub(crate) fn prepare_loads(&mut self) -> &mut InputLoads {
        let expected = self
            .recording
            .as_ref()
            .and_then(|r| r.waits.as_ref())
            .and_then(|waits| {
                waits
                    .binary_search_by_key(&self.played, |w| w.step)
                    .ok()
                    .map(|i| &waits[i])
            });
        self.loads.check(expected);
        if expected.is_some() {
            self.held = Held::default();
        }
        &mut self.loads
    }

    fn restore(
        &mut self,
        reports: &mut EventWriter<WindowReport>,
        clock: &mut Clock,
        fixed: &mut FixedTime,
        source: &mut InputSource,
    ) {
        if let Some((frame, step, prior_source)) = self.before.take() {
            for report in self.held.release() {
                reports.send(report);
            }
            // Fresh presses follow the releases, even for the same key.
            for report in self.returning.drain(..) {
                reports.send(report);
            }
            frame.put_back(clock);
            fixed.set_step(step);
            *source = prior_source;
        }
    }

    /// Whether a recording plays: from [`Self::play`] until it has ended or [`Self::stop`].
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.recording.is_some() && !self.ended && self.loads.failure().is_none()
    }

    /// Whether the recording has ended: true from the frame that plays its last frame, also
    /// for the systems of that frame, until the next `play` or `stop`.
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.ended && self.loads.failure().is_none()
    }

    /// The number of frames of the recording that were played.
    #[must_use]
    pub fn frames_played(&self) -> u64 {
        self.played
    }

    /// The number of frames of the recording, or 0 without one.
    #[must_use]
    pub fn frame_count(&self) -> u64 {
        self.recording
            .as_ref()
            .map_or(0, InputRecording::frame_count)
    }
}

/// The keys, buttons and touches that the reports played so far left down.
#[derive(Debug, Default)]
struct Held {
    keys: Vec<KeyCode>,
    buttons: Vec<MouseButton>,
    touches: Vec<(u64, f32, f32)>,
}

impl Held {
    fn note(&mut self, report: &WindowReport, with_loads: bool) {
        match *report {
            WindowReport::Key { key, pressed } => note_down(&mut self.keys, key, pressed),
            WindowReport::MouseButton { button, pressed } => {
                note_down(&mut self.buttons, button, pressed);
            }
            WindowReport::Touch { id, x, y, phase } => {
                self.touches.retain(|touch| touch.0 != id);
                if matches!(phase, TouchPhase::Started | TouchPhase::Moved) {
                    self.touches.push((id, x, y));
                }
            }
            WindowReport::Focused(false) if with_loads => *self = Self::default(),
            _ => {}
        }
    }

    /// The reports that release everything that is down, in the order it went down.
    fn release(&mut self) -> Vec<WindowReport> {
        let keys = self.keys.drain(..).map(|key| WindowReport::Key {
            key,
            pressed: false,
        });
        let buttons = self
            .buttons
            .drain(..)
            .map(|button| WindowReport::MouseButton {
                button,
                pressed: false,
            });
        let touches = self
            .touches
            .drain(..)
            .map(|(id, x, y)| WindowReport::Touch {
                id,
                x,
                y,
                phase: TouchPhase::Cancelled,
            });
        keys.chain(buttons).chain(touches).collect()
    }
}

fn note_down<T: PartialEq>(down: &mut Vec<T>, item: T, pressed: bool) {
    down.retain(|held| *held != item);
    if pressed {
        down.push(item);
    }
}

/// The system first in the phase `Input`, before the clock, that sends the reports of the
/// frame of the recording that plays.
pub(crate) fn play_input(
    mut player: ResMut<InputPlayer>,
    mut clock: ResMut<Clock>,
    mut fixed: ResMut<FixedTime>,
    mut source: ResMut<InputSource>,
    mut line: ResMut<GamepadLine>,
    mut pads: ResMut<Gamepads>,
    wait: OptionalRes<StepsWait>,
    mut reports: EventWriter<WindowReport>,
) {
    let player = &mut *player;
    if std::mem::take(&mut player.starting) {
        // A recording that played already leaves nothing down for the new one.
        for report in player.held.release() {
            reports.send(report);
        }
        player
            .before
            .get_or_insert((ClockFrames::of(&clock), fixed.step(), *source));
        *source = InputSource::Recording;
    }
    let Some(recording) = player.recording.as_ref().filter(|_| player.is_playing()) else {
        player.restore(&mut reports, &mut clock, &mut fixed, &mut source);
        return;
    };
    if player.played < recording.frame_count() {
        if player.loads.enabled && player.loads.waiting() {
            clock.set_frame(Duration::ZERO);
            return;
        }
        if wait.get().is_some() {
            return;
        }
        if player.loads.enabled {
            player.loads.advance();
        }
        clock.set_frame(recording.step());
        fixed.set_step(recording.step());
        for report in recording.reports(player.played) {
            if let WindowReport::Gamepad { pad, change } = *report {
                line.apply(&mut pads, (pad, change));
                continue;
            }
            player.held.note(report, player.loads.enabled);
            reports.send(*report);
        }
        player.played += 1;
    }
    player.ended = player.played >= recording.frame_count();
    if player.ended {
        player.loads.finish();
    }
}
