//! Time management for the game loop.
//!
//! Provides the `Time` resource which tracks delta time, elapsed time,
//! and frame count for the application.

use std::time::Duration;

/// Time resource that tracks delta time, elapsed time, and frame count.
///
/// This resource is updated automatically by the game loop each frame
/// and can be queried by systems that need timing information.
///
/// # Example
///
/// ```
/// use vibe_core::Time;
/// use vibe_core::ecs::Res;
///
/// fn my_system(time: Res<Time>) {
///     let dt = time.delta_secs();
///     // Use delta time for frame-rate independent movement
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Time {
    delta: Duration,
    elapsed: Duration,
    frame_count: u64,
}
crate::resource!(Time);

impl Time {
    /// Creates a new Time instance with zero values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the time elapsed since the last frame.
    #[inline]
    #[must_use]
    pub fn delta(&self) -> Duration {
        self.delta
    }

    /// Returns the time elapsed since the last frame in seconds as f32.
    ///
    /// This is a convenience method for use in gameplay code that typically
    /// works with floating-point values.
    #[inline]
    #[must_use]
    pub fn delta_secs(&self) -> f32 {
        self.delta.as_secs_f32()
    }

    /// Returns the total time elapsed since the application started.
    #[inline]
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Returns the total time elapsed since the application started in seconds as f32.
    #[inline]
    #[must_use]
    pub fn elapsed_secs(&self) -> f32 {
        self.elapsed.as_secs_f32()
    }

    /// Returns the total number of frames that have been rendered.
    #[inline]
    #[must_use]
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Sets the time that systems read as the time of the frame, for the fixed step.
    pub(crate) fn set_delta(&mut self, delta: Duration) {
        self.delta = delta;
    }

    /// Takes the length of this frame back: it passed no time.
    pub(crate) fn take_frame_back(&mut self) {
        self.elapsed = self.elapsed.saturating_sub(self.delta);
        self.delta = Duration::ZERO;
    }

    /// Updates the time values. This is called internally by the game loop.
    #[doc(hidden)]
    pub fn update(&mut self, delta: Duration) {
        self.delta = delta;
        self.elapsed += delta;
        self.frame_count += 1;
    }
}

impl Default for Time {
    fn default() -> Self {
        Self {
            delta: Duration::ZERO,
            elapsed: Duration::ZERO,
            frame_count: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_default_is_zero() {
        let time = Time::default();
        assert_eq!(time.delta(), Duration::ZERO);
        assert_eq!(time.elapsed(), Duration::ZERO);
        assert_eq!(time.frame_count(), 0);
    }

    #[test]
    fn test_time_update_increments_frame_count() {
        let mut time = Time::new();
        time.update(Duration::from_millis(16));
        assert_eq!(time.frame_count(), 1);
        time.update(Duration::from_millis(16));
        assert_eq!(time.frame_count(), 2);
    }

    #[test]
    fn test_time_update_accumulates_elapsed() {
        let mut time = Time::new();
        time.update(Duration::from_millis(16));
        time.update(Duration::from_millis(16));
        assert_eq!(time.elapsed(), Duration::from_millis(32));
    }

    #[test]
    fn test_time_delta_secs_conversion() {
        let mut time = Time::new();
        time.update(Duration::from_millis(16));
        assert!((time.delta_secs() - 0.016).abs() < 0.001);
    }
}
