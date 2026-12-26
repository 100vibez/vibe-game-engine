//! How far from the view the air may read the probes of a grid that follows it (ADR-0190).
//!
//! Such a grid moves by whole cells, and only when the camera has gone a cell away from its
//! middle. At a place near its border the light of the probes is there in one frame and not in
//! the next. The air shows that: a step in its light goes through the whole picture. So it takes
//! the probes up to a border of its own, which moves with the camera as evenly as the camera
//! does, and lets go of them over a distance.

use glam::{IVec3, Vec3};

use super::follow::{even_place, ViewLine};

/// Cells between the border of the air and that of the grid around the same place. The grid can
/// stay a cell behind, and its light goes to nothing over the last half of a cell.
const MARGIN: f32 = 1.5;
/// Cells over which the probes are let go.
const FADE: f32 = 2.0;
/// Cells that the camera goes on while the border of the air moves out to the end of the scene,
/// once the grid is there: at half the length of that way, so at twice the speed of the camera.
const OPENS: f32 = 0.5 * MARGIN + 0.5 * FADE;
/// A border that no scene gets to, in metres.
const FAR: f32 = 1e9;

/// The box in which the air takes its light from the probes: nothing at its borders, and all of
/// it from `fade` metres inside of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeReach {
    /// The lowest corner of the box, in metres.
    pub low: Vec3,
    /// Its highest corner.
    pub high: Vec3,
    /// Metres from each border on which the light of the probes goes from nothing to all.
    pub fade: Vec3,
}

impl ProbeReach {
    /// The probes are read wherever they are, as those of a grid that stands still.
    pub const EVERYWHERE: Self = Self {
        low: Vec3::splat(-FAR),
        high: Vec3::splat(FAR),
        fade: Vec3::ONE,
    };

    /// The reach of a grid of `count` probes `spacing` apart that follows the view of a scene
    /// from `scene.0` to `scene.1`.
    ///
    /// Where the grid holds the end of the scene, there is nothing to let go for: the border is
    /// beyond it. It moves out there only after the grid has come to the end, since before that
    /// the grid still moves by whole cells.
    #[must_use]
    pub(super) fn following(
        scene: (Vec3, Vec3),
        (count, spacing): (IVec3, f32),
        view: ViewLine,
    ) -> Self {
        let place = even_place(scene, (count, spacing), view);
        let last = (count - 1).as_vec3();
        let [low, high] = place.past.map(|past| {
            let open = (past / OPENS).min(Vec3::ONE).max(place.holds_all);
            MARGIN - open * (MARGIN + FADE)
        });
        Self {
            low: (place.first + low) * spacing,
            high: (place.first + last - high) * spacing,
            fade: Vec3::splat(FADE * spacing),
        }
    }

    /// The share of the light of the probes that the air takes at a place. The shader has the
    /// same (`lit_air_probes.wgsl`).
    #[cfg(test)]
    fn share(&self, place: Vec3) -> f32 {
        let inside = ((place - self.low) / self.fade).min((self.high - place) / self.fade);
        inside.clamp(Vec3::ZERO, Vec3::ONE).element_product()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gi::follow::first_cell;

    const SCENE: (Vec3, Vec3) = (
        Vec3::new(-100.0, 0.0, -100.0),
        Vec3::new(100.0, 12.0, 100.0),
    );
    const GRID: (IVec3, f32) = (IVec3::new(22, 8, 22), 2.5);

    fn at(x: f32) -> ViewLine {
        ViewLine::at(Vec3::new(x, 1.7, 0.0))
    }

    #[test]
    fn a_walk_changes_the_share_of_no_place_by_a_step() {
        // 5 cm in a frame is 3 m/s at 60 frames in a second.
        let step = 0.05;
        let places = (-90..=90).map(|x| Vec3::new(x as f32 * 1.1, 1.0, 3.0));
        for place in places {
            let mut before = None;
            for frame in 0..4000 {
                let view = at(-100.0 + frame as f32 * step);
                let share = ProbeReach::following(SCENE, GRID, view).share(place);
                let change = (share - before.unwrap_or(share)).abs();
                // Twice as fast as the camera, where the border moves out to the scene's end.
                assert!(
                    change <= 2.0 * step / (FADE * GRID.1) + 1e-4,
                    "{place}: {change}"
                );
                before = Some(share);
            }
        }
    }

    #[test]
    fn the_air_reads_no_place_at_the_border_of_the_grid() {
        let mut now = None;
        for frame in 0..4000 {
            let view = at(-100.0 + frame as f32 * 0.05);
            let first = first_cell(SCENE, GRID, view, now);
            now = Some(first);
            let reach = ProbeReach::following(SCENE, GRID, view);
            // Half a cell inside the border, unless the scene ends there.
            let ends = [(first.x, -1.0), (first.x + GRID.0.x - 1, 1.0)];
            let ends = ends.map(|(end, outward)| ((end as f32 - outward * 0.5) * GRID.1, outward));
            for (x, outward) in ends.into_iter().filter(|(x, _)| x.abs() < 100.0) {
                let share = reach.share(Vec3::new(x + outward * 0.01, 1.0, 0.0));
                assert_eq!(share, 0.0, "at {x} with the camera at {}", view.from.x);
            }
        }
    }

    #[test]
    fn places_near_the_camera_and_at_the_end_of_the_scene_have_all_of_it() {
        for x in [-100.0, -60.0, 0.0, 35.0, 100.0] {
            let reach = ProbeReach::following(SCENE, GRID, at(x));
            for aside in [-10.0, 0.0, 10.0] {
                let place = Vec3::new((x + aside).clamp(-100.0, 100.0), 11.9, 0.0);
                assert_eq!(reach.share(place), 1.0, "{place} from {x}");
            }
        }
        assert_eq!(ProbeReach::EVERYWHERE.share(Vec3::splat(5000.0)), 1.0);
    }
}
