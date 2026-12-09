//! Physics configuration resource.

use serde::{Deserialize, Serialize};

#[cfg(all(feature = "2d", not(feature = "3d")))]
use glam::Vec2;
#[cfg(feature = "3d")]
use glam::Vec3;

/// Global physics configuration.
///
/// The length of a step is not here: the simulation advances by the fixed step of the
/// engine, which is the resource `vibe_core::FixedTime`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsConfig {
    /// Gravity vector.
    #[cfg(all(feature = "2d", not(feature = "3d")))]
    pub gravity: Vec2,
    #[cfg(feature = "3d")]
    pub gravity: Vec3,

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

    /// Sets the number of solver iterations.
    #[must_use]
    pub fn with_solver_iterations(mut self, iterations: u32) -> Self {
        self.solver_iterations = iterations;
        self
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
    fn req_phys_015_data_with_a_time_step_is_refused() {
        use serde::de::value::{Error, MapDeserializer};

        let data = MapDeserializer::<_, Error>::new([("timestep", "Variable")].into_iter());
        let error = PhysicsConfig::deserialize(data).expect_err("the field is not known");
        assert!(
            error.to_string().contains("unknown field `timestep`"),
            "{error}"
        );
    }
}
