//! What lights the scene in a frame, for the passes that measure light and keep it.

use std::sync::Arc;

use crate::light_uniform::Lighting;

/// The lights of a frame, and numbers that change with them.
#[derive(Debug, Clone, Default)]
pub struct SceneLight {
    /// The suns and the lamps, which the probes of bounced light follow one by one (ADR-0213).
    pub lights: Arc<Lighting>,
    /// Another number whenever the sky changes.
    pub sky: u64,
    /// Another number whenever a light or the sky changes. The shadow maps of lamps do not count.
    pub version: u64,
    /// Another number whenever other lamps have a shadow map than before.
    pub lamp_maps: u64,
}
