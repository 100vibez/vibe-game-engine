//! Which objects of the table a list looks at (REQ-RND-178).
//!
//! The table has the objects of every level of detail all the time, and a view draws one level
//! of each thing. The objects of a level of a thing follow each other in the table, so a list
//! asks once for all of them and does not touch those that its view leaves out.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{DrawObject, InLevels, ObjectTable, Viewer};

/// Objects that follow each other in the table and are in the same levels of the same thing, or
/// in none.
#[derive(Debug, Clone, PartialEq)]
struct Run {
    objects: Range<usize>,
    part: Option<InLevels>,
}

/// All objects of the table, in its order.
#[derive(Default)]
pub(super) struct Runs {
    runs: Vec<Run>,
    /// How many objects have been looked at since the frame began.
    walked: AtomicU64,
}

impl Runs {
    /// The runs of objects with these levels, one after the other.
    pub fn of<'a>(parts: impl Iterator<Item = Option<&'a InLevels>>) -> Self {
        let mut runs: Vec<Run> = Vec::new();
        for (index, part) in parts.enumerate() {
            match runs.last_mut() {
                Some(run) if run.part.as_ref() == part => run.objects.end = index + 1,
                _ => runs.push(Run {
                    objects: index..index + 1,
                    part: part.cloned(),
                }),
            }
        }
        Self {
            runs,
            walked: AtomicU64::new(0),
        }
    }

    /// The numbers of the objects in no level, and of those in levels that `takes` lets through.
    fn walk<'a>(
        &'a self,
        takes: impl Fn(&InLevels) -> bool + 'a,
    ) -> impl Iterator<Item = usize> + 'a {
        let taken = move |run: &&Run| run.part.as_ref().is_none_or(&takes);
        self.runs.iter().filter(taken).flat_map(|run| {
            let count = run.objects.len() as u64;
            self.walked.fetch_add(count, Ordering::Relaxed);
            run.objects.clone()
        })
    }

    pub fn begin_frame(&mut self) {
        *self.walked.get_mut() = 0;
    }
}

impl ObjectTable {
    /// The objects of the levels that `viewer` has, which chose `levels`, with their numbers and
    /// in the order of the table. Things without levels are all there.
    pub(super) fn walk<'a>(
        &'a self,
        viewer: Viewer,
        levels: &'a [usize],
    ) -> impl Iterator<Item = (usize, &'a DrawObject)> {
        let numbers = self
            .runs
            .walk(move |part| self.levels.lists(part, viewer, levels));
        numbers.map(|index| (index, &self.objects[index]))
    }

    /// The objects that the camera draws. While one level of detail gives way to another both are
    /// there, and the shader cuts them.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = &DrawObject> {
        self.walk(Viewer::Camera, &[]).map(|(_, object)| object)
    }

    /// The objects of the finest levels, and those in no level ([`DrawObject::is_finest`]).
    pub(crate) fn finest(&self) -> impl Iterator<Item = &DrawObject> {
        let numbers = self.runs.walk(|part| part.is_finest);
        numbers.map(|index| &self.objects[index])
    }

    /// Whether `is` holds for one of the objects that moved lately.
    pub(crate) fn any_moving(&self, is: impl Fn(&DrawObject) -> bool) -> bool {
        self.moving.keys().any(|index| is(&self.objects[*index]))
    }

    /// How many objects were looked at in this frame to find what each view draws.
    #[must_use]
    pub fn objects_walked(&self) -> u64 {
        self.runs.walked.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thing with one object in no level, and two trees of 16 objects in five levels.
    fn wood() -> Vec<Option<InLevels>> {
        let tree = |thing| {
            let levels = [8, 3, 2, 2, 1].into_iter().enumerate();
            levels.flat_map(move |(level, objects)| {
                let part = InLevels {
                    thing,
                    levels: level..level + 1,
                    is_finest: level == 0,
                };
                std::iter::repeat_n(Some(part), objects)
            })
        };
        std::iter::once(None)
            .chain(tree(0))
            .chain(tree(1))
            .collect()
    }

    // REQ-RND-178, criterion 1
    #[test]
    fn req_rnd_178_a_list_looks_at_the_levels_that_its_view_has() {
        let wood = wood();
        let mut runs = Runs::of(wood.iter().map(Option::as_ref));
        let chosen = [1, 3];
        let walked = runs.walk(|part| part.levels.contains(&chosen[part.thing as usize]));
        // The first has the objects 1 to 16, the second those from 17 on.
        assert_eq!(walked.collect::<Vec<_>>(), [0, 9, 10, 11, 30, 31]);
        assert_eq!(runs.walked.load(Ordering::Relaxed), 6);
        runs.begin_frame();
        assert_eq!(runs.walk(|_| true).count(), wood.len());
        assert_eq!(runs.walked.load(Ordering::Relaxed), 33);
    }
}
