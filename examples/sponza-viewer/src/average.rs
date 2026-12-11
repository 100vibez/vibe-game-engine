//! The average time of a frame.

use std::time::Duration;

/// How long frames are gathered before their average is shown.
const WINDOW: Duration = Duration::from_millis(500);

/// Averages the time of frames over half a second, so that the numbers can be read.
#[derive(Debug, Default)]
pub struct FrameAverage {
    sum: Duration,
    frames: u32,
    shown: Option<Duration>,
}

impl FrameAverage {
    /// Adds a frame. Returns whether there is a new average to show.
    pub fn add(&mut self, frame: Duration) -> bool {
        self.sum += frame;
        self.frames += 1;
        if self.sum < WINDOW {
            return false;
        }
        self.shown = Some(self.sum / self.frames);
        (self.sum, self.frames) = (Duration::ZERO, 0);
        true
    }

    /// The numbers as a line of text.
    pub fn line(&self) -> String {
        let Some(frame) = self.shown else {
            return "- FPS".to_string();
        };
        let seconds = frame.as_secs_f64();
        format!("{:.0} FPS, {:.2} ms", 1.0 / seconds, seconds * 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_rnd_016_the_average_changes_twice_a_second() {
        let mut average = FrameAverage::default();
        assert_eq!(average.line(), "- FPS");
        let frame = Duration::from_millis(10);
        let changes: Vec<_> = (1..=100).filter(|_| average.add(frame)).collect();
        assert_eq!(changes, [50, 100]);
        assert_eq!(average.line(), "100 FPS, 10.00 ms");
    }

    /// The FPS are the frames of the half second, and not the average of the FPS of each.
    #[test]
    fn req_rnd_016_a_slow_frame_counts_by_its_time() {
        let mut average = FrameAverage::default();
        for _ in 0..40 {
            assert!(!average.add(Duration::from_millis(5)));
        }
        assert!(average.add(Duration::from_millis(300)));
        // 41 frames in 500 ms.
        assert_eq!(average.line(), "82 FPS, 12.20 ms");
    }

    #[test]
    fn a_frame_longer_than_the_window_is_shown_alone() {
        let mut average = FrameAverage::default();
        assert!(average.add(Duration::from_secs(2)));
        assert_eq!(average.line(), "0 FPS, 2000.00 ms");
    }
}
