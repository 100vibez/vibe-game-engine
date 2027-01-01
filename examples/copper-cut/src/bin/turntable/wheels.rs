//! The wheels and brakes of a car on the turntable: those of the kits, or others with the same
//! names from a folder of their own.

use std::path::{Path, PathBuf};

use copper_cut::scenery::{FromKit, Kits};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;

use crate::solid::Solid;
use crate::stage::read;

/// The whole path of a folder of wheels: the engine starts other names at the kits.
pub fn folder(folder: &Path) -> Result<PathBuf, String> {
    let whole = folder.canonicalize();
    let whole = whole.map_err(|error| format!("{}: {error}", folder.display()))?;
    let part = whole.join("spinFL.glb");
    let is_there = part.is_file().then_some(whole);
    is_there.ok_or_else(|| format!("{} is missing", part.display()))
}

/// Gives the wheels and brakes of a car the models of the same names in a folder.
pub fn change(world: &mut World, car: Entity, wheels: &Path) {
    for (entity, file, _) in gear_of(world, car) {
        let other = Path::new(&file).file_name().map(|name| wheels.join(name));
        let Some(other) = other.filter(|other| other.is_file()) else {
            continue;
        };
        if let Some(mut mesh) = world.get_mut::<Mesh>(entity) {
            *mesh = Mesh::asset(other.to_string_lossy());
        }
    }
}

/// Adds the wheels and brakes of a car to its surfaces.
pub fn add(world: &mut World, kits: &Kits, car: Entity, solid: &mut Solid) -> Result<(), String> {
    for (_, file, place) in gear_of(world, car) {
        solid.add(&read(&kits.folder().join(file))?, place);
    }
    Ok(())
}

/// The wheels and brakes of a car: the file of each, and its place from the car.
fn gear_of(world: &mut World, car: Entity) -> Vec<(Entity, String, Mat4)> {
    let mut gear = world.query::<(Entity, &FromKit, &Mesh)>();
    let gear = gear.iter(world).filter(|(_, from, _)| from.0 == "gear");
    let gear: Vec<(Entity, String)> = gear
        .filter_map(|(entity, _, mesh)| match &mesh.source {
            MeshSource::Asset(file) => Some((entity, file.clone())),
            _ => None,
        })
        .collect();
    let placed = gear.into_iter().filter_map(|(entity, file)| {
        let (mut place, mut at) = (Mat4::IDENTITY, entity);
        while let Some(parent) = world.get::<Parent>(at).map(|parent| parent.0) {
            let own = world.get::<Transform>(at).copied().unwrap_or_default();
            place = own.to_matrix() * place;
            at = parent;
        }
        (at == car).then_some((entity, file, place))
    });
    placed.collect()
}
