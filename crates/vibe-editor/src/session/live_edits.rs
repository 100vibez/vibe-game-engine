//! Edits of the scene during Play: they reach the game that plays in the Viewport, value by
//! value (REQ-EDITOR-261, ADR-0115, ADR-0120), and Stop keeps them, or puts the scene back
//! when the preferences say so (REQ-EDITOR-262).

use vibe_assets::AssetRoot;
use vibe_scene::{EntityEdit, SceneDocument, SceneEdit, SceneSources};

use super::no_game::NoGame;
use super::play::SavedPlayState;
use super::{EditorSession, NoticeLevel};
use crate::commands::{CommandHistory, ReplaceSceneCommand};

/// The name of the step that takes back the changes made during Play.
pub const UNDO_PLAY_CHANGES: &str = "Undo Changes Made During Play";

/// Where Play shows the game, as decided when Play started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum PlayView {
    /// The project names no program: Play runs no game.
    #[default]
    NoGame,
    /// The game plays in the Viewport: the scene stays editable and its changes reach it.
    Viewport,
    /// The game plays in a window of its own: the scene cannot be changed until Stop.
    Window,
}

impl LiveEdits {
    /// Why the Play runs no game, as decided when it started.
    pub(super) fn no_game(&self) -> Option<NoGame> {
        self.no_game
    }
}

/// What the session keeps of the edits of a Play.
#[derive(Default)]
pub(super) struct LiveEdits {
    /// Where the game of the Play plays.
    view: PlayView,
    /// Why the Play runs no game, as decided when it started (REQ-EDITOR-277).
    no_game: Option<NoGame>,
    /// The revision of the scene when Play started.
    revision_at_play: u64,
    /// The undo history of the scene from before Play. During Play the scene has a history of
    /// the steps of the Play, so that Stop can put the one of before back.
    history_before: Option<CommandHistory>,
    /// After a Stop that kept the changes: what Undo Changes Made During Play puts back.
    kept: Option<KeptChanges>,
}

/// The scene from before a Play whose changes Stop kept.
struct KeptChanges {
    /// The tab of the scene.
    tab: u64,
    /// The scene as it was before Play.
    before: SceneDocument,
    /// The revision of the scene at Stop: a later change ends the offer.
    revision: u64,
}

impl EditorSession {
    /// Whether the scene can be changed now: while editing, and while Play shows the game in
    /// the Viewport, whose changes reach the game (REQ-EDITOR-261). The scene tabs stay with
    /// the scene of Play all the same (REQ-EDITOR-044).
    #[must_use]
    pub fn scene_editable(&self) -> bool {
        self.play_state().is_editing() || self.edits_reach_game()
    }

    /// Whether a change of the scene reaches the running game: in play mode, when Play shows
    /// the game in the Viewport.
    #[must_use]
    pub fn edits_reach_game(&self) -> bool {
        self.play_state().is_play_mode() && self.live_edits.view == PlayView::Viewport
    }

    /// Whether the game of the Play runs, or will run, in a window of its own, where changes
    /// of the scene do not reach it.
    #[must_use]
    pub fn plays_in_window(&self) -> bool {
        self.play_state().is_play_mode() && self.live_edits.view == PlayView::Window
    }

    /// Whether the game is to be started for the Viewport, with the channel.
    pub(super) fn play_for_viewport(&self) -> bool {
        self.live_edits.view == PlayView::Viewport
    }

    /// Decides, as Play starts, where the game plays: in the Viewport unless the preferences
    /// say "Play in a Window", and nowhere when the project names no program.
    pub(super) fn begin_live_edits(&mut self) {
        let no_game = self.no_game_now();
        let view = match (no_game, self.preferences.play.in_window) {
            (Some(_), _) => PlayView::NoGame,
            (None, false) => PlayView::Viewport,
            (None, true) => PlayView::Window,
        };
        let revision = self
            .scenes
            .active_scene()
            .map_or(0, |scene| scene.revision());
        self.live_edits = LiveEdits {
            view,
            no_game,
            revision_at_play: revision,
            ..LiveEdits::default()
        };
    }

    /// Once play mode started: a game in the Viewport gets a history of the steps of the
    /// Play, so that Stop can put the one of before back.
    pub(super) fn start_live_history(&mut self) {
        if self.live_edits.view != PlayView::Viewport {
            return;
        }
        let Some(scene) = self.scenes.active_scene_mut() else {
            return;
        };
        let history = scene.command_history_mut();
        let during = CommandHistory::new(history.limit());
        self.live_edits.history_before = Some(std::mem::replace(history, during));
    }

    /// Whether the scene changed since Play started, so that a game that starts now is to
    /// get it written again.
    pub(super) fn changed_since_play(&self) -> bool {
        let revision = self.scenes.active_scene().map(|scene| scene.revision());
        revision.is_some_and(|revision| revision != self.live_edits.revision_at_play)
    }

    /// Sends what a change of the scene changed to the game in the Viewport: the entities
    /// removed and added, enabled and disabled among them, and the values that changed
    /// (REQ-EDITOR-261, REQ-EDITOR-264).
    pub(super) fn send_scene_edit(&mut self, edit: SceneEdit) {
        if let Some(game) = self.viewport_game.as_mut().filter(|_| !edit.is_empty()) {
            game.send_edit(edit);
        }
    }

    /// Where the scenes of the instances of the scene are read from: the files of the
    /// project, as the Viewport reads them.
    pub(super) fn scene_sources(&self) -> SceneSources {
        let root = AssetRoot::new(self.asset_folder());
        SceneSources::new(move |path| SceneDocument::load(root.file_of(path)))
    }

