//! The times of a frame as lines of the debug overlay (REQ-RND-014).

use std::time::Duration;

use vibe_renderer::timing::FrameTimes;

use super::DebugOverlay;

impl DebugOverlay {
    /// Adds lines with the times of a frame: a line that names the frame, then a line for
    /// each step before the passes with its CPU time, then a line for each pass with its CPU
    /// and GPU time, in milliseconds. A GPU time that is not known is shown as `-`.
    ///
    /// A game that measures ([`RenderState::set_measuring`](crate::RenderState::set_measuring))
    /// can show the times of every frame:
    ///
    /// ```ignore
    /// overlay.clear();
    /// if let Some(times) = render_state.frame_times() {
    ///     overlay.add_frame_times(times);
    /// }
    /// ```
    pub fn add_frame_times(&mut self, times: &FrameTimes) {
        self.lines.extend(frame_time_lines(times));
    }
}

/// The lines of [`DebugOverlay::add_frame_times`]. The digits of the overlay's font are
/// equally wide, so the columns line up.
fn frame_time_lines(times: &FrameTimes) -> Vec<String> {
    let steps = times.steps.iter().map(|step| step.name.len());
    let passes = times.passes.iter().map(|pass| pass.name.len());
    let width = steps.chain(passes).max().unwrap_or(0).max("frame".len());
    let mut lines = vec![format!(
        "{:<width$} {:>7} {:>7}",
        format!("frame {}", times.frame),
        "CPU ms",
        "GPU ms"
    )];
    for step in &times.steps {
        lines.push(format!("{:<width$} {}", step.name, millis(step.cpu)));
    }
    for pass in &times.passes {
        let gpu = pass.gpu.map_or_else(|| format!("{:>7}", "-"), millis);
        lines.push(format!("{:<width$} {} {gpu}", pass.name, millis(pass.cpu)));
    }
    lines
}

fn millis(time: Duration) -> String {
    format!("{:>7.2}", time.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use vibe_renderer::timing::{TimedPass, TimedStep};

    use super::*;

    fn times() -> FrameTimes {
        FrameTimes {
            frame: 42,
            steps: vec![TimedStep {
                name: "read world",
                cpu: Duration::from_micros(250),
            }],
            passes: vec![
                TimedPass {
                    name: "shadows".to_string(),
                    cpu: Duration::from_micros(100),
                    gpu: Some(Duration::from_micros(1500)),
                },
                TimedPass {
                    name: "opaque".to_string(),
                    cpu: Duration::from_micros(300),
                    gpu: None,
                },
            ],
        }
    }

    #[test]
    fn every_step_and_pass_has_a_line_in_order() {
        let lines = frame_time_lines(&times());
        assert_eq!(lines.len(), 4);
        assert!(lines[0].starts_with("frame 42"));
        assert!(lines[1].starts_with("read world") && lines[1].ends_with("0.25"));
        assert!(lines[2].starts_with("shadows") && lines[2].ends_with("1.50"));
        assert!(lines[3].starts_with("opaque"));
    }

    #[test]
    fn a_missing_gpu_time_is_a_dash_not_zero() {
        let lines = frame_time_lines(&times());
        assert!(lines[3].ends_with('-'), "{}", lines[3]);
        assert!(lines[3].contains("0.30"));
    }

    #[test]
    fn the_columns_line_up() {
        let lines = frame_time_lines(&times());
        assert_eq!(lines[2].len(), lines[3].len());
        assert_eq!(lines[0].len(), lines[2].len());
    }

    #[test]
    fn the_lines_are_added_to_those_of_the_overlay() {
        let mut overlay = DebugOverlay::new();
        overlay.add_line("fps 60");
        overlay.add_frame_times(&times());
        assert_eq!(overlay.lines.len(), 5);
        assert_eq!(overlay.lines[0], "fps 60");
    }
}
