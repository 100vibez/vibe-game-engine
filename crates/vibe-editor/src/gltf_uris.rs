//! The files that a glTF file names beside itself: its buffers (the `.bin`) and its images.
//! The Assets pane hides the buffers, and Import copies both with the model.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// The largest `.gltf` file that is read. A `.gltf` is JSON and small unless it holds its
/// buffers inline, and then it names no file.
const MAX_GLTF_BYTES: u64 = 16 * 1024 * 1024;

/// The files that the `buffers` of the glTF file at `path` name by a relative URI.
pub(crate) fn buffers(path: &Path) -> Vec<PathBuf> {
    named_files(path, &["buffers"])
}

/// The files that the `buffers` and `images` of the glTF file at `path` name by a relative
/// URI: everything the model needs beside it.
pub(crate) fn companions(path: &Path) -> Vec<PathBuf> {
    named_files(path, &["buffers", "images"])
}

/// The files that the objects of the arrays `arrays` of the glTF JSON at `path` name by their
/// `uri`, inside the folder of the file. None when the file cannot be read or is no JSON.
fn named_files(path: &Path, arrays: &[&str]) -> Vec<PathBuf> {
    let too_large = fs::metadata(path).map_or(true, |meta| meta.len() > MAX_GLTF_BYTES);
    if too_large {
        return Vec::new();
    }
    let Some(json) = fs::read(path)
        .ok()
        .and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok())
    else {
        return Vec::new();
    };
    let Some(folder) = path.parent() else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = arrays
        .iter()
        .filter_map(|array| json.get(*array).and_then(serde_json::Value::as_array))
        .flatten()
        .filter_map(|object| object.get("uri")?.as_str())
        .filter_map(|uri| relative_file(folder, uri))
        .collect();
    files.dedup();
    files
}

/// The file that `uri`, relative to `folder`, names: none for a `data:` URI, an absolute URI
/// or one that leaves the folder.
fn relative_file(folder: &Path, uri: &str) -> Option<PathBuf> {
    if uri.starts_with("data:") || uri.contains("://") || uri.starts_with('/') {
        return None;
    }
    let decoded = percent_decode(uri);
    let relative = Path::new(&decoded);
    let leaves = relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)));
    (!leaves).then(|| folder.join(relative))
}

/// `uri` with its `%XX` escapes decoded, as glTF URIs may have them (RFC 3986). An escape that
/// does not decode to UTF-8 is kept as written.
pub(crate) fn percent_decode(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| uri.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_130_uris_are_decoded_and_kept_inside_the_folder() {
        let folder = Path::new("/models");
        let file = |uri| relative_file(folder, uri);
        assert_eq!(file("crate%20big.bin"), Some(folder.join("crate big.bin")));
        assert_eq!(file("textures/a.jpg"), Some(folder.join("textures/a.jpg")));
        assert_eq!(file("../other.bin"), None);
        assert_eq!(file("/abs.bin"), None);
        assert_eq!(file("data:application/octet-stream;base64,AA=="), None);
        assert_eq!(file("https://example.com/a.bin"), None);
    }

    #[test]
    fn req_editor_130_buffers_and_images_are_read_from_the_json() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let gltf = dir.path().join("crate.gltf");
        let json = r#"{"buffers":[{"uri":"crate.bin"},{"uri":"data:,"}],
            "images":[{"uri":"textures/crate_diff.jpg"},{"bufferView":0}]}"#;
        fs::write(&gltf, json).expect("gltf");
        assert_eq!(buffers(&gltf), [dir.path().join("crate.bin")]);
        assert_eq!(
            companions(&gltf),
            [
                dir.path().join("crate.bin"),
                dir.path().join("textures/crate_diff.jpg")
            ]
        );
        fs::write(&gltf, b"not json").expect("gltf");
        assert!(companions(&gltf).is_empty());
    }
}
