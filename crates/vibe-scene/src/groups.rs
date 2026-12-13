//! Things that are joined into groups, by their place in a list.

/// Which things of a list are one group. Each thing has the place of a thing of its group
/// that comes before it, and the first thing of a group has its own place.
pub(crate) struct Groups(Vec<usize>);

impl Groups {
    /// `count` things, each a group of its own.
    pub(crate) fn new(count: usize) -> Self {
        Self((0..count).collect())
    }

    /// The first thing of the group of a thing.
    pub(crate) fn first_of(&mut self, thing: usize) -> usize {
        let mut first = thing;
        while self.0[first] != first {
            first = self.0[first];
        }
        // Every thing on the way gets the first one, so the next question is short.
        let mut current = thing;
        while self.0[current] != first {
            current = std::mem::replace(&mut self.0[current], first);
        }
        first
    }

    /// Makes the groups of two things one group.
    pub(crate) fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.first_of(one), self.first_of(other));
        self.0[one.max(other)] = one.min(other);
    }
}
