//! The units of a part of a built world: the entities that are put into a world together
//! (REQ-SCENE-039).

use std::collections::HashMap;

use uuid::Uuid;

use super::{RuntimeEntity, RuntimeScene};
use crate::validate::check_part;
use crate::SceneError;

impl RuntimeScene {
    /// Divides the entities of a part of a built world ([`BuiltWorld`](crate::BuiltWorld))
    /// into its units: each entity without a parent in the part, with every entity of the
    /// part under it.
    ///
    /// For a cell these are the units of the build step (REQ-SCENE-034). The units are in
    /// the order of their first entities in the part, and each has its entities in the
    /// order of the part. Every entity is in one unit.
    ///
    /// # Errors
    ///
    /// An id that is used twice, and an entity that is its own ancestor. A part that the
    /// build step made has neither.
    pub fn into_units(self) -> Result<Vec<Vec<RuntimeEntity>>, SceneError> {
        check_part(&self.entities, |_| true)?;
        let parents: HashMap<Uuid, Option<Uuid>> = self
            .entities
            .iter()
            .map(|entity| (entity.id, entity.parent))
            .collect();
        // The unit of each entity, by the place of the unit in the result.
        let mut unit_of: HashMap<Uuid, usize> = HashMap::with_capacity(parents.len());
        let mut units: Vec<Vec<RuntimeEntity>> = Vec::new();
        for entity in self.entities {
            let unit = unit_of_entity(entity.id, &parents, &mut unit_of, units.len());
            if unit == units.len() {
                units.push(Vec::new());
            }
            units[unit].push(entity);
        }
        Ok(units)
    }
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
