//! Remembers why the window's frames are skipped, so the log says it once.
//!
//! A covered window gives no texture to draw into, and the editor asks again about every
//! 100 ms: a line for each skipped frame filled the log (1828 lines in one run, #1029).

/// Why frames are skipped now, if they are.
#[derive(Debug, Default)]
pub(super) struct SkippedFrames {
    why: Option<String>,
}

impl SkippedFrames {
    /// Notes a frame skipped for `why`. Returns the line to log when the frames start to be
    /// skipped, or are skipped for another reason; `None` while the reason stays the same.
    pub fn skipped(&mut self, why: String) -> Option<String> {
        if self.why.as_ref() == Some(&why) {
            return None;
        }
        let line = format!("Frames are skipped until the window can be drawn: {why}");
        self.why = Some(why);
        Some(line)
    }

    /// Notes a frame drawn. Returns the line to log when frames were skipped before it.
    pub fn drawn(&mut self) -> Option<String> {
        let why = self.why.take()?;
        Some(format!(
            "The window is drawn again after frames skipped: {why}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_covered_window_is_logged_once_and_once_again_when_shown() {
        let mut frames = SkippedFrames::default();
        assert!(frames.drawn().is_none());
        let first = frames.skipped("Occluded".into());
        assert!(first.is_some_and(|line| line.ends_with("Occluded")));
        for _ in 0..100 {
            assert!(frames.skipped("Occluded".into()).is_none());
        }
        assert!(frames.skipped("Timeout".into()).is_some());
        assert!(frames.drawn().is_some_and(|line| line.ends_with("Timeout")));
        assert!(frames.drawn().is_none());
        assert!(frames.skipped("Occluded".into()).is_some());
    }
}
