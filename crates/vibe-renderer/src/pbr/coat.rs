//! The clear coat in the row of an object (REQ-RND-152). `coat_row.wgsl` reads it.

use super::level_change::ABOVE_COAT;
use super::ModelUniformPbr;

/// The steps of a coat and of its roughness, as the G-buffer keeps them.
const STEPS: f32 = 255.0;

impl ModelUniformPbr {
    /// Sets how much of a clear coat lies over the material, and the roughness of the coat, each
    /// from 0 to 1. They share the last number of `texture_mapping` with the mark of a pane: 1
    /// for a pane, 2 for each step of the coat and 512 for each step of its roughness. The sum
    /// stays below 2^17. Above it is how far a level of detail has changed, which stays as it is
    /// (`level_change.rs`).
    pub fn set_coat(&mut self, coat: f32, roughness: f32) {
        let steps = |value: f32| (value.clamp(0.0, 1.0) * STEPS).round();
        let pane = f32::from(self.is_pane());
        let change = self.texture_mapping[3] - self.texture_mapping[3] % ABOVE_COAT;
        self.texture_mapping[3] = change + pane + 2.0 * steps(coat) + 512.0 * steps(roughness);
    }

    /// Sets whether the object is a pane with full coverage after the cutoff (ADR-0154).
    pub fn set_pane(&mut self, pane: bool) {
        self.texture_mapping[3] += f32::from(pane) - f32::from(self.is_pane());
    }

    /// Whether a clear coat lies over the material.
    #[must_use]
    pub fn has_coat(&self) -> bool {
        self.texture_mapping[3] % 512.0 >= 2.0
    }

    fn is_pane(&self) -> bool {
        self.texture_mapping[3] % 2.0 >= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `row_coat` and `row_is_pane` of `coat_row.wgsl` read.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn read(row: &ModelUniformPbr) -> (bool, [f32; 2]) {
        let packed = row.texture_mapping[3] as u32;
        let steps = packed >> 1;
        let part = |steps: u32| steps as f32 / 255.0;
        (packed & 1 != 0, [part(steps & 255), part(steps >> 8)])
    }

    // REQ-RND-152, criterion 1
    #[test]
    fn req_rnd_152_a_row_keeps_the_coat_beside_the_mark_of_a_pane() {
        // Half a step, with room for the rounding of the floats.
        let near = |read: f32, given: f32| (read - given).abs() <= 0.501 / 255.0;
        for pane in [false, true] {
            for (coat, roughness) in [
                (0.0, 0.0),
                (0.35, 0.08),
                (0.6, 0.04),
                (1.0, 1.0),
                (0.0, 0.5),
            ] {
                let mut row = ModelUniformPbr::new();
                row.set_coat(coat, roughness);
                row.set_pane(pane);
                let (read_pane, read) = read(&row);
                assert_eq!(read_pane, pane);
                assert!(near(read[0], coat), "{coat}: {read:?}");
                assert!(near(read[1], roughness), "{roughness}: {read:?}");
                assert_eq!(row.has_coat(), coat > 0.0);
                // In the other order, and taken away again.
                row.set_coat(coat, roughness);
                assert_eq!(self::read(&row), (pane, read));
                row.set_pane(false);
                row.set_coat(0.0, 0.0);
                assert_eq!(row.texture_mapping[3], 0.0);
            }
        }
    }

    // REQ-RND-152, criterion 1
    #[test]
    fn req_rnd_152_values_outside_the_range_are_held_at_its_ends() {
        let mut row = ModelUniformPbr::new();
        row.set_coat(7.0, -3.0);
        assert_eq!(read(&row), (false, [1.0, 0.0]));
    }
}
