//! Touch input handling for mobile and touch-enabled devices.

use bevy_ecs::prelude::*;
use std::collections::HashMap;

/// Represents the phase of a touch event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchPhase {
    /// Touch began - finger touched the screen
    Started,
    /// Touch moved - finger moved across the screen
    Moved,
    /// Touch ended - finger lifted from the screen
    Ended,
    /// Touch was cancelled by the system
    Cancelled,
}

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
#[derive(Debug, Clone, Resource, Default)]
pub struct Touches {
    /// All currently active touches (touches that haven't ended)
    active: HashMap<u64, Touch>,
    /// Touches that just started this frame
    just_started: Vec<Touch>,
    /// Touches that just ended this frame
    just_ended: Vec<Touch>,
}

impl Touches {
    /// Creates a new empty Touches resource.
    #[must_use]
    pub fn new() -> Self {
        Self {
            active: HashMap::new(),
            just_started: Vec::new(),
            just_ended: Vec::new(),
        }
    }

    /// Returns an iterator over all active touches.
    pub fn iter(&self) -> impl Iterator<Item = &Touch> {
        self.active.values()
    }

    /// Gets a specific touch by its ID.
    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Touch> {
        self.active.get(&id)
    }

    /// Returns touches that just started this frame.
    #[must_use]
    pub fn just_started(&self) -> &[Touch] {
        &self.just_started
    }

    /// Returns touches that just ended this frame.
    #[must_use]
    pub fn just_ended(&self) -> &[Touch] {
        &self.just_ended
    }

    /// Returns the first active touch, useful for single-touch interactions.
    #[must_use]
    pub fn first(&self) -> Option<&Touch> {
        self.active.values().next()
    }

    /// Returns true if there are any active touches.
    #[must_use]
    pub fn is_touching(&self) -> bool {
        !self.active.is_empty()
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

    /// Clear frame-specific state (`just_started` and `just_ended` lists).
    /// This should be called at the beginning or end of each frame.
    pub fn clear_frame_state(&mut self) {
        self.just_started.clear();
        self.just_ended.clear();
    }
}

/// Conversion from winit's `TouchPhase` to our `TouchPhase`.
impl From<winit::event::TouchPhase> for TouchPhase {
    fn from(phase: winit::event::TouchPhase) -> Self {
        match phase {
            winit::event::TouchPhase::Started => TouchPhase::Started,
            winit::event::TouchPhase::Moved => TouchPhase::Moved,
            winit::event::TouchPhase::Ended => TouchPhase::Ended,
            winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_touch_phase_from_winit() {
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Started),
            TouchPhase::Started
        );
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Moved),
            TouchPhase::Moved
        );
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Ended),
            TouchPhase::Ended
        );
        assert_eq!(
            TouchPhase::from(winit::event::TouchPhase::Cancelled),
            TouchPhase::Cancelled
        );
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
