//! Play without a game (REQ-EDITOR-277, REQ-EDITOR-078 criterion 6): with no project, or a
//! project that names no program, Play enters play mode and starts nothing. The editor says
//! which of the two applies at Play, in the frame of the Viewport and in the Console, and how
//! to set a game up.

use super::{EditorSession, NoticeLevel};

/// The shortcut of Stop as the editor shows it where nothing else says how.
pub(super) const STOP_SHORTCUT: &str = "Shift+F5";

/// Why Play runs no game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoGame {
    /// No project is open: the scene is outside a project.
    NoProject,
    /// The open project names no program (no section `[game]`).
    NoProgram,
}

impl NoGame {
    /// What the tab of the frame of play mode says, while the game would play.
    #[must_use]
    pub(crate) fn tab(self) -> &'static str {
        match self {
            NoGame::NoProject => "No project open",
            NoGame::NoProgram => "No game program",
        }
    }

    /// What the tab says while paused.
    #[must_use]
    pub(crate) fn paused_tab(self) -> &'static str {
        match self {
            NoGame::NoProject => "Paused · No project open",
            NoGame::NoProgram => "Paused · No game program",
        }
    }

    /// Why no game will run and how to set one up, as the tooltip of Play says it.
    #[must_use]
    pub(crate) fn explanation(self) -> &'static str {
        match self {
            NoGame::NoProject => "No game will run. Open or create a project with a game program.",
            NoGame::NoProgram => {
                "The project names no program. No game will run. Close the editor and save \
                 your scenes when asked. In a text editor, add [game] with a package or \
                 program to the .vproject file. Reopen the project. See “Connect the game” in \
                 “Your first project”."
            }
        }
    }

    /// The warning of the Console on entering play mode: that no game runs, why, and the
    /// steps in order, from Stop, written `stop`.
    fn warning(self, stop: &str) -> String {
        match self {
            NoGame::NoProject => format!(
                "No game is running: no project is open. Stop ({stop}). Open or create a \
                 project with a game program."
            ),
            NoGame::NoProgram => format!(
                "No game is running: the project names no program. Stop ({stop}). Close the \
                 editor and save your scenes when asked. In a text editor, add [game] with a \
                 package or program to the .vproject file. Reopen the project. See “Connect \
                 the game” in “Your first project”."
            ),
        }
    }
}

impl EditorSession {
    /// Why Play runs no game: in play mode, as it was when Play started; while editing, as
    /// it would be for a Play now. `None` when the project names a program.
    #[must_use]
    pub(crate) fn no_game(&self) -> Option<NoGame> {
        if self.play_state().is_play_mode() {
            return self.live_edits.no_game();
        }
        self.no_game_now()
    }

    /// Why a Play now would run no game.
    pub(super) fn no_game_now(&self) -> Option<NoGame> {
        match &self.project {
            None => Some(NoGame::NoProject),
            Some(project) if project.descriptor.game.is_none() => Some(NoGame::NoProgram),
            Some(_) => None,
        }
    }

    /// Sets how the Console writes the shortcut of Stop, as the interface shows it: for
    /// example `⇧F5` where the system shows the keys as symbols.
    pub(crate) fn set_stop_shortcut(&mut self, shortcut: impl Into<String>) {
        self.stop_shortcut = shortcut.into();
    }

    /// Warns, as Play starts without a game, why and what to do.
    pub(super) fn warn_no_game(&mut self, reason: NoGame) {
        let message = reason.warning(&self.stop_shortcut);
        self.notify(NoticeLevel::Warn, message);
    }
}
