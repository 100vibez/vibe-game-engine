//! Which body belongs to which lamp, from one frame to the next.

use std::collections::{HashMap, HashSet};

use vibe_core::ecs::Entity;

use super::{bodies_of_lamps, Body, Glow, Pairs, Said, Why};

/// The lamps and the glowing bodies as they were judged last.
///
/// Two are judged when the later of them appears, and not again because one moves: a torch
/// that is carried past a glowing button must not take its light away for a moment.
#[derive(Default)]
pub(crate) struct LampBodies {
    pairs: Pairs,
    bodies: HashSet<Entity>,
    lamps: HashSet<Entity>,
    said: HashMap<Entity, Said>,
    /// Whether an author works on the scene, and every frame judges anew.
    edited: bool,
}

impl LampBodies {
    /// Says whether an author works on the scene.
    pub fn set_edited(&mut self, edited: bool) {
        self.edited = edited;
    }

    /// Every glowing body, with its lamp and why it has it, if it has one.
    pub fn all(&self) -> impl Iterator<Item = (Entity, Option<(Entity, Why)>)> + '_ {
        let bodies = self.bodies.iter();
        bodies.map(|body| (*body, self.pairs.get(body).copied()))
    }

    /// Takes the lamps of a frame and its glowing bodies, which are only made when something
    /// has to be judged. `glows` are their entities. Returns those that a lit lamp stands for.
    pub fn judge(
        &mut self,
        glow: &Glow,
        glows: &HashSet<Entity>,
        bodies: impl FnOnce() -> Vec<Body>,
    ) -> HashSet<Entity> {
        let lamps: HashSet<Entity> = glow.lamps.iter().map(|lamp| lamp.entity).collect();
        if self.edited || self.bodies != *glows || self.lamps != lamps || self.said != glow.said {
            let nothing = Pairs::new();
            let decided = if self.edited { &nothing } else { &self.pairs };
            let is_new = |entity: Entity| {
                let known = self.bodies.contains(&entity) || self.lamps.contains(&entity);
                self.edited || !known || self.said.contains_key(&entity)
            };
            let all = (&bodies()[..], &glow.lamps[..]);
            self.pairs = bodies_of_lamps(all, &glow.said, decided, is_new);
            self.bodies = glows.clone();
            self.lamps = lamps;
            self.said.clone_from(&glow.said);
        }
        let lit = glow.lamps.iter().filter(|lamp| lamp.lit);
        let lit: HashSet<Entity> = lit.map(|lamp| lamp.entity).collect();
        let stood_for = self
            .pairs
            .iter()
            .filter(|(_, (lamp, _))| lit.contains(lamp));
        stood_for.map(|(body, _)| *body).collect()
    }
}
