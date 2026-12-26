//! What a frame hands to the pass that shows bounced light evenly (REQ-RND-105).

use std::sync::Arc;

use wgpu::Buffer;

use super::PassOutputs;

/// How evenly bounced light changes in the scene, and what is done to it until it is in the
/// picture.
#[derive(Clone, Debug, Default)]
pub struct EvenLight {
    /// What the scene asks for.
    pub scene: crate::SceneBouncedLight,
    /// The colour grading of the scene, if it has one.
    pub grade: Option<crate::SceneGrade>,
    /// [`PassOutputs::exposure`] of the frame before.
    pub last_exposure: Option<Arc<Buffer>>,
}

impl EvenLight {
    /// The same after a frame that left `outputs`.
    #[must_use]
    pub fn after(&self, outputs: PassOutputs) -> Self {
        Self {
            last_exposure: outputs.exposure,
            ..self.clone()
        }
    }
}
