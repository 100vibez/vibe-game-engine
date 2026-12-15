//! The folder of the renderer's shaders that Play gives the game (REQ-EDITOR-263, ADR-0115
//! option 7.4): a game whose renderer Cargo built from a folder of sources, with debug
//! assertions, reads its shaders from that folder and follows their changes, so that a change
//! of a shader needs no build while it plays.

use std::path::{Path, PathBuf};
use std::process::Command;

use vibe_engine::SHADER_SOURCES;

/// The name of the renderer's library, as Cargo names its target.
const RENDERER: &str = "vibe_renderer";

/// The folder of the shaders of the renderer that a line of Cargo's messages says it built: a
/// `compiler-artifact` of the library `vibe_renderer`, of a package given by a path (not one
/// from a registry or a repository), built with debug assertions. `None` for every other line.
#[must_use]
pub fn shader_sources_of(line: &str) -> Option<PathBuf> {
    let message: serde_json::Value = serde_json::from_str(line).ok()?;
    if message.get("reason")?.as_str()? != "compiler-artifact" {
        return None;
    }
    let target = message.get("target")?;
    let is_lib = target.get("kind")?.as_array()?.iter().any(|k| k == "lib");
    if target.get("name")?.as_str()? != RENDERER || !is_lib {
        return None;
    }
    let from_path = message.get("package_id")?.as_str()?.starts_with("path+");
    let checked = message.get("profile")?.get("debug_assertions")?.as_bool()?;
    if !from_path || !checked {
        return None;
    }
    let manifest = Path::new(message.get("manifest_path")?.as_str()?);
    Some(manifest.parent()?.join("src").join("shaders"))
}

/// Gives the program of `command` the variable [`SHADER_SOURCES`] with `folder`, when there
/// is a folder there; removes it otherwise, so that a game never reads a folder that Play did
/// not give it.
pub fn give_shader_sources(command: &mut Command, folder: Option<&Path>) {
    match folder.filter(|folder| folder.is_dir()) {
        Some(folder) => command.env(SHADER_SOURCES, folder),
        None => command.env_remove(SHADER_SOURCES),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message of Cargo for the renderer, from `package_id`, with debug assertions or not.
    fn artifact(package_id: &str, checked: bool) -> String {
        serde_json::json!({
            "reason": "compiler-artifact",
            "package_id": package_id,
            "manifest_path": "/work/crates/vibe-renderer/Cargo.toml",
            "target": { "kind": ["lib"], "name": "vibe_renderer" },
            "profile": { "opt_level": "1", "debug_assertions": checked },
            "executable": null,
            "fresh": true,
        })
        .to_string()
    }

    #[test]
    fn req_editor_263_the_shaders_of_a_renderer_built_for_development_are_found() {
        let path = "path+file:///work/crates/vibe-renderer#0.1.0";
        let folder = PathBuf::from("/work/crates/vibe-renderer/src/shaders");
        assert_eq!(shader_sources_of(&artifact(path, true)), Some(folder));
        assert_eq!(shader_sources_of(&artifact(path, false)), None, "release");
        let registry = "registry+https://github.com/rust-lang/crates.io-index#vibe-renderer@0.1.0";
        assert_eq!(shader_sources_of(&artifact(registry, true)), None);
        let other = artifact(path, true).replace("vibe_renderer\"", "vibe_scene\"");
        assert_eq!(shader_sources_of(&other), None, "another library");
        assert_eq!(shader_sources_of("   Compiling vibe-renderer v0.1.0"), None);
    }

    #[test]
    fn req_editor_263_play_gives_the_game_the_folder_only_when_it_exists() {
        let env = |command: &Command| {
            let envs: Vec<_> = command.get_envs().collect();
            envs.into_iter()
                .find(|(name, _)| *name == SHADER_SOURCES)
                .map(|(_, value)| value.map(Path::new).map(Path::to_path_buf))
        };
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vibe-renderer/src/shaders");
        let mut command = Command::new("game");
        give_shader_sources(&mut command, Some(&folder));
        assert_eq!(env(&command), Some(Some(folder)));

        let mut command = Command::new("game");
        give_shader_sources(&mut command, Some(Path::new("/no/such/folder")));
        assert_eq!(env(&command), Some(None), "removed");
        let mut command = Command::new("game");
        give_shader_sources(&mut command, None);
        assert_eq!(env(&command), Some(None), "removed");
    }
}
