//! The document and files that determine one saved picture.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use image::RgbaImage;
use vibe_assets::{vmeta_path_for, AssetReader, AssetRoot};
use vibe_renderer::Camera;
use vibe_scene::{SceneDocument, SceneSources};

use super::SIDE;

pub(super) enum Lookup {
    Hit(RgbaImage),
    Miss(Saved),
}

pub(super) struct Saved {
    pub(super) scene: SceneDocument,
    cache: PathBuf,
    assets: vibe_engine::SceneAssets,
    key: u64,
}

/// Expand instances and apply overrides before inspecting cameras or named files.
/// Give the renderer the very same flattened document, including parent transforms.
pub(super) fn lookup(root: &AssetRoot, path: &Path, cache: &Path) -> Result<Lookup, String> {
    let folder = root.clone();
    let sources = SceneSources::new(move |name| SceneDocument::load(folder.file_of(name)));
    let scene = SceneDocument::load(path)
        .and_then(|doc| doc.without_instances(&sources))
        .map_err(|error| error.to_string())?;
    scene.validate().map_err(|error| error.to_string())?;
    let active = scene.spawned_entities().iter().any(|entity| {
        entity
            .get_component("Camera")
            .and_then(|data| data.to_value::<Camera>().ok())
            .is_some_and(|camera| camera.is_active)
    });
    if !active {
        return Err("The saved scene has no active camera".into());
    }
    let snapshot = scene.clone();
    let sources = SceneSources::new(move |_| Ok(snapshot.clone()));
    let assets = vibe_engine::assets_of_scenes(
        &[path.to_string_lossy()],
        &sources,
        root,
        &AssetReader::default(),
    )
    .map_err(|error| error.to_string())?;
    let key = fingerprint(root, &scene, &assets)?;
    let cache = cache.join(format!("scene-v1-{key:016x}.png"));
    if let Ok(image) = image::open(&cache) {
        if image.width() == SIDE && image.height() == SIDE {
            return Ok(Lookup::Hit(image.into_rgba8()));
        }
    }
    Ok(Lookup::Miss(Saved {
        scene,
        cache,
        assets,
        key,
    }))
}

/// The flattened document includes the contents of nested scenes. Hash files by
/// bytes so replacing a texture with one of equal size and time still invalidates it.
fn fingerprint(
    root: &AssetRoot,
    scene: &SceneDocument,
    assets: &vibe_engine::SceneAssets,
) -> Result<u64, String> {
    let mut hash = DefaultHasher::new();
    root.folder().hash(&mut hash);
    scene
        .to_json_compact()
        .map_err(|err| err.to_string())?
        .hash(&mut hash);
    for name in assets.names() {
        name.hash(&mut hash);
        let path = root.file_of(name);
        fs::read(&path)
            .map_err(|err| format!("{name}: {err}"))?
            .hash(&mut hash);
        match fs::read(vmeta_path_for(&path)) {
            Ok(bytes) => Some(bytes).hash(&mut hash),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                None::<Vec<u8>>.hash(&mut hash);
            }
            Err(error) => return Err(format!("{name}.vmeta: {error}")),
        }
    }
    Ok(hash.finish())
}

impl Saved {
    /// A draw may have waited in the queue while files changed. Never store that
    /// result under the old key. A read-only cache still allows an in-memory image.
    pub(super) fn store(&self, root: &AssetRoot, image: &RgbaImage) -> Result<(), String> {
        if fingerprint(root, &self.scene, &self.assets)? != self.key {
            return Err("Scene assets changed during rendering. Refresh to retry.".into());
        }
        if let Some(dir) = self.cache.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let temp = self
            .cache
            .with_extension(format!("{}.png", uuid::Uuid::new_v4()));
        if image.save(&temp).is_err() || fs::rename(&temp, &self.cache).is_err() {
            let _ = fs::remove_file(temp);
        }
        Ok(())
    }
}
