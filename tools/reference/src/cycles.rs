//! Draws a scene with Blender Cycles, and keeps the result.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use image::Rgba32FImage;

use crate::scenes::Scene;

const SCRIPT: &str = include_str!("../cycles.py");

/// The picture of the path tracer.
pub struct Reference {
    /// Linear light. Alpha is 0 where the sky is seen.
    pub image: Rgba32FImage,
    /// The relative error that is left because the number of paths is limited.
    pub noise: f32,
}

/// Checks the path tracer with scenes that can be calculated by hand, and
/// returns its report. The check is repeated when the script is new.
pub fn check(folder: &Path) -> Result<String, String> {
    let mut hasher = DefaultHasher::new();
    (SCRIPT, blender()).hash(&mut hasher);
    let path = folder.join(format!("check-{:016x}.txt", hasher.finish()));
    if let Ok(report) = std::fs::read_to_string(&path) {
        return Ok(report);
    }
    let output = run(&["check"])?;
    let report: Vec<_> = output.lines().filter(|l| l.starts_with("CHECK")).collect();
    let report = report.join("\n");
    std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    std::fs::write(path, &report).map_err(|err| err.to_string())?;
    Ok(report)
}

/// Returns the reference of a scene. It is drawn when the scene, the script or
/// the number of samples is new.
pub fn draw(scene: &Scene, folder: &Path) -> Result<Reference, String> {
    let description = serde_json::to_string(scene).map_err(|err| err.to_string())?;
    let mut hasher = DefaultHasher::new();
    (&description, SCRIPT).hash(&mut hasher);
    let path = folder.join(format!("{}-{:016x}.raw", scene.name, hasher.finish()));
    if !path.exists() {
        std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
        let input = path.with_extension("json");
        std::fs::write(&input, description).map_err(|err| err.to_string())?;
        run(&["draw", &input.to_string_lossy(), &path.to_string_lossy()])?;
    }
    let bytes = std::fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    let values: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    combine(scene.size, &values)
}

/// Averages the two pictures of the script. Their difference shows the noise.
fn combine([width, height]: [u32; 2], values: &[f32]) -> Result<Reference, String> {
    let (first, second) = values.split_at(values.len() / 2);
    let mean: Vec<f32> = first
        .iter()
        .zip(second)
        .map(|(a, b)| (a + b) / 2.0)
        .collect();
    let light: f32 = mean.iter().sum();
    let difference: f32 = first.iter().zip(second).map(|(a, b)| (a - b).abs()).sum();
    let image = Rgba32FImage::from_raw(width, height, mean)
        .ok_or("the picture of the path tracer has the wrong size")?;
    Ok(Reference {
        image,
        // The average of both has half of the difference between them.
        noise: difference / 2.0 / light.max(f32::MIN_POSITIVE),
    })
}

fn run(arguments: &[&str]) -> Result<String, String> {
    let blender = blender();
    let script = std::env::temp_dir().join(format!("vibe-cycles-{}.py", std::process::id()));
    std::fs::write(&script, SCRIPT).map_err(|err| err.to_string())?;
    let output = Command::new(&blender)
        .args(["-b", "--factory-startup", "--python-exit-code", "1", "-P"])
        .arg(&script)
        .arg("--")
        .args(arguments)
        .output();
    let _ = std::fs::remove_file(&script);
    let output = output.map_err(|err| {
        format!(
            "cannot start Blender ({}): {err}. Install it, or set BLENDER to its program",
            blender.display()
        )
    })?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(text);
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    Err(format!("Blender failed:\n{text}\n{errors}"))
}

fn blender() -> PathBuf {
    if let Some(path) = std::env::var_os("BLENDER") {
        return path.into();
    }
    let mac = PathBuf::from("/Applications/Blender.app/Contents/MacOS/Blender");
    if mac.exists() {
        mac
    } else {
        "blender".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_pictures_give_the_average_and_the_noise() {
        let values = [1.0, 1.0, 1.0, 1.0, 3.0, 3.0, 3.0, 1.0];
        let reference = combine([1, 1], &values).expect("two pictures of one pixel");
        assert_eq!(reference.image.get_pixel(0, 0).0, [2.0, 2.0, 2.0, 1.0]);
        // 6 of difference, halved, for 7 of light.
        assert!((reference.noise - 3.0 / 7.0).abs() < 1e-6);
        assert!(combine([2, 2], &values).is_err());
    }
}
