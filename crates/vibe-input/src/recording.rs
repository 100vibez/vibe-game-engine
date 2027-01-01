//! A recording of input, frame by frame, and its file (REQ-INPUT-013, REQ-INPUT-014).
//!
//! The file is JSON, as every text file that a program writes (ADR-0017), with one line for
//! each frame that has input (ADR-0031).

use std::path::Path;
use std::time::Duration;
use std::{fmt, fs, io};

use crate::loads::Wait;
use serde::{Deserialize, Serialize};
use vibe_core::{GamepadChange, KeyCode, MouseButton, ScrollUnit, TouchPhase, WindowReport};

/// The input of a run: the reports of input of each frame, and the length of the fixed step
/// that each frame had.
///
/// [`InputRecorder`](crate::InputRecorder) makes one, [`InputPlayer`](crate::InputPlayer)
/// plays one. Frames are numbered from 0.
#[derive(Debug, Clone, PartialEq)]
pub struct InputRecording {
    pub(crate) waits: Option<Vec<Wait>>,
    step: Duration,
    frame_count: u64,
    /// The frames that have input, in the order of their numbers.
    frames: Vec<(u64, Vec<WindowReport>)>,
}

impl InputRecording {
    /// A recording of no frames, with frames of `step`.
    pub(crate) fn new(step: Duration) -> Self {
        Self {
            waits: None,
            step,
            frame_count: 0,
            frames: Vec::new(),
        }
    }

    /// Adds a frame with its reports of input.
    pub(crate) fn push_frame(&mut self, reports: Vec<WindowReport>) {
        if !reports.is_empty() {
            self.frames.push((self.frame_count, reports));
        }
        self.frame_count += 1;
    }

    /// The length of each frame: the fixed step of the run.
    #[must_use]
    pub fn step(&self) -> Duration {
        self.step
    }

    /// The number of frames, the frames without input included.
    #[must_use]
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// The reports of input of a frame, in the order in which the systems saw them. Empty for
    /// a frame without input, and for a number past the last frame.
    #[must_use]
    pub fn reports(&self, frame: u64) -> &[WindowReport] {
        self.frames
            .binary_search_by_key(&frame, |(number, _)| *number)
            .map_or(&[], |index| self.frames[index].1.as_slice())
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if let Some(waits) = &self.waits {
            crate::loads::validate(waits, self.frame_count)?;
        }
        Ok(())
    }

    /// Reads a recording from the text of its file:
    ///
    /// ```
    /// use vibe_input::{InputRecording, KeyCode, WindowReport};
    ///
    /// let text = r#"{
    ///   "step_nanos": 16666666,
    ///   "frame_count": 120,
    ///   "frames": [
    ///     {"frame":0,"input":[{"key":{"key":"W","pressed":true}}]},
    ///     {"frame":60,"input":[{"raw_motion":{"x":3.5,"y":-1.0}},{"key":{"key":"W","pressed":false}}]}
    ///   ]
    /// }"#;
    /// let recording = InputRecording::from_json(text).expect("a recording");
    /// assert_eq!(recording.frame_count(), 120);
    /// assert_eq!(
    ///     recording.reports(0),
    ///     &[WindowReport::Key { key: KeyCode::W, pressed: true }]
    /// );
    /// ```
    pub fn from_json(text: &str) -> Result<Self, RecordingError> {
        let file: RecordingFile = serde_json::from_str(text)
            .map_err(|error| RecordingError::Invalid(error.to_string()))?;
        file.into_recording().map_err(RecordingError::Invalid)
    }

    /// The text of the file: JSON with the step in nanoseconds, the number of frames, and
    /// each frame that has input on a line of its own. The same recording gives the same text.
    #[must_use]
    pub fn to_json(&self) -> String {
        let step = u64::try_from(self.step.as_nanos()).unwrap_or(u64::MAX);
        let mut text = format!(
            "{{\n  \"step_nanos\": {step},\n  \"frame_count\": {},\n  \"frames\": [",
            self.frame_count
        );
        if let Some(waits) = &self.waits {
            let data = serde_json::to_string(waits).expect("waits contain names and integers");
            text.insert_str(2, &format!("  \"version\": 2,\n  \"waits\": {data},\n"));
        }
        for (index, (frame, reports)) in self.frames.iter().enumerate() {
            let line = FrameFile {
                frame: *frame,
                input: reports
                    .iter()
                    .filter_map(|report| Report::of(*report))
                    .collect(),
            };
            text.push_str(if index == 0 { "\n    " } else { ",\n    " });
            text.push_str(
                &serde_json::to_string(&line)
                    .expect("keys, buttons and numbers can always be written as JSON"),
            );
        }
        text.push_str(if self.frames.is_empty() {
            "]\n}\n"
        } else {
            "\n  ]\n}\n"
        });
        text
    }

