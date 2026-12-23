//! A game started by the editor says when its window shows its first picture, so that the
//! editor can say that the game runs (REQ-EDITOR-086, ADR-0042).

use std::ffi::OsString;
use std::io::Write;

use vibe_core::ecs::World;
use vibe_core::Phase;

use super::Game;
use crate::open_worlds::HeldScene;
use crate::render::RenderState;

/// The environment variable that makes a game write [`SHOWN_LINE`] on its standard output
/// once, when its window has shown its first picture: the editor sets it for Play and for
/// Run Build, and takes the line as the sign that the game runs.
///
/// Every game made with [`Game`] honours it, in every build, as it does
/// [`START_SCENE`](super::START_SCENE). A game without a window never writes the line.
pub const REPORT_SHOWN: &str = "VIBE_REPORT_SHOWN";

/// The line that a game asked by [`REPORT_SHOWN`] writes, on a line of its own, when its
/// window has shown its first picture.
pub const SHOWN_LINE: &str = "vibe: the window of the game shows its first picture";

impl Game {
    /// Adds the system that writes [`SHOWN_LINE`] after the first picture, when `value`
    /// is not empty. [`Game::into_app`] calls it with [`REPORT_SHOWN`].
    pub(super) fn report_shown_from(&mut self, value: Option<OsString>) {
        if value.is_none_or(|value| value.is_empty()) {
            return;
        }
        let mut reported = false;
        self.app
            .add_system_in(Phase::Draw, move |world: &mut World| {
                if reported || !has_shown_a_picture(world) {
                    return;
                }
                reported = true;
                report_shown(&mut std::io::stdout().lock());
            });
    }
}

/// Whether the renderer has presented a picture of the game: its count of frames has moved on,
/// and the first picture is not held back.
fn has_shown_a_picture(world: &World) -> bool {
    !world.contains_resource::<HeldScene>()
        && world
            .get_resource::<RenderState>()
            .is_some_and(|state| state.frame_index() > 0)
}

/// Writes [`SHOWN_LINE`] on a line of its own, and sends it at once.
fn report_shown(output: &mut impl Write) {
    // Nothing is lost for the game when nobody reads the line.
    let _ = writeln!(output, "\n{SHOWN_LINE}").and_then(|()| output.flush());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_086_the_line_is_written_on_a_line_of_its_own() {
        let mut output = Vec::new();
        output.extend_from_slice(b"text without an end");
        report_shown(&mut output);
        let text = String::from_utf8(output).expect("text");
        assert!(text.lines().any(|line| line == SHOWN_LINE), "{text}");
    }

    #[test]
    fn req_editor_086_a_game_without_a_picture_reports_nothing() {
        let mut game = Game::new();
        game.report_shown_from(Some(OsString::from("1")));
        let mut app = game.into_app();
        // No window and no renderer: the system runs, and finds no picture.
        app.update();
        assert!(!has_shown_a_picture(app.world()));
    }
}
