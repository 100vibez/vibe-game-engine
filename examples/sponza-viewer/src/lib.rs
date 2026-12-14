//! The reference scene, Intel Sponza: where its files are, its light, its exposure, its
//! cameras and its credits (REQ-RND-016).
//!
//! This is the one place for these settings. The viewer, `vibe-benchmark` and
//! `vibe-reference` read them from here, so a change here changes what all of them draw, and
//! with it the numbers that were measured before. The file of the scene has 24 lights, all
//! with an intensity of 0, so the light is ours. Another engine shows the same scene with
//! these values:
//!
//! | Setting | Value | Unit |
//! |---|---|---|
//! | Axes | Y up, right-handed, as in the file | metres |
//! | Sun, where its light goes | (-0.25, -1, -0.2), then made 1 long | direction |
//! | Sun, strength | 4, white | irradiance on a surface that faces the sun |
//! | Sky | the engine's gradient, times 1 | radiance |
//! | Light from everywhere | 0.1, white | radiance of a white surface that gets no other light |
//! | Exposure | follows the picture, from -8 to 4, plus 0 | stops: each doubles the light |
//! | Tone mapping | the engine's ACES curve | |
//! | Cameras | [`CAMERAS`] | metres, radians |
//! | Path of the benchmark | [`PATH`] | metres |
//!
//! The units of light have no physical size. A white matt surface that gets an irradiance of
//! π has a radiance of 1, and a radiance of 1 is white at an exposure of 0 without tone
//! mapping. The colours of the gradient, as linear radiance, are (0.1, 0.4, 0.9) above,
//! (0.5, 0.7, 0.95) at the horizon and (0.3, 0.25, 0.2) below, mixed by the square root of the
//! height of the direction. Around (0.5, 0.3, 0.8) it has a weak glow, which does not move
//! with the sun (`crates/vibe-renderer/src/shaders/sky_maps.wgsl`).

mod cameras;
mod settings;

use std::path::Path;

pub use cameras::{View, CAMERAS, PATH, PATH_FOV_DEGREES};
pub use settings::{
    ambient, config, exposure, sky, spawn, sun, AMBIENT, EXPOSURE_STOPS, SKY_INTENSITY,
    SUN_DIRECTION, SUN_IRRADIANCE,
};

/// The environment variable with the path of the glTF file of a copy in another place than
/// [`FETCHED`].
pub const VARIABLE: &str = "VIBE_SPONZA";
/// The command that fetches the scene to [`FETCHED`].
pub const FETCH: &str = "python3 scripts/fetch_sponza.py";
/// The glTF file where [`FETCH`] puts it, in the checkout that this crate was built in.
pub const FETCHED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../external/sponza/main_sponza/NewSponza_Main_glTF_003.gltf"
);

/// Who made the scene and under which license, as its license file asks. It is shown with
/// every picture of the viewer.
pub const CREDITS: [&str; 4] = [
    "Sponza 2022, Intel Sample Library, by Frank Meinl and Anton Kaplanyan. Commissioned by Frank Meinl, sponsored by Anton Kaplanyan.",
    "Reference photos: Katica Putica, Princino.photo, Dubrovnik, Croatia, www.princinophoto.com",
    "https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-processing-research/samples.html",
    "License: CC BY 4.0 (creativecommons.org/licenses/by/4.0), for personal and educational use. Changed: own light, compressed textures.",
];

/// The path of the glTF file: the one that [`VARIABLE`] names, or [`FETCHED`] when it is not
/// set.
///
/// # Errors
///
/// When there is no such file, with a message that says which command fetches the scene.
pub fn model() -> Result<String, String> {
    model_at(std::env::var(VARIABLE).ok(), FETCHED)
}

fn model_at(named: Option<String>, fetched: &str) -> Result<String, String> {
    let reason = match named {
        Some(path) if Path::new(&path).is_file() => return Ok(path),
        Some(path) => format!("{VARIABLE} names '{path}', which is not a file"),
        None if Path::new(fetched).is_file() => return Ok(fetched.to_string()),
        None => format!("it is not in external/sponza, and {VARIABLE} names no other place"),
    };
    Err(format!(
        "Intel Sponza is missing: {reason}. Run `{FETCH}`, which fetches it (4 GB)."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that exists.
    const HERE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

    #[test]
    fn req_rnd_016_without_the_scene_the_message_names_the_command() {
        let unset = model_at(None, "not/fetched.gltf").expect_err("no path");
        assert!(unset.contains("python3 scripts/fetch_sponza.py"), "{unset}");
        assert!(unset.contains("VIBE_SPONZA"), "{unset}");

        // A wrong path is an error also when the scene was fetched.
        let wrong = model_at(Some("no/such/file.gltf".to_string()), HERE).expect_err("no file");
        assert!(wrong.contains("python3 scripts/fetch_sponza.py"), "{wrong}");
        assert!(wrong.contains("no/such/file.gltf"), "{wrong}");
    }

    /// The command puts the scene where the programs look for it.
    #[test]
    fn req_rnd_016_the_command_fetches_to_the_place_that_is_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = FETCH.strip_prefix("python3 ").expect("a Python script");
        let script = std::fs::read_to_string(root.join(script)).expect("the script");
        for line in [
            r#"DEFAULT_DEST = ROOT / "external" / "sponza""#,
            r#"FOLDER = "main_sponza""#,
            r#"GLTF = "NewSponza_Main_glTF_003.gltf""#,
        ] {
            assert!(script.lines().any(|found| found == line), "{line}");
        }
        let place = "external/sponza/main_sponza/NewSponza_Main_glTF_003.gltf";
        assert!(FETCHED.ends_with(place), "{FETCHED}");
    }

    #[test]
    fn req_rnd_016_the_fetched_scene_is_used_unless_the_variable_names_another() {
        assert_eq!(model_at(None, HERE), Ok(HERE.to_string()));
        let other = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md").to_string();
        assert_eq!(model_at(Some(other.clone()), HERE), Ok(other));
    }

    #[test]
    fn req_rnd_016_the_credits_name_the_authors_the_source_and_the_license() {
        let credits = CREDITS.join("\n");
        for part in ["Frank Meinl", "Anton Kaplanyan", "intel.com", "CC BY 4.0"] {
            assert!(credits.contains(part), "{part} is missing");
        }
    }
}
