//! The command that puts another version of the whole scene in place: Edit > Undo Changes
//! Made During Play (REQ-EDITOR-262).

use vibe_scene::SceneDocument;

use super::Command;

/// Puts `other` in place of the scene, and the scene back on undo: one undo step for any
/// number of changes.
pub struct ReplaceSceneCommand {
    description: String,
    /// The version of the scene that is not in place: the one to put in on execute, the one
    /// to put back on undo.
    other: SceneDocument,
}

impl ReplaceSceneCommand {
    /// Creates the command that puts `scene` in place of the scene.
    pub fn new(description: impl Into<String>, scene: SceneDocument) -> Self {
        Self {
            description: description.into(),
            other: scene,
        }
    }
}

impl Command for ReplaceSceneCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        std::mem::swap(scene, &mut self.other);
        true
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        std::mem::swap(scene, &mut self.other);
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
