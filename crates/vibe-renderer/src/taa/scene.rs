//! What a scene says about temporal smoothing (REQ-RND-021, criterion 12).

use serde::{Deserialize, Serialize};

/// How temporal smoothing treats the picture of a scene: a setting that an entity of the scene
/// carries, as it carries the fog. It has an effect where the project smooths over time
/// ([`Smoothing::Temporal`](crate::Smoothing::Temporal)), and takes the place of what the project
/// says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneSmoothing {
    /// Whether things thinner than a pixel, such as wires far away, keep their light in the
    /// frames whose samples miss them. See
    /// [`RenderConfig::keep_thin_things`](crate::RenderConfig::keep_thin_things).
    ///
    /// Default: true
    pub keep_thin_things: bool,
}
vibe_core::resource!(SceneSmoothing);

impl Default for SceneSmoothing {
    fn default() -> Self {
        Self {
            keep_thin_things: true,
        }
    }
}
