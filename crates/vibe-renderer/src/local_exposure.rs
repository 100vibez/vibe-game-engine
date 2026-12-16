//! Local exposure: parts of the picture far brighter than middle grey get a lower exposure
//! of their own, so that a daylit window seen from a lamp-lit room keeps its detail
//! (ADR-0125, REQ-RND-075).
//!
//! The picture is split into a base, its brightness smoothed but kept apart across edges,
//! and the detail on it (Durand and Dorsey 2002, SIGGRAPH). The base is found in a
//! bilateral grid (Chen, Paris and Durand 2007, SIGGRAPH): cells of the picture, each with
//! bins of brightness in stops. A pixel reads the bin of its own brightness, so the base
//! does not mix a window with the wall around it. Part of a wide blur of the brightness is
//! mixed in, so that a small highlight, which has a bin of its own, stays brighter than what
//! is around it (Patry 2021, SIGGRAPH course Advances in Real-Time Rendering in Games).
//!
//! Only the base above [`LocalExposureSettings::highlights_from`] is compressed, so that a
//! picture without such light stays as it was; the detail stays as it is. Inside a large
//! bright region, such as the street that a window shows, the base keeps
//! [`LocalExposureSettings::region_contrast`] of each stop below the level of the region, so
//! that its sun and shade and its dark glass stay apart: the region as a whole is
//! compressed, not the differences inside it. Glow is compressed as light of its brightness.

/// Cells of the grid across the picture.
pub(crate) const GRID_WIDTH: u32 = 64;
/// Cells of the grid down the picture.
pub(crate) const GRID_HEIGHT: u32 = 32;
/// Bins of brightness of each cell.
pub(crate) const GRID_DEPTH: u32 = 64;

/// How local exposure treats the bright parts of the picture.
///
/// ```
/// use vibe_renderer::LocalExposureSettings;
///
/// let settings = LocalExposureSettings::default();
/// assert_eq!(settings.highlights_from, 1.0);
/// assert!(settings.highlight_contrast < settings.region_contrast);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalExposureSettings {
    /// Stops above middle grey (0.18 after the exposure) at which the brightness of a
    /// region is compressed. The compression comes in softly over one stop around it;
    /// half a stop below it, the picture stays as it is.
    pub highlights_from: f32,
    /// The part of each stop above [`Self::highlights_from`] that a region keeps: 1 keeps
    /// all of them, 0.5 half. The detail inside the region keeps all of its contrast.
    pub highlight_contrast: f32,
    /// The part of each stop that the base keeps for 3 stops below the level of the large
    /// bright region around it, the brightness of the brightest fifth of the region: the
    /// sun and the shade of a street seen through a window, its walls and its dark glass.
    /// Below those 3 stops the base keeps [`Self::highlight_contrast`] of each stop again,
    /// until it reaches the light as it is. 1 keeps all of the contrast inside the region;
    /// [`Self::highlight_contrast`] or less compresses it as much as the region.
    pub region_contrast: f32,
}

impl Default for LocalExposureSettings {
    /// Regions less than half a stop above middle grey stay as they are, and the compression
    /// comes in softly over the stop around 1 stop above it: the sunlit walls of the demo's
    /// Courtyard, 1.2 stops above middle grey, lose a tenth of a stop. Further up a region
    /// keeps a fifth of each stop: the sunlit street that the Room's window shows, 6.5 stops
    /// above middle grey, is shown about 2 stops above it, and a lamp's shade 6.3 stops
    /// above it also at 2 stops. Inside such a region the base keeps four fifths of each
    /// stop below its level: the shade of the street, 2.2 stops below its sun, is shown a
    /// stop below it, and its dark glass lower still (ADR-0125).
    fn default() -> Self {
        Self {
            highlights_from: 1.0,
            highlight_contrast: 0.2,
            region_contrast: 0.8,
        }
    }
}
