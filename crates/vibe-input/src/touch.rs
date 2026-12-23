//! Touch input handling for mobile and touch-enabled devices.

use std::collections::HashMap;
use vibe_core::TouchPhase;

/// Represents a single touch point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    /// Unique identifier for this touch
    pub id: u64,
    /// Current position of the touch in screen coordinates
    pub position: (f32, f32),
    /// Position where the touch started
    pub start_position: (f32, f32),
    /// Current phase of the touch
    pub phase: TouchPhase,
}

/// Resource for tracking touch input state.
#[derive(Debug, Clone, Default)]
pub struct Touches {
    /// All currently active touches (touches that haven't ended)
    active: HashMap<u64, Touch>,
    /// Touches that just started this frame
    just_started: Vec<Touch>,
    /// Touches that just ended this frame
    just_ended: Vec<Touch>,
    /// Whether every touch is taken in this frame.
    all_taken: bool,
}
vibe_core::resource!(Touches);

impl Touches {
    /// Creates a new empty Touches resource.
    #[must_use]
    pub fn new() -> Self {
        Self {
            active: HashMap::new(),
            just_started: Vec::new(),
            just_ended: Vec::new(),
            all_taken: false,
        }
    }

    /// Returns an iterator over all active touches.
    pub fn iter(&self) -> impl Iterator<Item = &Touch> {
        let shown = (!self.all_taken).then_some(&self.active);
        shown.into_iter().flat_map(HashMap::values)
    }

    /// Takes every touch for the rest of this frame: the systems that run after read no touch,
    /// none that started and none that ended. The touches are back in the next frame.
    pub fn take_all(&mut self) {
        self.all_taken = true;
    }

    /// Gets a specific touch by its ID.
    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Touch> {
        self.active.get(&id).filter(|_| !self.all_taken)
    }

    /// Returns touches that just started this frame.
    #[must_use]
    pub fn just_started(&self) -> &[Touch] {
        if self.all_taken {
            return &[];
        }
        &self.just_started
    }

    /// Returns touches that just ended this frame.
    #[must_use]
    pub fn just_ended(&self) -> &[Touch] {
        if self.all_taken {
            return &[];
        }
        &self.just_ended
    }

    /// Returns the first active touch, useful for single-touch interactions.
    #[must_use]
    pub fn first(&self) -> Option<&Touch> {
        self.iter().next()
    }

    /// Returns true if there are any active touches.
    #[must_use]
    pub fn is_touching(&self) -> bool {
        self.iter().next().is_some()
    }

    /// Process a touch event, updating internal state.
    pub fn process_touch(&mut self, id: u64, position: (f32, f32), phase: TouchPhase) {
        match phase {
            TouchPhase::Started => {
                let touch = Touch {
                    id,
                    position,
                    start_position: position,
                    phase,
                };
                self.active.insert(id, touch);
                self.just_started.push(touch);
            }
            TouchPhase::Moved => {
                if let Some(touch) = self.active.get_mut(&id) {
                    touch.position = position;
                    touch.phase = phase;
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if let Some(mut touch) = self.active.remove(&id) {
                    touch.position = position;
                    touch.phase = phase;
                    self.just_ended.push(touch);
                }
            }
        }
    }

    /// Ends every touch where it is, with the phase `Cancelled`.
    ///
    /// The input systems call it when the window loses the focus.
    pub fn release_all(&mut self) {
        for (_, mut touch) in self.active.drain() {
            touch.phase = TouchPhase::Cancelled;
            self.just_ended.push(touch);
        }
    }

    /// Clear frame-specific state (`just_started` and `just_ended` lists).
    /// This should be called at the beginning or end of each frame.
    pub fn clear_frame_state(&mut self) {
        self.just_started.clear();
        self.just_ended.clear();
        self.all_taken = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_touch_is_back_in_the_next_frame() {
        let mut touches = Touches::new();
        touches.process_touch(1, (5.0, 5.0), TouchPhase::Started);
        touches.process_touch(2, (6.0, 6.0), TouchPhase::Started);
        touches.process_touch(2, (6.0, 6.0), TouchPhase::Ended);
        touches.take_all();
        assert!(!touches.is_touching() && touches.first().is_none());
        assert!(touches.get(1).is_none() && touches.iter().next().is_none());
        assert!(touches.just_started().is_empty() && touches.just_ended().is_empty());
        touches.clear_frame_state();
        assert!(touches.is_touching() && touches.get(1).is_some());
    }

    #[test]
    fn test_touches_new() {
        let touches = Touches::new();
        assert!(!touches.is_touching());
        assert_eq!(touches.iter().count(), 0);
        assert_eq!(touches.just_started().len(), 0);
        assert_eq!(touches.just_ended().len(), 0);
    }

    #[test]
    fn test_process_touch_started() {
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 200.0), TouchPhase::Started);

        assert!(touches.is_touching());
        assert_eq!(touches.iter().count(), 1);
        assert_eq!(touches.just_started().len(), 1);

        let touch = touches.get(1).unwrap();
        assert_eq!(touch.id, 1);
        assert_eq!(touch.position, (100.0, 200.0));
        assert_eq!(touch.start_position, (100.0, 200.0));
        assert_eq!(touch.phase, TouchPhase::Started);
    }

