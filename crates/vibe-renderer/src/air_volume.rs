//! The settings of the volume of the air between the camera and the surfaces (ADR-0072,
//! REQ-RND-055).

/// The size of the volume of the air that is fitted to the view (Hillaire 2020, section 5.4).
///
/// The volume reaches 32 km from the camera. Its slices are closer together near the camera,
/// with the square of their number: with 32 slices, the first is 7.8 m from the camera, the
/// second 70 m and the last 31 km.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AirVolumeSettings {
    /// Columns across the picture.
    pub columns: u32,
    /// Rows down the picture.
    pub rows: u32,
    /// Slices away from the camera.
    pub slices: u32,
    /// Steps of the march through the air in each slice.
    pub steps: u32,
}

impl Default for AirVolumeSettings {
    /// 32 × 32 × 32, as in Hillaire 2020, with two steps in each slice.
    fn default() -> Self {
        Self {
            columns: 32,
            rows: 32,
            slices: 32,
            steps: 2,
        }
    }
}

impl AirVolumeSettings {
    /// The settings with every number at least 1, so that a volume can be made from them.
    #[must_use]
    pub fn usable(self) -> Self {
        Self {
            columns: self.columns.max(1),
            rows: self.rows.max(1),
            slices: self.slices.max(1),
            steps: self.steps.max(1),
        }
    }
}