    /// Reads a recording from a file.
    pub fn read_file(path: impl AsRef<Path>) -> Result<Self, RecordingError> {
        let text = fs::read_to_string(path).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => RecordingError::Missing,
            _ => RecordingError::Io(error),
        })?;
        Self::from_json(&text)
    }

    /// Writes the recording into a file, in the form of [`Self::to_json`].
    /// Rejects an incomplete recording before creating or replacing the file.
    pub fn write_file(&self, path: impl AsRef<Path>) -> Result<(), RecordingError> {
        self.validate().map_err(RecordingError::Invalid)?;
        fs::write(path, self.to_json()).map_err(RecordingError::Io)
    }
}

/// Why a recording was not read or written.
#[derive(Debug)]
pub enum RecordingError {
    /// There is no file at the path.
    Missing,
    /// The file could not be read or written.
    Io(io::Error),
    /// The text is not that of a recording. The message says where and why.
    Invalid(String),
}

impl fmt::Display for RecordingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(f, "there is no such file"),
            Self::Io(error) => write!(f, "{error}"),
            Self::Invalid(message) => write!(f, "not a recording of input: {message}"),
        }
    }
}

impl std::error::Error for RecordingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Missing | Self::Invalid(_) => None,
        }
    }
}

/// The contents of a file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordingFile {
    #[serde(default, deserialize_with = "present")]
    version: Option<u32>,
    #[serde(default, deserialize_with = "present")]
    waits: Option<Vec<Wait>>,
    step_nanos: u64,
    frame_count: u64,
    frames: Vec<FrameFile>,
}

fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

impl RecordingFile {
    /// The recording, or why the numbers do not make one.
    fn into_recording(self) -> Result<InputRecording, String> {
        if self.step_nanos == 0 {
            return Err("the step is zero".to_string());
        }
        let mut frames: Vec<(u64, Vec<WindowReport>)> = Vec::with_capacity(self.frames.len());
        let mut last = None;
        for frame in self.frames {
            if last.is_some_and(|last| last >= frame.frame) {
                return Err(format!("frame {} comes after a frame as late", frame.frame));
            }
            if frame.frame >= self.frame_count {
                return Err(format!(
                    "frame {} is not below the number of frames, {}",
                    frame.frame, self.frame_count
                ));
            }
            last = Some(frame.frame);
            let reports: Vec<WindowReport> = frame.input.into_iter().map(Report::into).collect();
            // JSON has no infinity, but a number past the largest one is read as it, and would
            // be written as `null`.
            if let Some(wrong) = reports.iter().find_map(crate::gamepad::wrong) {
                return Err(format!("frame {}: {wrong}", frame.frame));
            }
            if !reports.is_empty() {
                frames.push((frame.frame, reports));
            }
        }
        match (&self.version, &self.waits) {
            (None, None) => {}
            (Some(2), Some(waits)) => crate::loads::validate(waits, self.frame_count)?,
            _ => return Err("unknown version or missing waits or version".into()),
        }
        Ok(InputRecording {
            waits: self.waits,
            step: Duration::from_nanos(self.step_nanos),
            frame_count: self.frame_count,
            frames,
        })
    }
}

/// One frame of a file, with its number.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameFile {
    frame: u64,
    input: Vec<Report>,
}

/// One report of input, as a file names it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Report {
    Key {
        key: KeyCode,
        pressed: bool,
    },
    MouseButton {
        button: MouseButton,
        pressed: bool,
    },
    PointerMoved {
        x: f32,
        y: f32,
    },
    PointerEntered,
    PointerLeft,
    RawMotion {
        x: f32,
        y: f32,
    },
    Scrolled {
        x: f32,
        y: f32,
        unit: ScrollUnit,
        phase: TouchPhase,
    },
    Touch {
        id: u64,
        x: f32,
        y: f32,
        phase: TouchPhase,
    },
    Gamepad {
        pad: u32,
        change: GamepadChange,
    },
    Focused(bool),
}

