//! The limit on the number of sounds that play at once (REQ-AUDIO-012): which sounds start
//! when more are asked for than the output has voices, and which playing sound gives way.
//!
//! Each sound has a [`Rank`]: whether it never gives way (music), the priority of its
//! source, and its level as heard. When the output is full, a new sound takes the voice of
//! the weakest sound that plays: the lowest priority, then the quietest, then the oldest. A
//! new sound that would be weaker than every sound that plays does not start.

use std::cmp::Ordering;

use crate::components::{AudioGroup, AudioSource};

/// What decides whether a sound keeps its voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rank {
    /// The sound never gives way: a sound of the group `Music`.
    pub kept: bool,
    /// The priority of the source: a higher one keeps its voice.
    pub priority: i32,
    /// The amplitude at which it is heard, from its gains ([`level_of`]).
    pub level: f32,
}

impl Rank {
    /// The rank of a source heard with `gains`.
    pub(crate) fn of(source: &AudioSource, gains: (f32, f32)) -> Self {
        Self {
            kept: source.group == AudioGroup::Music,
            priority: source.priority,
            level: level_of(gains),
        }
    }

    /// Orders by whether a sound is kept, then by priority, then by level.
    fn order(&self, other: &Self) -> Ordering {
        self.kept
            .cmp(&other.kept)
            .then(self.priority.cmp(&other.priority))
            .then(self.level.total_cmp(&other.level))
    }
}

/// The level at which a sound with the gains of its two channels is heard: the root of the
/// mean of their squares. The pan law keeps the power, so the level does not depend on the
/// side: it is the volume of the source, times its group and the master, times the gain of
/// its distance.
pub(crate) fn level_of((left, right): (f32, f32)) -> f32 {
    f32::midpoint(left * left, right * right).sqrt()
}

/// A sound that plays, as the limit sees it, with what names it: `K`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held<K> {
    /// What names it, or `None` for a sound that starts in this frame.
    pub entity: Option<K>,
    pub rank: Rank,
    /// When it started: a smaller number is older.
    pub started: u64,
}

/// What the limit decided for the sounds of a frame.
#[derive(Debug, PartialEq)]
pub(crate) struct Admission<K> {
    /// For each new sound, in the order in which they were given, whether it starts.
    pub start: Vec<bool>,
    /// The sounds that play and give way to new ones.
    pub give_way: Vec<K>,
}

/// Decides which of the `new` sounds start, when `held` play and the output has `max`
/// voices, and which of `held` give way.
///
/// The new sounds are taken from the strongest to the weakest, and those of equal rank in
/// the order given. While a voice is free, a new sound takes it. Then a new sound takes the
/// voice of the weakest sound that plays and may give way, if it is not weaker than that
/// sound: of two of equal rank, the older gives way. A new sound that is weaker, or finds
/// only sounds that never give way, does not start. A sound that starts in a frame never
/// takes the voice of another that starts in the same frame.
pub(crate) fn admit<K: Copy>(mut held: Vec<Held<K>>, new: &[Rank], max: usize) -> Admission<K> {
    let mut admission = Admission {
        start: vec![false; new.len()],
        give_way: Vec::new(),
    };
    let mut order: Vec<usize> = (0..new.len()).collect();
    order.sort_by(|a, b| new[*b].order(&new[*a]).then(a.cmp(b)));
    for index in order {
        let rank = new[index];
        if held.len() >= max {
            let Some(weakest) = weakest(&held) else {
                continue;
            };
            let Some(entity) = held[weakest].entity else {
                continue;
            };
            if rank.order(&held[weakest].rank).is_lt() {
                continue;
            }
            held.swap_remove(weakest);
            admission.give_way.push(entity);
        }
        held.push(Held {
            entity: None,
            rank,
            started: u64::MAX,
        });
        admission.start[index] = true;
    }
    admission
}

