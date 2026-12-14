//! The notices of the lines of a program of the game (REQ-EDITOR-080, REQ-EDITOR-089).

use crate::game_process::{GameLine, GameStream};
use crate::session::{Notice, NoticeLevel};

/// What the Console writes before each line of a program of the game.
pub(super) const PROGRAM_OUTPUT: &str = "game: ";

/// The notice of a line of the program, after `game: `. A line that starts with `error` or
/// has `ERROR` is an error, one that starts with `warning` or has `WARN` a warning, as
/// Cargo and the log of the engine write them; any other line is information.
pub(super) fn game_line_notice(line: &GameLine) -> Notice {
    // An entry of several lines has the level of its first.
    let first = line.text.lines().next().unwrap_or_default();
    let text = first.trim_start();
    let lower = text.to_ascii_lowercase();
    let panicked = text.contains("' panicked at ");
    let level = if lower.starts_with("error") || text.contains("ERROR") || panicked {
        NoticeLevel::Error
    } else if lower.starts_with("warning") || text.contains("WARN") {
        NoticeLevel::Warn
    } else {
        NoticeLevel::Info
    };
    Notice {
        level,
        message: format!("{PROGRAM_OUTPUT}{}", line.text),
    }
}

/// The notice of an entry of the error output: a line, or a diagnostic of several lines.
pub(super) fn error_entry_notice(text: String) -> Notice {
    game_line_notice(&GameLine::new(GameStream::Error, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level_of(text: &str) -> NoticeLevel {
        let line = GameLine::new(GameStream::Error, text);
        game_line_notice(&line).level
    }

    #[test]
    fn req_editor_080_lines_have_the_level_that_their_words_give() {
        assert_eq!(
            level_of("error[E0425]: cannot find value"),
            NoticeLevel::Error
        );
        assert_eq!(
            level_of("[2026-12-13T10:00:00Z ERROR vibe] no scene"),
            NoticeLevel::Error
        );
        assert_eq!(level_of("warning: unused variable"), NoticeLevel::Warn);
        assert_eq!(
            level_of("[2026-12-13T10:00:00Z WARN vibe] slow"),
            NoticeLevel::Warn
        );
        assert_eq!(level_of("   Compiling vibe-demo v0.1.0"), NoticeLevel::Info);
        let line = GameLine::new(GameStream::Output, "hello");
        assert_eq!(game_line_notice(&line).message, "game: hello");
    }

    #[test]
    fn req_editor_089_a_diagnostic_has_the_level_of_its_header() {
        let warning = "warning: unused variable: `x`\n  |\n2 | let ERROR = 1;\n  = note: on";
        assert_eq!(level_of(warning), NoticeLevel::Warn);
        let error = "error[E0425]: cannot find value\n  --> src/main.rs:1:1";
        assert_eq!(level_of(error), NoticeLevel::Error);
        let panic = "thread 'main' panicked at src/main.rs:1:1:\nno scene";
        assert_eq!(level_of(panic), NoticeLevel::Error);
        let notice = error_entry_notice(error.to_owned());
        assert_eq!(notice.message, format!("game: {error}"));
    }
}
