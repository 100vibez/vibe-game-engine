//! The units of a runtime scene, and of a part of a built world: the entities that are put
//! into a world together (REQ-SCENE-039, REQ-SCENE-040, REQ-SCENE-044).

use std::collections::HashMap;

use uuid::Uuid;

use super::{RuntimeEntity, RuntimeScene};
use crate::groups::Groups;
use crate::validate::check_part;
use crate::SceneError;

impl RuntimeScene {
    /// Divides the entities of a runtime scene, or of a part of a built world
    /// ([`BuiltWorld`](crate::BuiltWorld)), into its units: each entity without a parent
    /// in the part, with every entity of the part under it. Two of these are one unit when
    /// [`RuntimeScene::together`] has an entity of the one with an entity of the other
    /// (REQ-SCENE-040).
    ///
    /// For a cell these are the units of the build step (REQ-SCENE-034). For a scene that
    /// is not a world, no component of a unit names an entity of another unit
    /// (REQ-SCENE-044). The units are in the order of their first entities in the part,
    /// and each has its entities in the order of the part. Every entity is in one unit.
    ///
    /// # Errors
    ///
    /// An id that is used twice, an entity that is its own ancestor, and
    /// [`SceneError::RuntimeScene`] for an id of [`RuntimeScene::together`] that no entity
    /// of the part has. A part that the build step made has none of them.
    pub fn into_units(self) -> Result<Vec<Vec<RuntimeEntity>>, SceneError> {
        check_part(&self.entities, |_| true)?;
        let parents: HashMap<Uuid, Option<Uuid>> = self
            .entities
            .iter()
            .map(|entity| (entity.id, entity.parent))
            .collect();
        // The unit that each entity has by its parents, by the place of its first entity.
        let mut unit_of: HashMap<Uuid, usize> = HashMap::with_capacity(parents.len());
        let mut count = 0;
        for entity in &self.entities {
            let unit = unit_of_entity(entity.id, &parents, &mut unit_of, count);
            count = count.max(unit + 1);
        }
        let mut groups = Groups::new(count);
        for (one, other) in &self.together {
            let unit = |id: &Uuid| {
                let found = unit_of.get(id).copied();
                found.ok_or_else(|| SceneError::RuntimeScene(not_in_the_part(*id)))
            };
            groups.join(unit(one)?, unit(other)?);
        }
        // The place in the result of each group of units, by its first unit.
        let mut place_of: HashMap<usize, usize> = HashMap::new();
        let mut units: Vec<Vec<RuntimeEntity>> = Vec::new();
        for entity in self.entities {
            let first = groups.first_of(unit_of[&entity.id]);
            let place = *place_of.entry(first).or_insert(units.len());
            if place == units.len() {
                units.push(Vec::new());
            }
            units[place].push(entity);
        }
        Ok(units)
    }
}

fn not_in_the_part(id: Uuid) -> String {
    format!("the part puts the entity {id} together with another, and has no entity with that id")
}

/// The unit of an entity: that of the entity at the top of its chain of parents in the
/// part, which is `new` when no entity of that chain has a unit yet. `unit_of` keeps the
/// answers for the whole chain.
fn unit_of_entity(
    entity: Uuid,
    parents: &HashMap<Uuid, Option<Uuid>>,
    unit_of: &mut HashMap<Uuid, usize>,
    new: usize,
) -> usize {
    let mut chain = vec![entity];
    let mut current = entity;
    let found = loop {
        if let Some(unit) = unit_of.get(&current) {
            break *unit;
        }
        // A parent that is not in the part ends the chain: it is in another part.
        let above = parents.get(&current).copied().flatten();
        match above.filter(|above| parents.contains_key(above)) {
            Some(above) => {
                chain.push(above);
                current = above;
            }
            None => break new,
        }
    };
    unit_of.extend(chain.into_iter().map(|id| (id, found)));
    found
}
