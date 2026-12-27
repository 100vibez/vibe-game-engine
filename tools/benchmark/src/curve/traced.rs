//! The same places drawn by a path tracer: `tools/reference/cycles.py`, which checks itself with
//! scenes that can be calculated by hand.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{CameraExposure, MeshData, PrimitiveType};

use super::film::{moved_sun, parts};
use super::numbers::Parts;
use super::scenes::{Place, DOOR, FIELD_OF_VIEW, GREY, LAMP};

/// The program of the path tracer, from the root of the repository.
const SCRIPT: &str = "tools/reference/cycles.py";
/// Paths for each pixel. A part has 400 pixels.
const SAMPLES: u32 = 512;
/// The light that is left after so many surfaces of the grey is less than 1 in 10,000.
const BOUNCES: u32 = 16;

/// How a scene stands after the changes so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    pub lamp_off: bool,
    pub sun_moved: bool,
    pub door_open: bool,
    pub far: bool,
}

/// What the path tracer needs to know. All light is given as the camera shows it, 1 for white.
fn describe(place: &Place, state: State, size: (u32, u32)) -> Value {
    let exposure = CameraExposure::new(place.ev100).exposure();
    let cube = MeshData::from_primitive(&PrimitiveType::Cube);
    let positions: Vec<_> = cube.vertices.iter().map(|v| v.position).collect();
    let normals: Vec<_> = cube.vertices.iter().map(|v| v.normal).collect();
    let mesh = json!({"mesh":
        {"positions": positions, "normals": normals, "indices": cube.indices}});
    let boxes = place.boxes.iter();
    let boxes = boxes.filter(|(name, ..)| !(state.door_open && *name == DOOR));
    let objects: Vec<_> = boxes
        .map(|(_, low, high)| {
            json!({"shape": mesh,
                "position": ((*low + *high) / 2.0).to_array(),
                "scale": (*high - *low).to_array(),
                "material": {"base_color": vec![GREY; 3], "metallic": 0.0, "roughness": 1.0}})
        })
        .collect();
    let lamps = place.lamps.iter();
    let points: Vec<_> = lamps
        .filter(|(name, ..)| !(state.lamp_off && *name == LAMP))
        .map(|(_, at, candela)| json!({"position": at.to_array(), "intensity": candela * exposure}))
        .collect();
    let (direction, lux) = place.sun;
    let direction = if state.sun_moved {
        moved_sun(direction)
    } else {
        direction
    };
    let view = if state.far { place.far } else { None };
    let (eye, target): (Vec3, Vec3) = view.unwrap_or(place.view);
    json!({
        "size": [size.0, size.1], "samples": SAMPLES, "bounces": BOUNCES, "part": "light",
        "sky": place.sky * exposure,
        "sun": {"direction": direction.to_array(), "irradiance": lux * exposure},
        "points": points, "objects": objects,
        "camera": {"eye": eye.to_array(), "target": target.to_array(),
            "fov_degrees": FIELD_OF_VIEW},
    })
}

/// The path-traced light of the parts of a scene. It is drawn if there is no picture of it yet and
/// `draws` is set; without both there is none.
pub fn light(
    place: &Place,
    state: State,
    (size, folder, draws): ((u32, u32), &Path, bool),
) -> Result<Option<Parts>, String> {
    let description = describe(place, state, size).to_string();
    let mut hasher = DefaultHasher::new();
    description.hash(&mut hasher);
    let path = folder.join(format!("{}-{:016x}.raw", place.name, hasher.finish()));
    if !path.exists() {
        if !draws {
            return Ok(None);
        }
        draw(&description, &path)?;
    }
    let bytes = std::fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    read(&bytes, size).map(Some)
}

fn draw(description: &str, path: &Path) -> Result<(), String> {
    let input = path.with_extension("json");
    std::fs::write(&input, description).map_err(|err| err.to_string())?;
    let blender = blender();
    let output = Command::new(&blender)
        .args(["-b", "--factory-startup", "--python-exit-code", "1"])
        .args(["-P", SCRIPT, "--", "draw"])
        .args([&input, path])
        .output()
        .map_err(|err| format!("cannot start Blender ({}): {err}", blender.display()))?;
    if output.status.success() {
        return Ok(());
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    Err(format!("Blender failed:\n{errors}"))
}

/// The mean of the two pictures of the script, which differ by their noise.
fn read(bytes: &[u8], (width, height): (u32, u32)) -> Result<Parts, String> {
    let values = bytes.as_chunks::<4>().0.iter();
    let values: Vec<f32> = values.map(|bytes| f32::from_le_bytes(*bytes)).collect();
    let (first, second) = values.split_at(values.len() / 2);
    let mean = first.iter().zip(second).map(|(a, b)| (a + b) / 2.0);
    let picture = image::Rgba32FImage::from_raw(width, height, mean.collect());
    Ok(parts(
        &picture.ok_or("the traced picture has the wrong size")?,
    ))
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
    use super::super::scenes;
    use super::*;

    #[test]
    fn a_path_tracer_gets_the_scene_as_it_stands() {
        let hall = &scenes::all()[1];
        let count = |state, list: &str| {
            let scene = describe(hall, state, (640, 360));
            scene[list].as_array().map_or(0, Vec::len)
        };
        let first = State::default();
        let open = State {
            door_open: true,
            ..first
        };
        let dark = State {
            lamp_off: true,
            ..first
        };
        assert_eq!(count(first, "objects"), count(open, "objects") + 1);
        assert_eq!(count(first, "points"), count(dark, "points") + 1);
        let far = State {
            far: true,
            sun_moved: true,
            ..first
        };
        let (near, far) = (describe(hall, first, (1, 1)), describe(hall, far, (1, 1)));
        assert_ne!(near["camera"], far["camera"]);
        assert_ne!(near["sun"], far["sun"]);
    }

    #[test]
    fn two_pictures_become_the_mean_light_of_the_parts() {
        let picture = |light: f32| [light; 20 * 20 * 4];
        let both = [picture(0.2), picture(0.4)].concat();
        let bytes: Vec<u8> = both.iter().flat_map(|v| v.to_le_bytes()).collect();
        let parts = read(&bytes, (20, 20)).expect("a picture");
        assert_eq!(parts.len(), 1);
        assert!((parts[0] - 0.3).abs() < 1e-4);
        assert!(read(&bytes, (40, 40)).is_err());
    }
}
