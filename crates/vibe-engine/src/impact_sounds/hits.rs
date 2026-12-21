//! The hits of the pairs: the contacts of one pair within 30 ms of simulated time are one
//! hit, its loudest contact, released at the last step of its window (REQ-AUDIO-014,
//! criteria 6 and 8).

use std::collections::BTreeMap;
use std::time::Duration;

use glam::Vec3;
use vibe_audio::ImpactSound;
use vibe_core::ecs::Entity;

/// The time after the first contact of a pair within which a step joins its hit.
const WINDOW: Duration = Duration::from_millis(30);

/// A hit far quieter than the loudest released in its step, by this factor (40 dB), is not
/// played.
const QUIET: f32 = 0.01;

/// Two entities that touch, the lower first.
pub(crate) type Pair = (Entity, Entity);

/// One contact of a pair, with the voice of each side that sounds.
#[derive(Clone, Debug)]
pub(crate) struct Contact {
    pub point: Vec3,
    pub speed: f32,
    /// The voices, the lower entity's first, each with its level.
    pub voices: Vec<(Entity, ImpactSound, f32)>,
}

impl Contact {
    /// Its level: the largest level of its voices.
    pub(crate) fn level(&self) -> f32 {
        self.voices
            .iter()
            .fold(0.0_f32, |top, (.., level)| top.max(*level))
    }
}

/// A hit of a pair whose window is open, or that was released.
#[derive(Clone, Debug)]
pub(crate) struct Hit {
    pub pair: Pair,
    pub first_step: u64,
    pub last_step: u64,
    pub contacts: u32,
    /// The loudest contact so far; of equal ones, the first.
    pub winner: Contact,
}

/// The open windows, by pair.
#[derive(Default)]
pub(crate) struct Windows {
    open: BTreeMap<Pair, Hit>,
}

/// The number of steps after the first one that a window holds: those that start less than
/// 30 ms after the first.
pub(crate) fn later_steps(step: Duration) -> u64 {
    let step = step.as_nanos().max(1);
    let window = WINDOW.as_nanos();
    u64::try_from((window - 1) / step).unwrap_or(u64::MAX)
}

impl Windows {
    /// The step of the first contact of the open window of `pair`, if it has one.
    pub(crate) fn first_step(&self, pair: Pair) -> Option<u64> {
        self.open.get(&pair).map(|hit| hit.first_step)
    }

    /// Adds a contact of `pair` in `step`: it joins the open window of the pair, or opens one
    /// that holds `later` more steps.
    pub(crate) fn add(&mut self, pair: Pair, step: u64, later: u64, contact: Contact) {
        if let Some(hit) = self.open.get_mut(&pair) {
            hit.contacts += 1;
            if contact.level() > hit.winner.level() {
                hit.winner = contact;
            }
            return;
        }
        let hit = Hit {
            pair,
            first_step: step,
            last_step: step.saturating_add(later),
            contacts: 1,
            winner: contact,
        };
        self.open.insert(pair, hit);
    }

    /// The hits whose window closes at `step`, in the order of their pairs, without those far
    /// quieter than the loudest of them. The winner of each hit was chosen by the levels of its
    /// contacts when they came; `heard` gives each of its voices the level at which it is
    /// heard at the release, which the cutoff compares.
    pub(crate) fn release(&mut self, step: u64, heard: impl Fn(&ImpactSound) -> f32) -> Vec<Hit> {
        let closing: Vec<Pair> = (self.open.iter())
            .filter(|(_, hit)| hit.last_step <= step)
            .map(|(pair, _)| *pair)
            .collect();
        let mut hits: Vec<Hit> = closing
            .iter()
            .filter_map(|pair| self.open.remove(pair))
            .collect();
        for (_, sound, level) in hits.iter_mut().flat_map(|hit| &mut hit.winner.voices) {
            *level = heard(sound);
        }
        let loudest = hits
            .iter()
            .fold(0.0_f32, |top, hit| top.max(hit.winner.level()));
        hits.into_iter()
            .filter(|hit| hit.winner.level() >= loudest * QUIET)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_audio::{Hit as Struck, ImpactDescription};
    use vibe_core::ecs::World;

    fn contact(level: f32, x: f32) -> Contact {
        let mut world = World::new();
        let entity = world.spawn_empty();
        let hit = Struck {
            speed: 1.0,
            size: 0.4,
            seed: 1,
        };
        let sound = ImpactSound {
            description: ImpactDescription::default(),
            hit,
            point: Vec3::X * x,
            strength: level,
        };
        Contact {
            point: Vec3::X * x,
            speed: 1.0,
            voices: vec![(entity, sound, level)],
        }
    }

    /// Levels as the contacts gave them: the tests make the strength the level.
    fn strength(sound: &ImpactSound) -> f32 {
        sound.strength
    }

    fn pair() -> Pair {
        let mut world = World::new();
        (world.spawn_empty(), world.spawn_empty())
    }

    #[test]
    fn a_window_holds_the_steps_that_start_within_30_ms() {
        assert_eq!(later_steps(Duration::from_millis(1)), 29);
        assert_eq!(later_steps(Duration::from_secs_f64(1.0 / 60.0)), 1);
        assert_eq!(later_steps(Duration::from_secs_f64(1.0 / 120.0)), 3);
        assert_eq!(later_steps(Duration::from_millis(30)), 0);
    }

    #[test]
    fn the_loudest_contact_wins_and_the_first_of_equal_ones() {
        let mut windows = Windows::default();
        let pair = pair();
        windows.add(pair, 1, 2, contact(0.2, 1.0));
        windows.add(pair, 2, 2, contact(0.5, 2.0));
        windows.add(pair, 3, 2, contact(0.5, 3.0));
        assert!(windows.release(2, strength).is_empty());
        let hits = windows.release(3, strength);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].contacts, hits[0].winner.point.x), (3, 2.0));
        assert_eq!((hits[0].first_step, hits[0].last_step), (1, 3));
    }

    #[test]
    fn a_hit_40_db_below_the_loudest_of_its_step_is_dropped() {
        let mut windows = Windows::default();
        let (a, b) = pair();
        let (c, d) = pair();
        windows.add((a, b), 1, 0, contact(1.0, 0.0));
        windows.add((c, d), 1, 0, contact(0.009, 0.0));
        assert_eq!(windows.release(1, strength).len(), 1);
        windows.add((c, d), 2, 0, contact(0.009, 0.0));
        assert_eq!(windows.release(2, strength).len(), 1, "alone in its step");
    }
}
