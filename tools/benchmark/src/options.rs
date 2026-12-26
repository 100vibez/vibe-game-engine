//! What can be chosen when the benchmark is started.

use std::path::PathBuf;

use vibe_engine::render::{TextureCompression, TextureSettings};
use vibe_engine::renderer::Surface;

/// Lights solid objects while they are drawn.
const FORWARD: &str = "--forward";
/// Forgets the compressed textures, as if the game was never started before.
const FIRST_START: &str = "--first-start";
/// Chooses the encoder for textures, for example `--textures=off`.
const TEXTURES: &str = "--textures=";

/// Where the compressed textures are kept.
const FOLDER: &str = "target/benchmark/textures";

pub struct Options {
    pub surface: Surface,
    pub lighting: &'static str,
    pub textures: TextureSettings,
    /// Name of the encoder for textures.
    pub encoder: &'static str,
    pub first_start: bool,
    /// Names of the scenes. Empty for all.
    pub scenes: Vec<String>,
}

impl Options {
    pub fn read(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            surface: Surface::Deferred,
            lighting: "deferred",
            textures: TextureSettings {
                compression: TextureCompression::default(),
                folder: Some(PathBuf::from(FOLDER)),
                ..TextureSettings::default()
            },
            encoder: "block_compression",
            first_start: false,
            scenes: Vec::new(),
        };
        for argument in arguments {
            if argument == FORWARD {
                options.surface = Surface::Forward;
                options.lighting = "forward";
            } else if argument == FIRST_START {
                options.first_start = true;
            } else if let Some(name) = argument.strip_prefix(TEXTURES) {
                (options.textures.compression, options.encoder) = encoder(name)?;
            } else if argument.starts_with("--") {
                return Err(format!("unknown option {argument}"));
            } else {
                options.scenes.push(argument.clone());
            }
        }
        Ok(options)
    }

    pub fn forget_textures(&self) -> Result<(), String> {
        match std::fs::remove_dir_all(FOLDER) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.to_string()),
            _ => Ok(()),
        }
    }
}

fn encoder(name: &str) -> Result<(TextureCompression, &'static str), String> {
    Ok(match name {
        "off" => (TextureCompression::Off, "off"),
        "block_compression" => (TextureCompression::BlockCompression, "block_compression"),
        "texture-compressor" => (TextureCompression::TextureCompressor, "texture-compressor"),
        _ => {
            return Err(format!(
                "unknown encoder '{name}'. Use off, block_compression or texture-compressor"
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(arguments: &[&str]) -> Result<Options, String> {
        let arguments: Vec<_> = arguments.iter().map(ToString::to_string).collect();
        Options::read(&arguments)
    }

    #[test]
    fn options_and_scenes_can_be_mixed() {
        let options = read(&["sponza", "--forward", "--textures=off", "lights-64"]);
        let options = options.expect("all of them exist");
        assert_eq!(options.scenes, ["sponza", "lights-64"]);
        assert_eq!((options.lighting, options.encoder), ("forward", "off"));
        assert!(matches!(
            options.textures.compression,
            TextureCompression::Off
        ));
    }

    #[test]
    fn a_wrong_option_is_an_error() {
        assert!(read(&["--fast"]).is_err());
        assert!(read(&["--textures=best"]).is_err());
    }
}
