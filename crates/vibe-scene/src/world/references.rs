//! Units of a world that a reference joins (REQ-SCENE-040): a component of an entity of
//! one unit names an entity of another.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use super::{cell_of, AlwaysLoadedEntity, Unit, WhyAlwaysLoaded, WorldParts};
use crate::entity_ref::texts;
use crate::groups::Groups;
use crate::{EntityBoxes, EntityData};

/// What a reference did to the parts of a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceEffect {
    /// The units of the two entities became one unit.
    JoinedUnits,
    /// The entity with the component is always loaded, so the unit of the entity that it
    /// names became always loaded.
    MadeAlwaysLoaded,
}

/// A component of an entity of a world that names an entity of a unit that its own entity
/// is not of. The build step puts the two together (REQ-SCENE-040), which can make a unit
/// large; this says which reference did it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitReference {
    /// The id of the entity with the component.
    pub entity_id: Uuid,
    /// The name of that entity.
    pub entity: String,
    /// The name of the component.
    pub component: String,
    /// The id of the entity that the component names.
    pub named_id: Uuid,
    /// The name of that entity.
    pub named: String,
    /// What the reference did.
    pub effect: ReferenceEffect,
}

/// Joins the units that a reference goes between, until none does, and makes always loaded
/// each unit that an entity names that is always loaded. `spawned` are the entities that
/// the parts are of, in the order of the scene.
pub(super) fn join(parts: &mut WorldParts, spawned: &[&EntityData], boxes: &EntityBoxes) {
    let names: Names = spawned
        .iter()
        .map(|entity| (entity.id, entity.name.as_str()))
        .collect();
    let mut groups = Groups::new(parts.units.len());
    let named = note_references(parts, spawned, &names, &mut groups);
    if parts.references.is_empty() {
        return;
    }
    let always: HashSet<usize> = named
        .into_iter()
        .map(|unit| groups.first_of(unit))
        .collect();
    for (first, mut unit, joined) in joined_units(std::mem::take(&mut parts.units), &mut groups) {
        let cell = if joined {
            cell_of(unit.bounds, &parts.grid)
        } else {
            Ok(unit.cell)
        };
        let why = match cell {
            _ if always.contains(&first) => WhyAlwaysLoaded::NamedByAlwaysLoaded,
            Err(_) => WhyAlwaysLoaded::JoinedTooLarge,
            Ok(cell) => {
                unit.cell = cell;
                parts.units.push(unit);
                continue;
            }
        };
        // The unit is always loaded, whole: each of its entities.
        let entities = unit.entities.iter().map(|id| AlwaysLoadedEntity {
            entity: *id,
            name: names.get(id).copied().unwrap_or_default().to_owned(),
            bounds: boxes.with_everything_under(*id).unwrap_or(unit.bounds),
            why,
        });
        parts.always_loaded.extend(entities);
    }
}

/// The names of the entities that are spawned, by their ids.
type Names<'a> = HashMap<Uuid, &'a str>;

/// Writes each reference that goes out of the unit of its entity into the report of the
/// parts, and joins the groups of the two units. Returns the units that an entity names
/// that is always loaded.
fn note_references(
    parts: &mut WorldParts,
    spawned: &[&EntityData],
    names: &Names,
    groups: &mut Groups,
) -> Vec<usize> {
    let places = parts.units.iter().enumerate();
    let unit_of: HashMap<Uuid, usize> = places
        .flat_map(|(place, unit)| unit.entities.iter().map(move |id| (*id, place)))
        .collect();
    let mut named_by_always_loaded = Vec::new();
    for entity in spawned {
        for (component, named) in named_by(entity) {
            // An id of no entity names nothing, and a reference to an entity that is
            // always loaded joins nothing.
            let Some(to) = unit_of.get(&named).copied() else {
                continue;
            };
            let effect = match unit_of.get(&entity.id).copied() {
                Some(from) if from == to => continue,
                Some(from) => {
                    groups.join(from, to);
                    ReferenceEffect::JoinedUnits
                }
                None => {
                    named_by_always_loaded.push(to);
                    ReferenceEffect::MadeAlwaysLoaded
                }
            };
            parts.references.push(UnitReference {
                entity_id: entity.id,
                entity: entity.name.clone(),
                component: component.to_owned(),
                named_id: named,
                named: names.get(&named).copied().unwrap_or_default().to_owned(),
                effect,
            });
        }
    }
    named_by_always_loaded
}

/// The ids that the components of an entity have as a text of their data, each with the
/// name of its component. Such a text names an entity when an entity that is spawned from
/// the scene has the id (REQ-SCENE-022). Each id is given once for a component, in the
/// order of the names of the components and of their data.
fn named_by(entity: &EntityData) -> Vec<(&str, Uuid)> {
    let mut found = Vec::new();
    for (component, data) in &entity.components {
        for text in texts(data.as_json()) {
            let Ok(id) = Uuid::try_parse(text) else {
                continue;
            };
            let named = (component.as_str(), id);
            if !found.contains(&named) {
                found.push(named);
            }
        }
    }
    found
}

/// The units after the joining, in the order of the scene: each with its place before the
/// joining and with whether it is more than one unit. A joined unit has the root and the
/// name of its first unit, the entities of all of them and a box around all of them, and
/// still the cell of the first.
fn joined_units(units: Vec<Unit>, groups: &mut Groups) -> Vec<(usize, Unit, bool)> {
    let mut joined: Vec<Option<(usize, Unit, bool)>> = units.iter().map(|_| None).collect();
    for (place, unit) in units.into_iter().enumerate() {
        let first = groups.first_of(place);
        match &mut joined[first] {
            Some((_, whole, more)) => {
                whole.entities.extend(unit.entities);
                whole.bounds = whole.bounds.joined(unit.bounds);
                *more = true;
            }
            none => *none = Some((first, unit, false)),
        }
    }
    joined.into_iter().flatten().collect()
}
