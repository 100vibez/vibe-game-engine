//! Where the names of a world find the assets of identities (REQ-ASSET-014, ADR-0189).
//!
//! The [`AssetRoot`] of the world has the table of the identities. The table of names and the
//! sources of the instances of scenes find an identity by it.

use std::path::{Path, PathBuf};

use vibe_assets::{AssetIdentities, AssetNames, AssetPath, AssetRoot, IdentityName};
use vibe_core::ecs::{OptionalRes, ResMut, World};
use vibe_scene::{SceneDocument, SceneSources};

/// The table of names of the world. A world without one gets one. It finds the assets of
/// identities as the root of the world does.
pub(crate) fn take_names(world: &mut World) -> AssetNames {
    let mut names = world.remove_resource::<AssetNames>().unwrap_or_default();
    if let Some(root) = world.get_resource::<AssetRoot>() {
        names.use_identities_of(root);
    }
    names
}

/// Keeps the table of names with the root, which a game can replace.
pub(crate) fn follow_root(mut names: ResMut<AssetNames>, root: OptionalRes<AssetRoot>) {
    if let Some(root) = root.get().filter(|root| !names.uses_identities_of(root)) {
        root.read_identities();
        names.use_identities_of(root);
    }
}

/// Puts `identities` in place of those that the world knows, and has the names follow them.
pub(crate) fn renew(world: &mut World, identities: AssetIdentities) -> Vec<String> {
    if let Some(root) = world.get_resource::<AssetRoot>() {
        root.renew_identities(identities);
    }
    follow(world)
}

/// Has the names of the world follow the identities that its root knows now. Returns the paths
/// of the assets that have another path than before, or had none, to be read when they failed.
pub(crate) fn follow(world: &mut World) -> Vec<String> {
    let mut names = take_names(world);
    let moved = names.follow_identities();
    let paths = moved.into_iter().filter_map(|id| names.name_of(id));
    let mut paths: Vec<String> = paths.map(|path| path.as_str().to_owned()).collect();
    paths.sort();
    paths.dedup();
    world.insert_resource(names);
    paths
}

/// Has the identities of the assets read from the start of a game on, and gives its world the
/// sources of instances ([`add_scene_sources`]).
pub(crate) fn start(world: &mut World) {
    if !world.contains_resource::<AssetRoot>() {
        world.insert_resource(AssetRoot::default());
    }
    if let Some(root) = world.get_resource::<AssetRoot>() {
        root.read_identities();
    }
    add_scene_sources(world);
}

/// Sources of instances for a world that has none: scene files, as [`SceneSources::files`]
/// gives them, and for a name with an identity the file that the root of the world has for it.
fn add_scene_sources(world: &mut World) {
    if world.contains_resource::<SceneSources>() {
        return;
    }
    let root = world.get_resource::<AssetRoot>().cloned();
    let root = root.unwrap_or_default();
    world.insert_resource(SceneSources::new(move |name| {
        if IdentityName::parse(name).is_some() {
            return read_scene_of(&root, name);
        }
        SceneDocument::load(name)
    }));
}

/// Where a scene is that a game asks for by `scene`. A path is given as it is. For an identity
/// it is the name of the scene in the pack of scenes of the game, or without a pack its file.
///
/// # Errors
///
/// When the identity gives no scene.
pub(crate) fn place_of_scene(
    world: &World,
    scene: PathBuf,
    from_pack: bool,
) -> Result<PathBuf, vibe_scene::SceneError> {
    let name = match scene.to_str() {
        Some(name) if IdentityName::parse(name).is_some() => name,
        _ => return Ok(scene),
    };
    let none = AssetRoot::default();
    let root = world.get_resource::<AssetRoot>().unwrap_or(&none);
    let path = path_of_scene(root, name)?;
    let folder = if from_pack {
        Path::new("")
    } else {
        root.folder()
    };
    Ok(folder.join(path.as_str()))
}

fn path_of_scene(root: &AssetRoot, name: &str) -> Result<AssetPath, vibe_scene::SceneError> {
    root.path_of(name).map_err(|problem| {
        let error = std::io::Error::new(std::io::ErrorKind::NotFound, problem);
        vibe_scene::SceneError::Io(error)
    })
}

/// Reads the scene that a name gives against a root. An identity that gives no scene is an error
/// that says so.
pub(crate) fn read_scene_of(
    root: &AssetRoot,
    name: &str,
) -> Result<SceneDocument, vibe_scene::SceneError> {
    let path = path_of_scene(root, name)?;
    SceneDocument::load(root.file_of(path.as_str()))
}
