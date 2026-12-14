//! Units of a world that a reference joins (REQ-SCENE-040): a component of an entity of
//! one unit names an entity of another.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use super::{cell_of, layers, AlwaysLoadedEntity, Unit, WhyAlwaysLoaded, WorldParts};
use crate::entity_ref::texts;
use crate::groups::Groups;
use crate::{EntityBoxes, EntityData, LayerReference, SceneError};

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
///
/// # Errors
///
/// [`SceneError::ReferenceOutOfLayer`] for a reference between an entity of a layer and
/// an entity of a unit that is not of that layer, and [`SceneError::LayerWithoutPlace`]
/// for a joined unit of a layer that no longer fits the grid.
pub(super) fn join(
    parts: &mut WorldParts,
    spawned: &[&EntityData],
    boxes: &EntityBoxes,
) -> Result<(), SceneError> {
    let names: Names = spawned
        .iter()
        .map(|entity| (entity.id, entity.name.as_str()))
        .collect();
    let mut groups = Groups::new(parts.units.len());
    let named = note_references(parts, spawned, &names, &mut groups)?;
    if parts.references.is_empty() {
        return Ok(());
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
        let why = match (cell, &unit.layer) {
            (_, None) if always.contains(&first) => WhyAlwaysLoaded::NamedByAlwaysLoaded,
            (Err(_), None) => WhyAlwaysLoaded::JoinedTooLarge,
            (Err(_), Some(layer)) => {
                let why = WhyAlwaysLoaded::JoinedTooLarge;
                return Err(layers::without_place(unit.root, &unit.name, layer, why));
            }
            (Ok(cell), _) => {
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
    Ok(())
}

/// The names of the entities that are spawned, by their ids.
type Names<'a> = HashMap<Uuid, &'a str>;

/// Writes each reference that goes out of the unit of its entity into the report of the
/// parts, and joins the groups of the two units. Returns the units that an entity names
/// that is always loaded. Stops at a reference between two units of which one is of a
/// layer that the other is not of, and at one from an entity that is always loaded to a
/// unit of a layer.
fn note_references(
    parts: &mut WorldParts,
    spawned: &[&EntityData],
    names: &Names,
    groups: &mut Groups,
) -> Result<Vec<usize>, SceneError> {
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
            let from = unit_of.get(&entity.id).copied();
            let layer_of = |unit: usize| parts.units[unit].layer.as_deref();
            let layers = (from.and_then(layer_of), layer_of(to));
            if layers.0 != layers.1 {
                let named = (named, names.get(&named).copied().unwrap_or_default());
                return Err(out_of_layer(entity, component, named, layers));
            }
            let effect = match from {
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
    Ok(named_by_always_loaded)
}

/// The error for a reference between an entity of a layer and an entity of a unit that is
/// not of that layer. `named` is the entity that is named, with its name, and `layers`
/// are the layer of the entity with the component and that of the entity that is named.
fn out_of_layer(
    entity: &EntityData,
    component: &str,
    named: (Uuid, &str),
    layers: (Option<&str>, Option<&str>),
) -> SceneError {
    SceneError::ReferenceOutOfLayer(Box::new(LayerReference {
        entity: entity.id,
        name: entity.name.clone(),
        component: component.to_owned(),
        layer: layers.0.map(str::to_owned),
        named: named.0,
        named_name: named.1.to_owned(),
        named_layer: layers.1.map(str::to_owned),
    }))
}

/// Each entity of `spawned` with each entity of `spawned` that a component of it names, in
/// the order of the entities and of what each names. A pair is there once, and no entity
/// is there with itself. The two entities of a pair are put into a running world together
/// ([`RuntimeScene::together`](crate::RuntimeScene::together)).
pub(crate) fn pairs_named(spawned: &[&EntityData]) -> Vec<(Uuid, Uuid)> {
    let ids: HashSet<Uuid> = spawned.iter().map(|entity| entity.id).collect();
    let mut pairs = Vec::new();
    for entity in spawned {
        // The pairs of this entity start here: two of its components can name one entity.
        let own = pairs.len();
        for (_, named) in named_by(entity) {
            let pair = (entity.id, named);
            let is_other = ids.contains(&named) && named != entity.id;
            if is_other && !pairs[own..].contains(&pair) {
                pairs.push(pair);
            }
        }
    }
    pairs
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
