//! Which probe is drawn when: one side in a frame, and the filtering in the frame after the
//! sixth side.

use super::{ProbePlace, MAX_PROBES};

/// The work of one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Work {
    /// Nothing to draw.
    Rest,
    /// Draw a side of the cube of a probe.
    Side { cube: usize, side: u32 },
    /// Filter the drawn cube into the cube of a probe, which can be read from then on.
    Filter { cube: usize },
}

/// A probe, by the cube it has in the array.
#[derive(Debug, Clone, Copy)]
struct Cube {
    place: ProbePlace,
    /// Whether it was filtered at least once.
    ready: bool,
    /// Whether it has to be drawn again.
    pending: bool,
    /// Whether it was drawn while the probes that it sees could not be read: its mirrors show
    /// the sky, and it is drawn once more.
    first: bool,
}

/// Keeps track of the probes and of what is drawn next.
#[derive(Debug, Default)]
pub(crate) struct Schedule {
    /// The probes, by their cube. A cube keeps its probe while the probe stays.
    cubes: Vec<Option<Cube>>,
    /// The cube that is being drawn, and its next side; 6 is the filtering.
    drawing: Option<(usize, u32)>,
}

impl Schedule {
    /// Takes the probes of this frame, at most [`MAX_PROBES`]. A probe that was there keeps its
    /// cube; a new one gets a free cube and waits to be drawn. Returns the number of cubes
    /// needed.
    pub fn place(&mut self, places: &[ProbePlace]) -> usize {
        let places = &places[..places.len().min(MAX_PROBES)];
        let kept = |place: &ProbePlace| places.contains(place);
        for cube in &mut self.cubes {
            if cube.is_some_and(|cube| !kept(&cube.place)) {
                *cube = None;
            }
        }
        if let Some((cube, _)) = self.drawing {
            if self.cubes[cube].is_none() {
                self.drawing = None;
            }
        }
        for place in places {
            let known = self.cubes.iter().flatten().any(|cube| cube.place == *place);
            if known {
                continue;
            }
            let cube = Some(Cube {
                place: *place,
                ready: false,
                pending: true,
                first: true,
            });
            match self.cubes.iter().position(Option::is_none) {
                Some(free) => self.cubes[free] = cube,
                None => self.cubes.push(cube),
            }
        }
        while self.cubes.last().is_some_and(Option::is_none) {
            self.cubes.pop();
        }
        self.cubes.len()
    }

    /// Something that probes see has changed: every probe is drawn again, after the one that is
    /// being drawn.
    pub fn changed(&mut self) {
        for cube in self.cubes.iter_mut().flatten() {
            cube.pending = true;
        }
    }

    /// The cubes lost what they held: every probe is drawn anew before it is read again.
    pub fn forget(&mut self) {
        self.drawing = None;
        for cube in self.cubes.iter_mut().flatten() {
            cube.ready = false;
            cube.pending = true;
            cube.first = true;
        }
    }

    /// The work of this frame. Probes that cannot be read yet come first.
    pub fn next(&mut self) -> Work {
        if let Some((cube, side)) = self.drawing {
            if side == 6 {
                self.filtered(cube);
                return Work::Filter { cube };
            }
            self.drawing = Some((cube, side + 1));
            return Work::Side { cube, side };
        }
        let Some(cube) = self.waiting(false).or_else(|| self.waiting(true)) else {
            return Work::Rest;
        };
        if let Some(found) = &mut self.cubes[cube] {
            found.pending = false;
        }
        self.drawing = Some((cube, 1));
        Work::Side { cube, side: 0 }
    }

    /// The cube `cube` is filtered in this frame: it can be read from now on, and a probe that
    /// was drawn for the first time is drawn once more.
    fn filtered(&mut self, cube: usize) {
        self.drawing = None;
        if let Some(cube) = &mut self.cubes[cube] {
            cube.ready = true;
            cube.pending |= std::mem::take(&mut cube.first);
        }
    }

    /// The first cube that waits to be drawn and can be read (`ready`) or not.
    fn waiting(&self, ready: bool) -> Option<usize> {
        let waits = |cube: &Cube| cube.pending && cube.ready == ready;
        self.cubes
            .iter()
            .position(|cube| cube.as_ref().is_some_and(waits))
    }

    /// The probe of the cube `cube`.
    pub fn place_of(&self, cube: usize) -> Option<ProbePlace> {
        self.cubes
            .get(cube)
            .copied()
            .flatten()
            .map(|cube| cube.place)
    }

