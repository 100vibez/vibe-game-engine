//! The buffers of a GLTF file.

use std::path::Path;

use super::materials::parse_data_uri;
use crate::model::ModelError;
use crate::AssetReader;

/// Returns the data of every buffer of a file, in the order of the file.
///
/// `blob` is the binary part of a GLB file. Buffers in separate files are looked up in
/// `folder` and read through `reader`.
pub(super) fn read(
    document: &gltf::Document,
    mut blob: Option<Vec<u8>>,
    folder: Option<&Path>,
    reader: &AssetReader,
) -> Result<Vec<gltf::buffer::Data>, ModelError> {
    let mut buffers = Vec::new();
    for buffer in document.buffers() {
        let mut data = match buffer.source() {
            gltf::buffer::Source::Bin => blob.take().ok_or_else(|| {
                ModelError::MissingData("The binary part of the file is missing".to_string())
            })?,
            gltf::buffer::Source::Uri(uri) => from_uri(uri, folder, reader)?,
        };
        if data.len() < buffer.length() {
            return Err(ModelError::ParseError(format!(
                "Buffer {} has {} bytes, and the file says {}",
                buffer.index(),
                data.len(),
                buffer.length()
            )));
        }
        // The accessors read whole words.
        data.resize(data.len().next_multiple_of(4), 0);
        buffers.push(gltf::buffer::Data(data));
    }
    Ok(buffers)
}

fn from_uri(uri: &str, folder: Option<&Path>, reader: &AssetReader) -> Result<Vec<u8>, ModelError> {
    if let Some(data_uri) = uri.strip_prefix("data:") {
        let data = parse_data_uri(data_uri).map(|(_, data)| data);
        return data.ok_or_else(|| ModelError::ParseError("A data URI is broken".to_string()));
    }
    let name = urlencoding::decode(uri).unwrap_or_else(|_| uri.into());
    let name = name
        .strip_prefix("file://")
        .or_else(|| name.strip_prefix("file:"))
        .unwrap_or(&name);
    let file = folder.map_or_else(|| Path::new(name).to_path_buf(), |folder| folder.join(name));
    Ok(reader.read(file)?)
}
