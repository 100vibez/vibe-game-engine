//! The asphalt that the wheels ride on, on the first 420 m: the triangles of its maker.
//!
//! They are the same triangles as the pavement that is drawn, with the formed bed of the
//! gutter and its pools, and they are in the world of the engine already. A file holds 20 m
//! of road. Where the files are not found, the asphalt is swept from the survey, which has
//! neither the bed nor the pools.

use std::path::{Path, PathBuf};

/// The folder of the triangles in the repository.
pub const OWN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/copper-cut-420-contacts"
);

/// The triangles of a ground.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ground {
    /// Its points.
    pub positions: Vec<[f32; 3]>,
    /// Its triangles: three points each, seen from above against the clock.
    pub indices: Vec<u32>,
}

/// The folder that is read: `COPPER_CONTACTS`, or the one in the repository.
#[must_use]
pub fn folder() -> PathBuf {
    std::env::var_os("COPPER_CONTACTS").map_or_else(|| PathBuf::from(OWN), PathBuf::from)
}

/// Adds the triangles of one file to a ground.
fn add(ground: &mut Ground, text: &str) -> Result<(), String> {
    let file: serde_json::Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let list = |name: &str| file[name].as_array().ok_or(format!("no {name}"));
    let first = u32::try_from(ground.positions.len()).map_err(|error| error.to_string())?;
    for vertex in list("vertices")? {
        let at = |axis: usize| vertex[axis].as_f64().ok_or("a point without a number");
        ground
            .positions
            .push([at(0)? as f32, at(1)? as f32, at(2)? as f32]);
    }
    let count = u32::try_from(ground.positions.len()).map_err(|error| error.to_string())? - first;
    for triangle in list("indices")? {
        for corner in 0..3 {
            let index = triangle[corner]
                .as_u64()
                .ok_or("a triangle without a corner")?;
            let index = u32::try_from(index).ok().filter(|index| *index < count);
            ground
                .indices
                .push(first + index.ok_or("a corner that is no point")?);
        }
    }
    Ok(())
}

/// Reads the triangles of a folder: every file `contact-*.json` of it, in the order of
/// their names.
///
/// # Errors
///
/// When the folder has no such file, or a file is not what its README says.
pub fn read(folder: &Path) -> Result<Ground, String> {
    let entries =
        std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_stem().and_then(|name| name.to_str());
            let is_json = path.extension().is_some_and(|kind| kind == "json");
            is_json && name.is_some_and(|name| name.starts_with("contact-"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("{}: no contact file", folder.display()));
    }
    let mut ground = Ground::default();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        add(&mut ground, &text).map_err(|error| format!("{}: {error}", file.display()))?;
    }
    Ok(ground)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_triangles_of_the_repository_are_read_and_face_up() {
        let ground = read(Path::new(OWN)).expect("the contact files are in the repository");
        // 21 files with 50,044 triangles, as their maker counts them.
        assert_eq!(ground.indices.len(), 50_044 * 3);
        for triangle in ground.indices.as_chunks::<3>().0 {
            let [a, b, c] =
                triangle.map(|corner| glam::Vec3::from(ground.positions[corner as usize]));
            assert!((b - a).cross(c - a).y >= 0.0);
        }
    }

    #[test]
    fn a_file_with_a_corner_that_is_no_point_is_refused() {
        let text = r#"{"vertices":[[0,0,0],[1,0,0],[0,0,1]],"indices":[[0,1,3]]}"#;
        let refused = add(&mut Ground::default(), text);
        assert_eq!(refused, Err("a corner that is no point".to_owned()));
    }
}
