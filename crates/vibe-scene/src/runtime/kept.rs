//! What the build step keeps between two builds, and when a scene is built again
//! (REQ-SCENE-030).
//!
//! For each scene the folder has two files: the bytes of the runtime scene, and a record of
//! what the scene was made from. A scene is kept when everything in the record is the same
//! now. The record names every text that the build read, so when none of them changed, the
//! build would read the same texts again and ask the registry for the same names: the
//! record is then the whole of what the scene is made from.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::build::{build_noting, BuiltScene, KeptAsText, Noted};
use super::{RuntimeScene, ENCODING, ENCODING_VERSION, RUNTIME_SCENE_VERSION};
use crate::{ComponentRegistry, SceneDocument, SceneError, SceneSources, SpawnWarning};

/// The version of the build step. It is raised when the build step gives another runtime
/// scene for the same text scene, sources and component types. Every scene that an older
/// build step kept is then built again.
pub const SCENE_BUILD_VERSION: u32 = 1;

/// The namespace of the hashes of content.
const CONTENT: Uuid = Uuid::from_u128(0x7669_6265_2d6b_6570_742d_7363_656e_6573);

fn hash(bytes: &[u8]) -> Uuid {
    Uuid::new_v5(&CONTENT, bytes)
}

/// The hash of the content of a text scene: of the document, so a text that is written in
/// another way and is the same scene has the same hash.
fn hash_of(scene: &SceneDocument) -> Result<Uuid, SceneError> {
    Ok(hash(&serde_json::to_vec(scene)?))
}

/// What a registry has under a component name, as far as the build step sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TypeOfBuild {
    /// Whether the name is a setting of the scene.
    pub setting: bool,
    /// Whether a component type is registered under the name.
    pub registered: bool,
    /// Whether the type has a binary encoding.
    pub binary: bool,
    /// The names of the fields of the type, in their order, when the type gives them.
    pub fields: Option<Vec<String>>,
}

/// What a runtime scene was made from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct MadeFrom {
    build_version: u32,
    form_version: u32,
    encoding: String,
    encoding_version: u32,
    /// The text scene and every source that was read, by path: the hash of its content.
    texts: BTreeMap<String, Uuid>,
    /// Every component name of the scene with its instances put in: what the registry had
    /// under it.
    types: BTreeMap<String, TypeOfBuild>,
}

impl MadeFrom {
    fn is_of_this_build_step(&self) -> bool {
        let versions = (self.build_version, self.form_version);
        let encoding = (self.encoding.as_str(), self.encoding_version);
        versions == (SCENE_BUILD_VERSION, RUNTIME_SCENE_VERSION)
            && encoding == (ENCODING, ENCODING_VERSION)
    }
}

/// What the folder has for one scene, beside the bytes of its runtime scene.
#[derive(Serialize, Deserialize)]
struct Record {
    /// The name of the scene.
    name: String,
    made_from: MadeFrom,
    warnings: Vec<SpawnWarning>,
    kept_as_text: Vec<KeptAsText>,
    /// The hash of the bytes of the runtime scene.
    bytes: Uuid,
}

/// A runtime scene that [`KeptScenes`] gave.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneOfBuild {
    /// The runtime scene, with the warnings and the components that are carried as text.
    /// For a scene that was kept, they are those of the build that made it.
    pub scene: BuiltScene,
    /// The bytes of the runtime scene.
    pub bytes: Vec<u8>,
    /// Whether the scene was built now. `false` for a scene that was kept.
    pub built_now: bool,
}

/// The folder where the build step keeps the runtime scenes that it built, each with a
/// record of what it was made from (REQ-SCENE-030).
///
/// A scene is built again when the content of its text or of a source that it uses
/// changed, when the registry has something else under a component name that the scene
/// uses, or when the build step, the runtime form or the encoding has another version.
/// Otherwise the kept bytes are given, and they are the bytes that a build would give.
///
/// One value is for one build: it reads each text once. The folder can be deleted; the
/// next build then builds every scene. A file of the folder that is damaged or missing
/// makes its scene be built again.
pub struct KeptScenes {
    folder: PathBuf,
    /// The hash of the content of each text that this build read, by path.
    texts: HashMap<String, Uuid>,
}

