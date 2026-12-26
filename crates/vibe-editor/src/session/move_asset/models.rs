//! The links of glTF models to their buffers and pictures, which are paths from the folder of
//! the model. They stay true when a model or a picture moves (REQ-EDITOR-276, criterion 2).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::users::{PathUser, UserPlace};
use crate::asset_names::with_texts;
use crate::gltf_uris::percent_decode;

/// The largest text of a model that is read: one that is larger has its data inside.
const MAX_TEXT_BYTES: u64 = 64 * 1024 * 1024;

/// A model and the files that it names.
pub(super) struct Model {
    pub(super) file: PathBuf,
    /// The JSON of the model.
    text: String,
    /// Whether the JSON is inside a `.glb`, where it is not changed.
    is_binary: bool,
    links: Vec<Link>,
}

/// A link of a model to a file that exists.
struct Link {
    /// Where it is in the JSON.
    place: Vec<String>,
    uri: String,
    file: PathBuf,
}

/// Whether a file is a glTF model.
pub(super) fn is_model(file: &Path) -> bool {
    let ending = file.extension().and_then(|ending| ending.to_str());
    ending.is_some_and(|ending| ["gltf", "glb"].contains(&ending.to_lowercase().as_str()))
}

impl Model {
    /// Reads a model.
    ///
    /// # Errors
    ///
    /// When its links cannot be known.
    pub(super) fn read(file: &Path) -> Result<Self, String> {
        let is_binary = (file.extension()).is_some_and(|ending| ending.eq_ignore_ascii_case("glb"));
        let text = if is_binary {
            text_in_glb(file)
        } else {
            text_of(file)
        };
        let text = text.map_err(|error| error.to_string())?;
        let json: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let folder = file.parent().unwrap_or(file);
        let links = ["buffers", "images"].into_iter().flat_map(|list| {
            let items = json.get(list).and_then(Value::as_array);
            let items = items.into_iter().flatten().enumerate();
            items.filter_map(move |(index, item)| {
                let uri = item.get("uri")?.as_str()?.to_owned();
                let file = file_of(folder, &uri).filter(|file| file.is_file())?;
                let place = vec![list.to_owned(), index.to_string(), "uri".to_owned()];
                Some(Link { place, uri, file })
            })
        });
        Ok(Self {
            file: file.to_owned(),
            links: links.collect(),
            text,
            is_binary,
        })
    }

    /// The files that the model names, once each.
    pub(super) fn files(&self) -> Vec<&Path> {
        let mut files: Vec<_> = self.links.iter().map(|link| link.file.as_path()).collect();
        files.sort_unstable();
        files.dedup();
        files
    }

    /// The text of the model once it is in `folder` and the files are where `place_of` says.
    /// `None` when its links stay as they are.
    ///
    /// # Errors
    ///
    /// When a link has to change that cannot.
    pub(super) fn text_in(
        &self,
        folder: &Path,
        place_of: &dyn Fn(&Path) -> PathBuf,
    ) -> Result<Option<String>, String> {
        let mut changes = BTreeMap::new();
        let mut first = None;
        for link in &self.links {
            let file = place_of(&link.file);
            if file_of(folder, &link.uri).is_some_and(|now| now == file) {
                continue;
            }
            let change = (link.uri.clone(), uri_from(folder, &file));
            changes.insert(link.place.clone(), change);
            first = first.or(link.file.file_name());
        }
        if changes.is_empty() {
            return Ok(None);
        }
        let name = self.file.file_name().unwrap_or_default().to_string_lossy();
        if self.is_binary {
            return Err(format!(
                "{name} names {}, and a link inside a .glb cannot be changed",
                first.unwrap_or_default().to_string_lossy()
            ));
        }
        let text = with_texts(&self.text, &changes);
        text.map(Some)
            .ok_or_else(|| format!("The links of {name} cannot be changed"))
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }
}

/// The models under `folders`, and those that cannot be read and may name `asset`. Hidden
/// folders are left out.
pub(super) fn models_in(folders: &[PathBuf], asset: &Path) -> (Vec<Model>, Vec<PathUser>) {
    let mut models = Vec::new();
    let mut unreadable = Vec::new();
    super::users::each_file(folders, &mut |file| {
        if !is_model(file) {
            return;
        }
        match Model::read(file) {
            Ok(model) => models.push(model),
            Err(reason) => unreadable.push(PathUser {
                file: file.to_owned(),
                named: asset.to_owned(),
                place: UserPlace::Unreadable(reason),
            }),
        }
    });
    (models, unreadable)
}

fn text_of(file: &Path) -> std::io::Result<String> {
    if fs::metadata(file)?.len() > MAX_TEXT_BYTES {
        return Err(std::io::Error::other(
            "the file is too large to look for links",
        ));
    }
    fs::read_to_string(file)
}

/// The JSON of a `.glb`, which is its first part: a header of 12 bytes, the size of the part,
/// its kind and its text.
fn text_in_glb(file: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = fs::File::open(file)?;
    let mut head = [0; 20];
    let cut = |_| std::io::Error::other("the file ends too early for a .glb");
    file.read_exact(&mut head).map_err(cut)?;
    let size = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
    if !head.starts_with(b"glTF") || &head[16..] != b"JSON" || u64::from(size) > MAX_TEXT_BYTES {
        return Err(std::io::Error::other("the file is no .glb of glTF 2.0"));
    }
    let mut text = String::new();
    file.take(u64::from(size)).read_to_string(&mut text)?;
    Ok(text)
}

/// The file that `uri` names from `folder`. `None` for data in the URI and for a file that is
/// named from the root of a disk or a server, which stays true wherever the model is.
fn file_of(folder: &Path, uri: &str) -> Option<PathBuf> {
    if uri.starts_with("data:") || uri.starts_with("file:") || uri.contains("://") {
        return None;
    }
    let decoded = percent_decode(uri);
    let path = Path::new(&decoded);
    if path.is_absolute() {
        return None;
    }
    let mut file = folder.to_owned();
    for part in path.components() {
        match part {
            Component::Normal(name) => file.push(name),
            Component::ParentDir => {
                file.pop();
            }
            _ => {}
        }
    }
    Some(file)
}

/// The URI that names `file` from `folder`.
fn uri_from(folder: &Path, file: &Path) -> String {
    let (from, to): (Vec<_>, Vec<_>) = (folder.iter().collect(), file.iter().collect());
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut uri = "../".repeat(from.len() - same);
    let names: Vec<_> = to[same..]
        .iter()
        .map(|name| percent_encode(&name.to_string_lossy()))
        .collect();
    uri.push_str(&names.join("/"));
    uri
}

/// `name` with every byte that a URI cannot have as `%XX`.
fn percent_encode(name: &str) -> String {
    let encode = |byte: u8| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    };
    name.bytes().map(encode).collect()
}
