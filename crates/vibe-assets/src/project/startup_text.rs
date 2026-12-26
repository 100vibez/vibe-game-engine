//! Changes the scenes that a project starts with in the text of its project file.

use std::ops::Range;

use serde::Deserialize;
use toml::Spanned;

use super::ProjectError;

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    startup: Startup,
}

#[derive(Default, Deserialize)]
struct Startup {
    default_scene: Option<Spanned<String>>,
    editor_startup_map: Option<Spanned<String>>,
}

/// The text of a project file in which `startup.default_scene` and
/// `startup.editor_startup_map` are changed where `new` gives another path for theirs. Every
/// other byte stays, comments too.
///
/// ```
/// use vibe_assets::project::with_startup_scenes;
///
/// let text = "[startup]\ndefault_scene = \"Main.vscene\" # the menu\n";
/// let new = with_startup_scenes(text, |_| Some("Menu.vscene".to_owned())).expect("a project");
/// assert_eq!(new, "[startup]\ndefault_scene = \"Menu.vscene\" # the menu\n");
/// ```
///
/// # Errors
///
/// When the text is no TOML or a path is no text.
pub fn with_startup_scenes(
    text: &str,
    new: impl Fn(&str) -> Option<String>,
) -> Result<String, ProjectError> {
    let File { startup } = toml::from_str(text)?;
    let scenes = [startup.default_scene, startup.editor_startup_map];
    let mut changes: Vec<(Range<usize>, String)> = scenes
        .into_iter()
        .flatten()
        .filter_map(|scene| Some((scene.span(), new(scene.get_ref())?)))
        .collect();
    // From the end, so that the places before stay true.
    changes.sort_by_key(|(place, _)| std::cmp::Reverse(place.start));
    let mut text = text.to_owned();
    for (place, scene) in changes {
        text.replace_range(place, &toml::Value::String(scene).to_string());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_276_only_the_scenes_that_moved_change_in_the_text() {
        let text = "# Shop\r\n[startup]\r\neditor_startup_map = 'b.vscene'  # b\r\n\
                    default_scene   =   \"a.vscene\"\r\n[other]\r\ndefault_scene = \"a.vscene\"\r\n";
        let moved = |scene: &str| (scene == "a.vscene").then(|| "x/ä \"1\".vscene".to_owned());
        let new = with_startup_scenes(text, moved).expect("the text");
        let start = new.find("default_scene   =   ").expect("the field");
        assert!(
            new.contains("editor_startup_map = 'b.vscene'  # b\r\n"),
            "{new}"
        );
        assert!(
            new.ends_with("[other]\r\ndefault_scene = \"a.vscene\"\r\n"),
            "{new}"
        );
        let read: toml::Value = toml::from_str(&new).expect("TOML");
        let scene = read["startup"]["default_scene"].as_str();
        assert_eq!(scene, Some("x/ä \"1\".vscene"), "{}", &new[start..]);
        let both = with_startup_scenes(text, |_| Some("c".to_owned())).expect("the text");
        assert_eq!(both.matches("\"c\"").count(), 2, "{both}");
        assert_eq!(with_startup_scenes(text, |_| None).expect("the text"), text);
        assert_eq!(with_startup_scenes("", |_| None).expect("the text"), "");
        assert!(with_startup_scenes("[startup", |_| None).is_err());
    }
}