impl KeptScenes {
    /// What the build step keeps in the given folder. The folder is made when the first
    /// scene is built.
    pub fn in_folder(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            texts: HashMap::new(),
        }
    }

    /// Gives the runtime scene of the text scene that `sources` has under `name`: the kept
    /// one when nothing that it was made from changed, and a new build otherwise.
    ///
    /// # Errors
    ///
    /// Those of [`KeptScenes::build_again`], when the scene is built.
    pub fn build(
        &mut self,
        name: &str,
        sources: &SceneSources,
        registry: &ComponentRegistry,
    ) -> Result<SceneOfBuild, SceneError> {
        match self.kept(name, sources, registry) {
            Some(kept) => Ok(kept),
            None => self.build_again(name, sources, registry),
        }
    }

    /// Builds the runtime scene of a name, also when the folder has it, and keeps it.
    ///
    /// # Errors
    ///
    /// A scene that cannot be read, the errors of [`RuntimeScene::build`], and a folder
    /// that cannot be written.
    pub fn build_again(
        &mut self,
        name: &str,
        sources: &SceneSources,
        registry: &ComponentRegistry,
    ) -> Result<SceneOfBuild, SceneError> {
        let document = sources.read(name)?;
        let (scene, noted) = build_noting(&document, sources, registry)?;
        let bytes = scene.scene.to_bytes()?;
        let record = Record {
            name: name.to_owned(),
            made_from: self.made_from(name, &document, noted, registry)?,
            warnings: scene.warnings.clone(),
            kept_as_text: scene.kept_as_text.clone(),
            bytes: hash(&bytes),
        };
        let (record_file, bytes_file) = self.files_of(name);
        std::fs::create_dir_all(&self.folder)?;
        std::fs::write(bytes_file, &bytes)?;
        std::fs::write(record_file, serde_json::to_vec_pretty(&record)?)?;
        Ok(SceneOfBuild {
            scene,
            bytes,
            built_now: true,
        })
    }

    /// What a scene that was built now was made from. The texts are the ones that the
    /// build read.
    fn made_from(
        &mut self,
        name: &str,
        document: &SceneDocument,
        noted: Noted,
        registry: &ComponentRegistry,
    ) -> Result<MadeFrom, SceneError> {
        let mut texts = BTreeMap::from([(name.to_owned(), hash_of(document)?)]);
        for (path, source) in &noted.sources {
            texts.insert(path.clone(), hash_of(source)?);
        }
        let read = texts.iter().map(|(path, hash)| (path.clone(), *hash));
        self.texts.extend(read);
        let types = noted.components.into_iter();
        let types = types.map(|name| {
            let has = registry.type_of_build(&name);
            (name, has)
        });
        Ok(MadeFrom {
            build_version: SCENE_BUILD_VERSION,
            form_version: RUNTIME_SCENE_VERSION,
            encoding: ENCODING.to_owned(),
            encoding_version: ENCODING_VERSION,
            texts,
            types: types.collect(),
        })
    }

    /// The scene that the folder has for a name, when nothing that it was made from
    /// changed. `None` also when a file of the folder is missing or cannot be used.
    fn kept(
        &mut self,
        name: &str,
        sources: &SceneSources,
        registry: &ComponentRegistry,
    ) -> Option<SceneOfBuild> {
        let (record_file, bytes_file) = self.files_of(name);
        let record = std::fs::read(record_file).ok()?;
        let record: Record = serde_json::from_slice(&record).ok()?;
        let made_from = &record.made_from;
        if record.name != name || !made_from.is_of_this_build_step() {
            return None;
        }
        let mut types = made_from.types.iter();
        if !types.all(|(name, then)| registry.type_of_build(name) == *then) {
            return None;
        }
        for (path, then) in &made_from.texts {
            if self.text(path, sources)? != *then {
                return None;
            }
        }
        let bytes = std::fs::read(bytes_file).ok()?;
        if hash(&bytes) != record.bytes {
            return None;
        }
        let scene = BuiltScene {
            scene: RuntimeScene::from_bytes(&bytes).ok()?,
            warnings: record.warnings,
            kept_as_text: record.kept_as_text,
        };
        Some(SceneOfBuild {
            scene,
            bytes,
            built_now: false,
        })
    }

    /// The hash of the content of the text under a path, read once in a build. `None` for
    /// a text that cannot be read: the build then says why.
    fn text(&mut self, path: &str, sources: &SceneSources) -> Option<Uuid> {
        if let Some(known) = self.texts.get(path) {
            return Some(*known);
        }
        let hash = hash_of(&sources.read(path).ok()?).ok()?;
        self.texts.insert(path.to_owned(), hash);
        Some(hash)
    }

    /// The file of the record and the file of the bytes of a scene.
    fn files_of(&self, name: &str) -> (PathBuf, PathBuf) {
        let key = hash(name.as_bytes()).simple().to_string();
        let file = |ending: &str| self.folder.join(format!("{key}.{ending}"));
        (file("json"), file("bin"))
    }
}
