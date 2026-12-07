//! Compares a picture that another program made of a scene with the path tracer.

use std::path::Path;

use image::Rgba32FImage;

use crate::compare;
use crate::cycles;
use crate::report::Entry;
use crate::scenes::Scene;

/// Compares the picture in `file` with the reference of `scene`, saves the
/// picture of their difference and returns the row of the report.
pub fn run(scene: &Scene, file: &Path, folder: &Path) -> Result<String, String> {
    let picture = read(file, scene.size)?;
    let reference = cycles::draw(scene, &folder.join("cache"))?;
    compare::picture(&reference.image, &picture)
        .save(folder.join(format!("{}-picture.png", scene.name)))
        .map_err(|err| err.to_string())?;
    let entry = Entry {
        scene,
        difference: compare::difference(&reference.image, &picture),
        seen: compare::seen(scene.part, &reference.image, &picture),
        noise: reference.noise,
        known: compare::known(scene, &reference.image, &picture),
    };
    Ok(entry.row())
}

/// Reads raw 32-bit floats: RGBA, little-endian, rows from the top.
fn read(file: &Path, [width, height]: [u32; 2]) -> Result<Rgba32FImage, String> {
    let bytes = std::fs::read(file).map_err(|err| format!("{}: {err}", file.display()))?;
    let expected = width as usize * height as usize * 16;
    if bytes.len() != expected {
        return Err(format!(
            "{}: {} bytes, but a picture of {width}×{height} in RGBA floats has {expected}",
            file.display(),
            bytes.len()
        ));
    }
    let values = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    Rgba32FImage::from_raw(width, height, values).ok_or_else(|| "wrong size".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_read_in_its_order() {
        let file = std::env::temp_dir().join("vibe-reference-picture-test.raw");
        let values: Vec<f32> = (0..2 * 3 * 4).map(|v| v as f32).collect();
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(&file, bytes).expect("write the test file");
        let image = read(&file, [2, 3]).expect("read the test file");
        assert_eq!(image.get_pixel(1, 0).0, [4.0, 5.0, 6.0, 7.0]);
        assert_eq!(image.get_pixel(0, 2).0, [16.0, 17.0, 18.0, 19.0]);
        assert!(read(&file, [3, 3]).is_err());
    }
}
