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
    whole.map_err(|error| format!("{}: {error}", folder.display()))
}

/// The files of the same names in another folder.
///
/// # Errors
///
/// When one is missing: a car on the wheels of two folders would be taken for a whole set.
fn in_folder(files: &[String], folder: &Path) -> Result<Vec<PathBuf>, String> {
    let other = |file: &String| {
        let name = Path::new(file).file_name().unwrap_or_default();
        let other = folder.join(name);
        let is_there = other.is_file();
        is_there
            .then_some(other)
            .ok_or_else(|| format!("{} is missing", folder.join(name).display()))
    };
    files.iter().map(other).collect()
}

/// Gives the wheels and brakes of a car the models of the same names in a folder.
///
/// # Errors
///
/// When the folder does not have every one of them.
pub fn change(world: &mut World, car: Entity, wheels: &Path) -> Result<(), String> {
    let gear = gear_of(world, car);
    let files: Vec<String> = gear.iter().map(|(_, file, _)| file.clone()).collect();
    for ((entity, ..), other) in gear.iter().zip(in_folder(&files, wheels)?) {
        if let Some(mut mesh) = world.get_mut::<Mesh>(*entity) {
            *mesh = Mesh::asset(other.to_string_lossy());
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_without_one_of_the_wheels_is_refused_by_the_name_of_the_file() {
        let folder = std::env::temp_dir().join(format!("copper-wheels-{}", std::process::id()));
        let names = ["spinFL.glb", "carrierFL.glb", "spinRR.glb"];
        let files = names.map(|name| format!("gear-3/high/{name}"));
        std::fs::create_dir_all(&folder).expect("the folder is made");
        for name in &names[..2] {
            std::fs::write(folder.join(name), "").expect("the file is written");
        }
        let short = in_folder(&files, &folder);
        std::fs::write(folder.join(names[2]), "").expect("the file is written");
        let whole = in_folder(&files, &folder);
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
        assert!(short.is_err_and(|error| error.contains("spinRR.glb is missing")));
        assert_eq!(whole, Ok(names.map(|name| folder.join(name)).to_vec()));
    }
}
