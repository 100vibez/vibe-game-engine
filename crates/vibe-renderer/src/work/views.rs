//! What the camera and each shadow map of the sun draw of the scene (REQ-RND-155).

use std::sync::atomic::{AtomicU64, Ordering};

use super::{add, count};

/// What one view of the scene draws, each object once, however many passes draw it. Glass that
/// is drawn once for each colour counts once too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ViewCounts {
    /// Draw calls.
    pub draw_calls: u64,
    /// Triangles that they draw, all instances together.
    pub triangles: u64,
}

#[derive(Debug, Default)]
pub(super) struct ViewTotals {
    draw_calls: AtomicU64,
    triangles: AtomicU64,
}

impl ViewTotals {
    pub fn add(&self, counts: ViewCounts) {
        add(&self.draw_calls, counts.draw_calls);
        add(&self.triangles, counts.triangles);
    }

    pub fn take(&self) -> ViewCounts {
        ViewCounts {
            draw_calls: self.draw_calls.swap(0, Ordering::Relaxed),
            triangles: self.triangles.swap(0, Ordering::Relaxed),
        }
    }
}

/// Counts what the camera sees.
pub(crate) fn count_camera(counts: ViewCounts) {
    count(|totals| totals.camera.add(counts));
}

/// Counts what is drawn into the shadow map `map` of the sun.
pub(crate) fn count_sun_map(map: usize, counts: ViewCounts) {
    count(|totals| totals.sun_maps[map].add(counts));
}