impl Report {
    /// The report of a file for a report of the window, if it is input.
    fn of(report: WindowReport) -> Option<Self> {
        Some(match report {
            WindowReport::Key { key, pressed } => Self::Key { key, pressed },
            WindowReport::MouseButton { button, pressed } => Self::MouseButton { button, pressed },
            WindowReport::PointerMoved { x, y } => Self::PointerMoved { x, y },
            WindowReport::PointerEntered => Self::PointerEntered,
            WindowReport::PointerLeft => Self::PointerLeft,
            WindowReport::RawMotion { x, y } => Self::RawMotion { x, y },
            WindowReport::Scrolled { x, y, unit, phase } => Self::Scrolled { x, y, unit, phase },
            WindowReport::Touch { id, x, y, phase } => Self::Touch { id, x, y, phase },
            WindowReport::Gamepad { pad, change } => Self::Gamepad { pad, change },
            WindowReport::Focused(focused) => Self::Focused(focused),
            WindowReport::Resized { .. } => return None,
        })
    }
}

impl From<Report> for WindowReport {
    fn from(report: Report) -> Self {
        match report {
            Report::Key { key, pressed } => Self::Key { key, pressed },
            Report::MouseButton { button, pressed } => Self::MouseButton { button, pressed },
            Report::PointerMoved { x, y } => Self::PointerMoved { x, y },
            Report::PointerEntered => Self::PointerEntered,
            Report::PointerLeft => Self::PointerLeft,
            Report::RawMotion { x, y } => Self::RawMotion { x, y },
            Report::Scrolled { x, y, unit, phase } => Self::Scrolled { x, y, unit, phase },
            Report::Touch { id, x, y, phase } => Self::Touch { id, x, y, phase },
            Report::Gamepad { pad, change } => Self::Gamepad { pad, change },
            Report::Focused(focused) => Self::Focused(focused),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step() -> Duration {
        Duration::from_secs(1) / 60
    }

    #[test]
    #[cfg_attr(miri, ignore = "writes and reads a hundred thousand frames")]
    fn req_input_014_every_number_keeps_its_bits() {
        // Numbers of every size and sign, from the bits of a simple generator.
        let mut bits: u32 = 0x9E37_79B9;
        let mut recording = InputRecording::new(step());
        let mut count = 0;
        while count < 100_000 {
            bits ^= bits << 13;
            bits ^= bits >> 17;
            bits ^= bits << 5;
            let x = f32::from_bits(bits);
            if !x.is_finite() {
                continue;
            }
            let y = f32::from_bits(bits.rotate_left(16));
            let y = if y.is_finite() { y } else { -0.0 };
            recording.push_frame(vec![WindowReport::RawMotion { x, y }]);
            count += 1;
        }

        let read = InputRecording::from_json(&recording.to_json()).expect("a recording");

        for frame in 0..recording.frame_count() {
            let (WindowReport::RawMotion { x, y }, WindowReport::RawMotion { x: rx, y: ry }) =
                (recording.reports(frame)[0], read.reports(frame)[0])
            else {
                panic!("frame {frame} is a motion");
            };
            assert_eq!((x.to_bits(), y.to_bits()), (rx.to_bits(), ry.to_bits()));
        }
    }

    #[test]
    fn a_size_is_not_input_and_is_not_written() {
        let mut recording = InputRecording::new(step());
        recording.push_frame(vec![WindowReport::Resized {
            width: 1,
            height: 2,
        }]);
        let read = InputRecording::from_json(&recording.to_json()).expect("a recording");
        assert_eq!(read.frame_count(), 1);
        assert!(read.reports(0).is_empty());
    }

    #[test]
    fn the_reports_of_a_frame_past_the_end_are_none() {
        let mut recording = InputRecording::new(step());
        recording.push_frame(vec![WindowReport::PointerEntered]);
        assert_eq!(recording.reports(0), &[WindowReport::PointerEntered]);
        assert!(recording.reports(1).is_empty());
        assert!(recording.reports(u64::MAX).is_empty());
    }
}
