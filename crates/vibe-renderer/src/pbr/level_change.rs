//! How far one level of detail has given way to another, in the row of an object (REQ-RND-155).
//! `level_change.wgsl` reads it.

use super::ModelUniformPbr;

/// The first number that the clear coat and the mark of a pane do not use.
pub(super) const ABOVE_COAT: f32 = 131_072.0;

impl ModelUniformPbr {
    /// Sets that the object comes or goes as a level of detail: the part of the pixels that the
    /// new level has, from 0 to 1, and whether the object is the old level. `None` is an object
    /// that is all there.
    pub fn set_change(&mut self, change: Option<(f32, bool)>) {
        let steps = change.map_or(0.0, |(part, leaves)| {
            1.0 + (part.clamp(0.0, 1.0) * 62.0).round() + 64.0 * f32::from(leaves)
        });
        self.texture_mapping[3] = self.texture_mapping[3] % ABOVE_COAT + ABOVE_COAT * steps;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-155, criterion 5
    #[test]
    fn req_rnd_155_a_row_keeps_a_change_beside_the_coat() {
        let mut row = ModelUniformPbr::new();
        row.set_coat(1.0, 1.0);
        row.set_pane(true);
        let coat = row.texture_mapping[3];
        for (change, bits) in [
            (Some((0.0, false)), 1),
            (Some((1.0, false)), 63),
            (Some((0.5, true)), 64 + 32),
            (Some((1.0, true)), 127),
            (None, 0),
        ] {
            row.set_change(change);
            let packed = row.texture_mapping[3];
            assert_eq!(packed as u32 >> 17, bits, "{change:?}");
            assert_eq!(packed as u32 as f32, packed);
            assert!(row.has_coat());
        }
        assert_eq!(row.texture_mapping[3], coat);
        // A new coat leaves the change alone.
        row.set_change(Some((0.5, true)));
        let changing = row.texture_mapping[3];
        row.set_coat(0.0, 0.5);
        row.set_coat(1.0, 1.0);
        assert_eq!(row.texture_mapping[3], changing);
    }
}