/// The index of the weakest sound that may give way: not kept, the lowest priority, then
/// the quietest, then the oldest.
fn weakest<K>(held: &[Held<K>]) -> Option<usize> {
    held.iter()
        .enumerate()
        .filter(|(_, sound)| !sound.rank.kept)
        .min_by(|(_, a), (_, b)| a.rank.order(&b.rank).then(a.started.cmp(&b.started)))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::ecs::{Entity, World};

    fn effect(priority: i32, level: f32) -> Rank {
        Rank {
            kept: false,
            priority,
            level,
        }
    }

    fn music(level: f32) -> Rank {
        Rank {
            kept: true,
            ..effect(0, level)
        }
    }

    /// Sounds that play, each with its entity, started in the order given.
    fn playing(ranks: &[Rank]) -> (Vec<Held<Entity>>, Vec<Entity>) {
        let mut world = World::new();
        let entities: Vec<Entity> = ranks.iter().map(|_| world.spawn(())).collect();
        let held = ranks
            .iter()
            .zip(&entities)
            .enumerate()
            .map(|(started, (rank, entity))| Held {
                entity: Some(*entity),
                rank: *rank,
                started: started as u64,
            })
            .collect();
        (held, entities)
    }

    #[test]
    fn free_voices_are_taken_and_then_the_loudest_new_sounds_start() {
        let new = [0.1, 0.9, 0.5, 0.7, 0.3].map(|level| effect(0, level));
        let admission = admit::<Entity>(Vec::new(), &new, 3);
        assert_eq!(admission.start, [false, true, true, true, false]);
        assert!(admission.give_way.is_empty());
    }

    #[test]
    fn the_quietest_gives_way_and_a_quieter_new_sound_does_not_start() {
        let (held, entities) = playing(&[effect(0, 0.5), effect(0, 0.2), effect(0, 0.8)]);
        let admission = admit(held, &[effect(0, 0.3), effect(0, 0.1)], 3);
        assert_eq!(admission.start, [true, false]);
        assert_eq!(admission.give_way, [entities[1]]);
    }

    #[test]
    fn a_higher_priority_wins_over_a_louder_sound() {
        let (held, entities) = playing(&[effect(1, 0.1), effect(0, 0.9)]);
        let admission = admit(held.clone(), &[effect(0, 0.5)], 2);
        assert_eq!(admission.start, [false]);
        let admission = admit(held, &[effect(2, 0.01)], 2);
        assert_eq!(admission.give_way, [entities[1]]);
    }

    #[test]
    fn of_equal_sounds_the_oldest_gives_way() {
        let (held, entities) = playing(&[effect(0, 0.5), effect(0, 0.5), effect(0, 0.5)]);
        let admission = admit(held, &[effect(0, 0.5)], 3);
        assert_eq!(admission.start, [true]);
        assert_eq!(admission.give_way, [entities[0]]);
    }

    #[test]
    fn music_never_gives_way_and_takes_the_voice_of_an_effect() {
        let (held, entities) = playing(&[music(0.01), effect(5, 1.0)]);
        let admission = admit(held, &[effect(9, 1.0), music(0.01)], 2);
        assert_eq!(admission.start, [false, true]);
        assert_eq!(admission.give_way, [entities[1]]);
        let (held, _) = playing(&[music(0.5), music(0.5)]);
        assert_eq!(admit(held, &[music(1.0)], 2).start, [false]);
    }

    #[test]
    fn sounds_of_one_frame_do_not_take_each_others_voices() {
        let new = [effect(0, 0.5); 6];
        let admission = admit::<Entity>(Vec::new(), &new, 2);
        assert_eq!(admission.start, [true, true, false, false, false, false]);
        assert!(admission.give_way.is_empty());
    }

    #[test]
    fn no_voice_starts_nothing() {
        let admission = admit::<Entity>(Vec::new(), &[music(1.0), effect(0, 1.0)], 0);
        assert_eq!(admission.start, [false, false]);
    }

    #[test]
    fn the_level_does_not_depend_on_the_side() {
        let middle = level_of((0.5, 0.5));
        let side = level_of((0.5 * std::f32::consts::SQRT_2, 0.0));
        assert!((middle - side).abs() < 1e-6);
        assert!((middle - 0.5).abs() < 1e-6);
    }
}
