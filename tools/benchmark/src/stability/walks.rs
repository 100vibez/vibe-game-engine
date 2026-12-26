//! The file that says what is walked, and where the camera is in each frame.

use serde::Deserialize;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::renderer::RenderChoices;

const FRAMES_PER_SECOND: f32 = 60.0;

/// A scene and the walks through it. Paths are relative to the folder of the file.
///
/// The scene `street` is that of this tool.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walks {
    pub scene: String,
    /// The file with the render settings of the project (`Config/Rendering.json`).
    pub render: String,
    #[serde(default = "full_hd")]
    pub size: (u32, u32),
    pub walks: Vec<Walk>,
}

fn full_hd() -> (u32, u32) {
    (1920, 1080)
}

/// When the first frame that counts is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Begin {
    /// Once the probes of the indirect light rest.
    #[default]
    Rested,
    /// With the first picture of the scene, before its light was measured. No player of a game
    /// sees it.
    First,
    /// With the first picture that a game shows: it waits until the light was measured.
    Shown,
    /// After this many frames.
    After(u32),
}

/// One walk of the camera, straight on and turning evenly.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walk {
    pub name: String,
    pub frames: usize,
    #[serde(default)]
    pub begin: Begin,
    /// Where it begins, in metres. Without it, where the camera of the scene is.
    pub from: Option<Vec3>,
    /// How far the camera is turned to the left at the start, in degrees.
    #[serde(default)]
    pub turned: f32,
    /// Metres per second in the direction of the first view, on the level.
    #[serde(default)]
    pub ahead: f32,
    /// Degrees per second to the left.
    #[serde(default)]
    pub turning: f32,
    /// The frames between which the camera moves. It stands still before and after.
    pub moves: Option<(usize, usize)>,
    /// Where the camera is until the walk begins, to be set to its start in one frame.
    pub set_from: Option<Vec3>,
    /// Whether the light probes forget with the first frame what they measured, as when
    /// another scene is handed over. The scene stays as it is.
    #[serde(default)]
    pub new_scene: bool,
    /// Render settings that are others than in the file of the project.
    #[serde(default)]
    pub change: serde_json::Map<String, serde_json::Value>,
}

impl Walk {
    /// Where the camera is in a frame, and how it is turned. `scene` is that of the scene.
    pub fn camera(&self, frame: usize, scene: (Vec3, Quat)) -> (Vec3, Quat) {
        let (first, last) = self.moves.unwrap_or((0, usize::MAX));
        let seconds = (frame.clamp(first, last.max(first)) - first) as f32 / FRAMES_PER_SECOND;
        let turned = Quat::from_rotation_y(self.turned.to_radians()) * scene.1;
        // On the level, also when the camera looks down.
        let ahead = (turned * Vec3::NEG_Z).with_y(0.0).normalize_or_zero();
        let way = ahead * self.ahead * seconds;
        let turning = Quat::from_rotation_y((self.turning * seconds).to_radians());
        (self.from.unwrap_or(scene.0) + way, turning * turned)
    }

    /// The render settings of this walk.
    pub fn choices(&self, project: &serde_json::Value) -> Result<RenderChoices, String> {
        let mut choices = project.clone();
        let settings = choices
            .as_object_mut()
            .ok_or("the settings are no object")?;
        settings.extend(self.change.clone());
        serde_json::from_value(choices).map_err(|err| format!("{}: {err}", self.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: (Vec3, Quat) = (Vec3::new(1.0, 2.0, 3.0), Quat::IDENTITY);

    fn walk(json: &str) -> Walk {
        serde_json::from_str(json).expect("a walk")
    }

    #[test]
    fn it_goes_ahead_and_turns_evenly() {
        let walk = walk(r#"{"name": "a", "frames": 9, "ahead": 1.2, "turning": 90.0}"#);
        assert_eq!(walk.begin, Begin::Rested);
        assert_eq!(walk.camera(0, SCENE), SCENE);
        let (place, turn) = walk.camera(60, SCENE);
        assert!(place.abs_diff_eq(Vec3::new(1.0, 2.0, 1.8), 1e-5), "{place}");
        let view = turn * Vec3::NEG_Z;
        assert!(view.abs_diff_eq(Vec3::NEG_X, 1e-5), "{view}");
    }

    #[test]
    fn it_begins_where_it_is_told_and_goes_where_it_looks() {
        let walk = walk(
            r#"{"name": "a", "frames": 9, "from": [5, 1, 0], "turned": -90, "ahead": 1,
                "begin": {"after": 90}}"#,
        );
        assert_eq!(walk.begin, Begin::After(90));
        let (place, _) = walk.camera(120, SCENE);
        assert!(place.abs_diff_eq(Vec3::new(7.0, 1.0, 0.0), 1e-5), "{place}");
    }

    /// A person who looks down does not walk into the ground.
    #[test]
    fn it_stays_at_its_height_though_the_camera_looks_down() {
        let down = Quat::from_rotation_x(-0.5);
        let walk = walk(r#"{"name": "a", "frames": 9, "ahead": 1.2, "turned": 90}"#);
        let (place, turn) = walk.camera(60, (SCENE.0, down));
        assert!(
            place.abs_diff_eq(Vec3::new(-0.2, 2.0, 3.0), 1e-5),
            "{place}"
        );
        assert!((turn * Vec3::NEG_Z).y < -0.4, "it still looks down");
    }

    #[test]
    fn it_stands_still_before_and_after_it_moves() {
        let walk = walk(r#"{"name": "a", "frames": 90, "ahead": 60, "moves": [10, 30]}"#);
        let z = |frame| walk.camera(frame, SCENE).0.z;
        assert_eq!((z(0), z(10)), (3.0, 3.0));
        assert!((z(11) - 2.0).abs() < 1e-5);
        assert!((z(30) + 17.0).abs() < 1e-4);
        assert_eq!(z(80), z(30));
    }

    #[test]
    fn a_walk_can_change_one_render_setting() {
        let walk = walk(r#"{"name": "a", "frames": 9, "change": {"bloom": false}}"#);
        let project = serde_json::json!({"bloom": true, "lit_air": true});
        let choices = walk.choices(&project).expect("settings");
        assert!(!choices.bloom && choices.lit_air);
    }

    #[test]
    fn an_unknown_word_is_an_error() {
        let read = |json| serde_json::from_str::<Walk>(json).is_err();
        assert!(read(r#"{"name": "a", "frames": 9, "speed": 1}"#));
        let walk = walk(r#"{"name": "a", "frames": 9, "change": {"blooom": false}}"#);
        assert!(walk.choices(&serde_json::json!({})).is_err());
    }
}
