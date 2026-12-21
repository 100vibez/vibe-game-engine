//! How the play of a sound ended, and the entities that go when it has (REQ-AUDIO-013,
//! ADR-0152).

use std::collections::{HashMap, HashSet};

use vibe_core::ecs::Entity;

/// How the play of an [`AudioSource`](crate::AudioSource) ended.
/// [`AudioOutput::ended`](crate::AudioOutput::ended) gives it for an entity, from the frame in
/// which the engine sees the end until the next play.
///
/// Only `Finished` is the end of the sound. Every other one is a play that did not reach its
/// end, or a loop that ran out of samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoundEnd {
    /// The sound played to its end, also at no volume.
    Finished,
    /// There is no sound output, so nothing was played.
    NoOutput,
    /// The sound could not be loaded or decoded, or the source names no file that is loaded.
    Failed,
    /// The limit on voices did not let the sound start
    /// ([`AudioSettings::max_voices`](crate::AudioSettings::max_voices)).
    Refused,
    /// The sound gave its voice to another one, fading out if audible.
    Displaced,
    /// A looped sound ran out of samples.
    LoopRanOut,
    /// The game stopped the sound, while it played or waited to be loaded.
    Stopped,
}

/// The end of a play, and the frame of the sound systems in which it was seen.
struct Ended {
    end: SoundEnd,
    despawn: bool,
    frame: u64,
}

/// The ends of the plays of the entities, and which plays take their entity away.
#[derive(Default)]
pub(crate) struct Ends {
    /// The entities whose current play has not ended and takes the entity away at its end.
    despawn: HashSet<Entity>,
    ended: HashMap<Entity, Ended>,
    /// The runs of the sound systems so far.
    frame: u64,
}

impl Ends {
    /// Counts a new run of the sound systems.
    pub(crate) fn next_frame(&mut self) {
        self.frame += 1;
    }

    /// A new play of an entity: its old end goes, and the play takes the entity away at its
    /// end when `despawn` is on.
    pub(crate) fn begin(&mut self, entity: Entity, despawn: bool) {
        self.ended.remove(&entity);
        if despawn {
            self.despawn.insert(entity);
        } else {
            self.despawn.remove(&entity);
        }
    }

    /// Forgets the play of an entity and its end: a new source or none replaces it.
    pub(crate) fn forget(&mut self, entity: Entity) {
        self.ended.remove(&entity);
        self.despawn.remove(&entity);
    }

    /// Notes how the current play of an entity ended. The first end that is seen stays.
    pub(crate) fn end(&mut self, entity: Entity, end: SoundEnd) {
        let despawn = self.despawn.remove(&entity);
        let frame = self.frame;
        self.ended.entry(entity).or_insert(Ended {
            end,
            despawn,
            frame,
        });
    }

    /// How the play of an entity ended.
    pub(crate) fn of(&self, entity: Entity) -> Option<SoundEnd> {
        self.ended.get(&entity).map(|ended| ended.end)
    }

    /// Forgets the entities for which `has_source` is false.
    pub(crate) fn retain(&mut self, has_source: impl Fn(Entity) -> bool) {
        self.ended.retain(|entity, _| has_source(*entity));
        self.despawn.retain(|entity| has_source(*entity));
    }

    /// Before Input the counter still names the previous Derive. Treat a
    /// retained end as observed in the returning frame's Derive so the game
    /// gets a full Update before cleanup, even after a one-frame suspension.
    pub(crate) fn returned(&mut self, entity: Entity) {
        if let Some(ended) = self.ended.get_mut(&entity) {
            ended.frame = self.frame + 1;
        }
    }

    /// The entities to take away now: their play ended in an earlier run, and takes them
    /// away. They are forgotten.
    pub(crate) fn take_due(&mut self, active: impl Fn(Entity) -> bool) -> Vec<Entity> {
        let frame = self.frame;
        let mut due: Vec<Entity> = self
            .ended
            .iter()
            .filter(|(entity, ended)| ended.despawn && ended.frame < frame && active(**entity))
            .map(|(entity, _)| *entity)
            .collect();
        due.sort_unstable();
        for entity in &due {
            self.ended.remove(entity);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::ecs::World;

    #[test]
    fn the_first_end_stays_and_goes_one_run_later() {
        let mut world = World::new();
        let (kept, taken) = (world.spawn_empty(), world.spawn_empty());
        let mut ends = Ends::default();
        ends.next_frame();
        ends.begin(kept, false);
        ends.begin(taken, true);
        ends.end(kept, SoundEnd::Stopped);
        ends.end(taken, SoundEnd::Refused);
        ends.end(taken, SoundEnd::Finished);
        assert_eq!(ends.of(taken), Some(SoundEnd::Refused));
        assert!(
            ends.take_due(|_| true).is_empty(),
            "not in the run that saw the end"
        );

        ends.next_frame();
        assert_eq!(ends.take_due(|_| true), [taken]);
        assert_eq!(
            (ends.of(kept), ends.of(taken)),
            (Some(SoundEnd::Stopped), None)
        );
        ends.begin(kept, true);
        assert_eq!(ends.of(kept), None, "a new play forgets the old end");
    }
}
