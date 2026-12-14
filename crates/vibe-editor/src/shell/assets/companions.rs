//! Files that belong to another file and are not shown on their own: the buffers of a glTF
//! model (its `.bin`), which the model needs and which mean nothing without it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::kind::extension;

/// The files among `files` that are buffers of a `.gltf` file among them. Buffers in another
/// folder than their model are shown.
pub(super) fn companions(files: &[PathBuf]) -> HashSet<PathBuf> {
    let listed: HashSet<&Path> = files.iter().map(PathBuf::as_path).collect();
    files
        .iter()
        .filter(|file| extension(file).as_deref() == Some("gltf"))
        .flat_map(|gltf| crate::gltf_uris::buffers(gltf))
        .filter(|buffer| listed.contains(buffer.as_path()))
        .collect()
}
