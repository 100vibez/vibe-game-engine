//! What happens to the light of the probes until it is in the picture.

/// What happens to the light of the probes until it is in the picture. A step of the light is a
/// step of the picture only when all of it is counted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Picture {
    /// The factor of the exposure of the camera, by which the light was multiplied.
    pub exposure: f32,
    /// The factor after the probes were read, without the automatic exposure.
    pub after: f32,
    /// The largest factor that the automatic exposure can have.
    pub brightest: f32,
    /// The contrast of the colour grading.
    pub contrast: f32,
}

impl Picture {
    /// Nothing happens to it.
    #[cfg(test)]
    pub const PLAIN: Self = Self {
        exposure: 1.0,
        after: 1.0,
        brightest: 1.0,
        contrast: 1.0,
    };
}