    #[test]
    fn test_process_touch_moved() {
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 200.0), TouchPhase::Started);
        touches.clear_frame_state();
        touches.process_touch(1, (150.0, 250.0), TouchPhase::Moved);

        assert!(touches.is_touching());
        let touch = touches.get(1).unwrap();
        assert_eq!(touch.position, (150.0, 250.0));
        assert_eq!(touch.start_position, (100.0, 200.0)); // Start position unchanged
        assert_eq!(touch.phase, TouchPhase::Moved);

        // Movement doesn't add to just_started
        assert_eq!(touches.just_started().len(), 0);
    }

    #[test]
    fn test_process_touch_ended() {
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 200.0), TouchPhase::Started);
        touches.clear_frame_state();
        touches.process_touch(1, (150.0, 250.0), TouchPhase::Ended);

        assert!(!touches.is_touching()); // No longer active
        assert_eq!(touches.get(1), None); // Touch removed from active
        assert_eq!(touches.just_ended().len(), 1);

        let touch = &touches.just_ended()[0];
        assert_eq!(touch.id, 1);
        assert_eq!(touch.position, (150.0, 250.0));
        assert_eq!(touch.start_position, (100.0, 200.0));
        assert_eq!(touch.phase, TouchPhase::Ended);
    }

    #[test]
    fn test_process_touch_cancelled() {
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 200.0), TouchPhase::Started);
        touches.clear_frame_state();
        touches.process_touch(1, (150.0, 250.0), TouchPhase::Cancelled);

        assert!(!touches.is_touching());
        assert_eq!(touches.get(1), None);
        assert_eq!(touches.just_ended().len(), 1);

        let touch = &touches.just_ended()[0];
        assert_eq!(touch.phase, TouchPhase::Cancelled);
    }

    #[test]
    fn req_input_004_release_all_cancels_every_touch() {
        let mut touches = Touches::new();
        touches.process_touch(1, (1.0, 2.0), TouchPhase::Started);
        touches.process_touch(2, (3.0, 4.0), TouchPhase::Started);
        touches.process_touch(2, (5.0, 6.0), TouchPhase::Moved);
        touches.clear_frame_state();

        touches.release_all();

        assert!(!touches.is_touching());
        let mut ended = touches.just_ended().to_vec();
        ended.sort_by_key(|touch| touch.id);
        assert_eq!(ended.len(), 2);
        assert_eq!(ended[1].position, (5.0, 6.0));
        assert!(ended
            .iter()
            .all(|touch| touch.phase == TouchPhase::Cancelled));
    }

    #[test]
    fn test_multiple_touches() {
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 100.0), TouchPhase::Started);
        touches.process_touch(2, (200.0, 200.0), TouchPhase::Started);
        touches.process_touch(3, (300.0, 300.0), TouchPhase::Started);

        assert_eq!(touches.iter().count(), 3);
        assert_eq!(touches.just_started().len(), 3);
        assert!(touches.is_touching());
    }

    #[test]
    fn test_first_touch() {
        let mut touches = Touches::new();
        assert_eq!(touches.first(), None);

        touches.process_touch(1, (100.0, 100.0), TouchPhase::Started);
        let first = touches.first().unwrap();
        assert_eq!(first.id, 1);

        touches.process_touch(2, (200.0, 200.0), TouchPhase::Started);
        // first() still returns one touch (which one is unspecified due to HashMap)
        assert!(touches.first().is_some());
    }

    #[test]
    fn test_clear_frame_state() {
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 100.0), TouchPhase::Started);
        touches.process_touch(2, (200.0, 200.0), TouchPhase::Started);

        assert_eq!(touches.just_started().len(), 2);

        touches.clear_frame_state();

        assert_eq!(touches.just_started().len(), 0);
        assert_eq!(touches.just_ended().len(), 0);
        // Active touches should remain
        assert_eq!(touches.iter().count(), 2);
    }

    #[test]
    fn test_frame_lifecycle() {
        let mut touches = Touches::new();

        // Frame 1: Start touch
        touches.process_touch(1, (100.0, 100.0), TouchPhase::Started);
        assert_eq!(touches.just_started().len(), 1);
        assert_eq!(touches.just_ended().len(), 0);

        // Frame 2: Move touch
        touches.clear_frame_state();
        touches.process_touch(1, (150.0, 150.0), TouchPhase::Moved);
        assert_eq!(touches.just_started().len(), 0);
        assert_eq!(touches.just_ended().len(), 0);
        assert!(touches.is_touching());

        // Frame 3: End touch
        touches.clear_frame_state();
        touches.process_touch(1, (200.0, 200.0), TouchPhase::Ended);
        assert_eq!(touches.just_started().len(), 0);
        assert_eq!(touches.just_ended().len(), 1);
        assert!(!touches.is_touching());

        // Frame 4: Clean state
        touches.clear_frame_state();
        assert_eq!(touches.just_started().len(), 0);
        assert_eq!(touches.just_ended().len(), 0);
        assert!(!touches.is_touching());
    }

    #[test]
    fn test_get_nonexistent_touch() {
        let touches = Touches::new();
        assert_eq!(touches.get(999), None);
    }

    #[test]
    fn test_move_without_start() {
        // Edge case: receiving a move event for a touch we haven't seen
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 100.0), TouchPhase::Moved);

        // Touch is not added to active since it wasn't started
        assert!(!touches.is_touching());
        assert_eq!(touches.get(1), None);
    }

    #[test]
    fn test_end_without_start() {
        // Edge case: receiving an end event for a touch we haven't seen
        let mut touches = Touches::new();
        touches.process_touch(1, (100.0, 100.0), TouchPhase::Ended);

        // Nothing should happen - no touch in just_ended
        assert!(!touches.is_touching());
        assert_eq!(touches.just_ended().len(), 0);
    }
}