    /// The probes that can be read, each with its cube, the smallest box first.
    pub fn readable(&self) -> Vec<(usize, ProbePlace)> {
        let mut readable: Vec<_> = (0..)
            .zip(&self.cubes)
            .filter_map(|(index, cube)| cube.filter(|c| c.ready).map(|c| (index, c.place)))
            .collect();
        readable.sort_by(|a, b| a.1.volume().total_cmp(&b.1.volume()));
        readable
    }

    /// Whether nothing waits to be drawn.
    #[cfg(test)]
    pub fn rests(&self) -> bool {
        self.drawing.is_none() && self.cubes.iter().flatten().all(|cube| !cube.pending)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn place(x: f32, size: f32) -> ProbePlace {
        ProbePlace {
            center: Vec3::new(x, 0.0, 0.0),
            half_size: Vec3::splat(size),
            border: 0.5,
            texels: crate::reflection_probes::PROBE_SIZE,
        }
    }

    /// The work of the next `frames` frames.
    fn run(schedule: &mut Schedule, frames: usize) -> Vec<Work> {
        (0..frames).map(|_| schedule.next()).collect()
    }

    // REQ-RND-061, criterion 1
    #[test]
    fn req_rnd_061_a_new_probe_is_drawn_side_by_side_and_filtered_in_seven_frames() {
        let mut schedule = Schedule::default();
        assert_eq!(schedule.place(&[place(0.0, 1.0)]), 1);
        let drawing: Vec<_> = (0..6)
            .map(|side| Work::Side { cube: 0, side })
            .chain([Work::Filter { cube: 0 }])
            .collect();
        assert_eq!(run(&mut schedule, 7), drawing);
        assert_eq!(schedule.readable().len(), 1);
        // Once more, now that its mirrors can show it.
        assert_eq!(run(&mut schedule, 7), drawing);
        assert_eq!(schedule.next(), Work::Rest);
        assert!(schedule.rests());
    }

    // REQ-RND-061, criterion 3
    #[test]
    fn req_rnd_061_a_probe_is_not_drawn_while_nothing_changes() {
        let mut schedule = Schedule::default();
        schedule.place(&[place(0.0, 1.0)]);
        run(&mut schedule, 14);
        for _ in 0..30 {
            schedule.place(&[place(0.0, 1.0)]);
            assert_eq!(schedule.next(), Work::Rest);
        }
    }

    #[test]
    fn a_change_while_drawing_draws_the_probe_again_after_it() {
        let mut schedule = Schedule::default();
        schedule.place(&[place(0.0, 1.0)]);
        run(&mut schedule, 10);
        schedule.changed();
        let work = run(&mut schedule, 11);
        assert_eq!(work[3], Work::Filter { cube: 0 });
        assert_eq!(work[4], Work::Side { cube: 0, side: 0 });
        assert_eq!(work[10], Work::Filter { cube: 0 });
    }

    #[test]
    fn a_probe_that_stays_keeps_its_cube_and_a_new_one_takes_a_free_one() {
        let mut schedule = Schedule::default();
        schedule.place(&[place(0.0, 1.0), place(5.0, 1.0)]);
        run(&mut schedule, 28);
        assert_eq!(schedule.readable().len(), 2);
        schedule.place(&[place(5.0, 1.0), place(9.0, 1.0)]);
        let readable = schedule.readable();
        assert_eq!(readable, vec![(1, place(5.0, 1.0))]);
        assert_eq!(schedule.next(), Work::Side { cube: 0, side: 0 });
    }

    #[test]
    fn the_smaller_box_is_read_first() {
        let mut schedule = Schedule::default();
        schedule.place(&[place(0.0, 4.0), place(1.0, 1.0)]);
        run(&mut schedule, 28);
        let order: Vec<usize> = schedule.readable().iter().map(|(cube, _)| *cube).collect();
        assert_eq!(order, vec![1, 0]);
    }

    #[test]
    fn forgotten_cubes_are_not_read_until_they_are_drawn_again() {
        let mut schedule = Schedule::default();
        schedule.place(&[place(0.0, 1.0)]);
        run(&mut schedule, 7);
        schedule.forget();
        assert!(schedule.readable().is_empty());
        run(&mut schedule, 7);
        assert_eq!(schedule.readable().len(), 1);
    }
}