    /// Whether Restart Scene can act: while the game plays in the Viewport (REQ-EDITOR-268).
    #[must_use]
    pub fn can_restart_scene(&self) -> bool {
        self.edits_reach_game() && self.game_in_viewport()
    }

    /// Restart Scene: asks the game in the Viewport to remove the spawn of its scene and to
    /// spawn the scene again, as it is in the editor now, with the changes made during Play
    /// (REQ-EDITOR-268). The game keeps its resources and the entities that it made itself.
    /// Returns `true` when it was asked.
    pub fn restart_scene(&mut self) -> bool {
        if !self.can_restart_scene() {
            return false;
        }
        let Some(scene) = self.active_document().cloned() else {
            return false;
        };
        self.cancel_drop("the scene restarted");
        let Some(game) = self.viewport_game.as_mut() else {
            return false;
        };
        game.send_restart(scene);
        log::info!("Restart Scene: the game spawns the scene again");
        true
    }

    /// Sends the moves of a frame of a gizmo drag to the game in the Viewport: for each
    /// dragged entity, its transform before the frame and after it. An entity that the frame
    /// did not move gets its position again, so that the game holds it where the drag holds
    /// it, as physics would let a body fall (REQ-EDITOR-273).
    pub(super) fn send_drag(&mut self, moves: &[(uuid::Uuid, vibe_core::Transform)]) {
        if !self.edits_reach_game() {
            return;
        }
        let Some(document) = self.active_document() else {
            return;
        };
        let moved = moves.iter().filter_map(|(id, before)| {
            let after = document.get_entity(*id)?.transform;
            let held = || EntityEdit {
                position: Some(after.position),
                ..EntityEdit::new(*id)
            };
            Some(EntityEdit::of_transform(*id, before, &after).unwrap_or_else(held))
        });
        let edit = SceneEdit {
            scene: document.id,
            changed: moved.collect(),
            ..SceneEdit::default()
        };
        if let Some(game) = self.viewport_game.as_mut().filter(|_| !edit.is_empty()) {
            game.send_edit(edit);
        }
    }

    /// Ends the edits of a Play at Stop, after a Play whose game was in the Viewport: keeps
    /// the changes, with the step that takes them back, or, when the preferences say so,
    /// puts the scene and its history back as they were before Play. Gives `saved` back when
    /// the scene is to be put back.
    pub(super) fn end_live_edits(&mut self, saved: SavedPlayState) -> Option<SavedPlayState> {
        let live = std::mem::take(&mut self.live_edits);
        if live.view != PlayView::Viewport {
            return Some(saved);
        }
        let keep = self.preferences.play.keep_edits;
        let scene = self.scenes.active_scene_mut()?;
        if let Some(mut before) = live.history_before {
            let history = scene.command_history_mut();
            let during = std::mem::replace(history, CommandHistory::new(history.limit()));
            if keep {
                before.append(during);
            }
            *scene.command_history_mut() = before;
        }
        if !keep {
            return Some(saved);
        }
        if same_scene(scene.document(), &saved.scene) {
            if !saved.dirty {
                scene.mark_clean();
            }
        } else {
            self.live_edits.kept = Some(KeptChanges {
                tab: scene.tab_id(),
                before: saved.scene,
                revision: scene.revision(),
            });
            let message = format!(
                "Kept the changes made during Play; Edit > {UNDO_PLAY_CHANGES} takes them back"
            );
            self.notify(NoticeLevel::Info, message);
        }
        self.camera = saved.camera;
        None
    }

    /// Whether Edit > Undo Changes Made During Play can act: after a Stop that kept changes,
    /// on their scene, while it has not changed since.
    #[must_use]
    pub fn can_undo_play_changes(&self) -> bool {
        let Some(kept) = &self.live_edits.kept else {
            return false;
        };
        let scene = self.scenes.active_scene();
        let same = scene.is_some_and(|s| s.tab_id() == kept.tab && s.revision() == kept.revision);
        self.play_state().is_editing() && same
    }

    /// Takes back every change made during the last Play, as one undo step that Undo takes
    /// back in turn (REQ-EDITOR-262). Returns `true` when it did.
    pub fn undo_play_changes(&mut self) -> bool {
        if !self.can_undo_play_changes() {
            return false;
        }
        let Some(kept) = self.live_edits.kept.take() else {
            return false;
        };
        let command = ReplaceSceneCommand::new(UNDO_PLAY_CHANGES, kept.before);
        self.execute_command(Box::new(command))
    }

    /// Makes Stop keep the changes of the scene made during Play (`true`) or put the scene
    /// back, from the next Stop on, and saves the preferences (REQ-EDITOR-262).
    pub fn set_keep_play_edits(&mut self, keep: bool) {
        self.preferences.play.keep_edits = keep;
        if let Err(error) = self.save_preferences() {
            log::warn!("The preferences are not saved: {error}");
        }
    }
}

/// The edit from the scene `before` to the scene `after`, with the entities of their
/// instances put in from `sources`. When a scene of an instance cannot be read, the scenes
/// are compared without them, and the instance reaches the game without its entities.
pub(super) fn compare(
    before: &SceneDocument,
    after: &SceneDocument,
    sources: &SceneSources,
) -> SceneEdit {
    SceneEdit::between_with_instances(before, after, sources).unwrap_or_else(|error| {
        log::warn!("The instances of the scene are not sent to the game: {error}");
        SceneEdit::between(before, after)
    })
}

/// Whether two versions of a scene hold the same.
fn same_scene(a: &SceneDocument, b: &SceneDocument) -> bool {
    match (serde_json::to_value(a), serde_json::to_value(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}
