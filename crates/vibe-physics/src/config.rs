//! Physics configuration resource.

use serde::{Deserialize, Serialize};

#[cfg(all(feature = "2d", not(feature = "3d")))]
use glam::Vec2;
#[cfg(feature = "3d")]
use glam::Vec3;

/// Physics timestep mode.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PhysicsTimestep {
    /// Fixed timestep (recommended for determinism).
    Fixed(f32),
    /// Variable timestep using frame delta time.
    Variable,
}

impl Default for PhysicsTimestep {
    fn default() -> Self {
        Self::Fixed(1.0 / 60.0)
    }
}

/// Global physics configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsConfig {
    /// Gravity vector.
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    pub gravity: Vec2,
    #[cfg(feature = "3d")]
    pub gravity: Vec3,

    /// Physics timestep mode.
    pub timestep: PhysicsTimestep,

    /// Number of solver iterations (higher = more accurate, slower).
    pub solver_iterations: u32,

    /// Whether physics simulation is paused.
    pub paused: bool,
}
vibe_core::resource!(PhysicsConfig);

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            #[cfg(all(feature = "2d", not(feature = "3d")))]
            gravity: Vec2::new(0.0, -9.81),
            #[cfg(feature = "3d")]
            gravity: Vec3::new(0.0, -9.81, 0.0),
            timestep: PhysicsTimestep::default(),
            solver_iterations: 4,
            paused: false,
        }
    }
}

impl PhysicsConfig {
    /// Creates a new physics config with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the gravity vector.
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    #[must_use]
    pub fn with_gravity(mut self, gravity: Vec2) -> Self {
        self.gravity = gravity;
        self
    }

    /// Sets the gravity vector.
    #[cfg(feature = "3d")]
    #[must_use]
    pub fn with_gravity(mut self, gravity: Vec3) -> Self {
        self.gravity = gravity;
        self
    }

    /// Sets the timestep mode.
    #[must_use]
    pub fn with_timestep(mut self, timestep: PhysicsTimestep) -> Self {
        self.timestep = timestep;
        self
    }

    /// Sets the number of solver iterations.
    #[must_use]
    pub fn with_solver_iterations(mut self, iterations: u32) -> Self {
        self.solver_iterations = iterations;
        self
    }

    /// Returns the fixed timestep value, or a default if using variable timestep.
    #[must_use]
    pub fn dt(&self) -> f32 {
        match self.timestep {
            PhysicsTimestep::Fixed(dt) => dt,
            PhysicsTimestep::Variable => 1.0 / 60.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = PhysicsConfig::default();
        #[cfg(all(feature = "2d", not(feature = "3d")))]
        assert_eq!(config.gravity, Vec2::new(0.0, -9.81));
        #[cfg(feature = "3d")]
        assert_eq!(config.gravity, Vec3::new(0.0, -9.81, 0.0));
        assert_eq!(config.solver_iterations, 4);
        assert!(!config.paused);
    }

    #[test]
    fn test_timestep_dt() {
        let fixed = PhysicsConfig::new().with_timestep(PhysicsTimestep::Fixed(1.0 / 120.0));
        assert!((fixed.dt() - 1.0 / 120.0).abs() < 0.0001);

        let variable = PhysicsConfig::new().with_timestep(PhysicsTimestep::Variable);
        assert!((variable.dt() - 1.0 / 60.0).abs() < 0.0001);
    }
}
