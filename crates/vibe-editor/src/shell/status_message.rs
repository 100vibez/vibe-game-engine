//! What the left of the status bar says (REQ-EDITOR-156): the last message of the Console
//! that is not a line of the program of a task that runs, in one line, with no absolute
//! path: paths in the project are shown from its folder, others with an ellipsis in their
//! middle.

use crate::session::Notice;

/// The characters that end a path in a message.
const PATH_END: &[char] = &[')', '(', '"', '\'', '`', ',', ';'];

/// The characters after which a path may start.
const PATH_START_AFTER: &[char] = &[' ', '(', '"', '\'', '`', '='];

/// The ellipsis that stands for the folders left out.
const ELLIPSIS: &str = "…";

/// The last of `lines` that the status bar shows: while a task runs, not a line of its
/// program, whose progress the task shows already.
pub(super) fn pick<'a>(
    mut lines: impl DoubleEndedIterator<Item = &'a Notice>,
    task_runs: bool,
) -> Option<&'a Notice> {
    lines.rfind(|notice| !(task_runs && notice.is_program_output()))
}

/// The text of `message` for the status bar: its first line, runs of spaces made one, as a
/// program's aligned columns are, and its paths shortened. `project` is the folder of the
/// open project, as the messages write it.
pub(super) fn shown_text(message: &str, project: Option<&str>) -> String {
    let first = message.lines().next().unwrap_or_default();
    let mut text = first.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(root) = project.filter(|root| !root.is_empty()) {
        let root = root.trim_end_matches(['/', '\\']);
        text = text
            .replace(&format!("{root}/"), "")
            .replace(&format!("{root}\\"), "");
    }
    shorten_paths(&text)
}

/// `text` with every absolute path cut in its middle.
fn shorten_paths(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = path_start(rest) {
        shown.push_str(&rest[..start]);
        let path = &rest[start..];
        let end = path.find(|c: char| c.is_whitespace() || PATH_END.contains(&c));
        let end = end.unwrap_or(path.len());
        shown.push_str(&middle_ellipsis(&path[..end]));
        rest = &path[end..];
    }
    shown.push_str(rest);
    shown
}

/// Where the next absolute path of `text` starts: a `/`, or a drive such as `C:\`, at the
/// start of the text or after a space, a bracket or a quote. Only the start of a character
/// is looked at, so that a message with letters beyond ASCII, such as quotation marks, is
/// not cut inside one.
fn path_start(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    (0..bytes.len()).find(|&at| {
        if !text.is_char_boundary(at) {
            return false;
        }
        let starts = at == 0 || text[..at].ends_with(PATH_START_AFTER);
        let unix =
            bytes[at] == b'/' && bytes.get(at + 1).is_some_and(|b| b.is_ascii_alphanumeric());
        let drive = bytes[at].is_ascii_alphabetic() && text[at + 1..].starts_with(":\\");
        starts && (unix || drive)
    })
}

/// `path` with the folders between its first and its last two left out:
/// `/Users/…/crates/vibe-text`. A path of three parts or fewer stays as it is.
fn middle_ellipsis(path: &str) -> String {
    let separator = if path.contains('\\') { '\\' } else { '/' };
    let parts: Vec<&str> = path
        .split(separator)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() <= 3 {
        return path.to_owned();
    }
    let head = if path.starts_with(separator) {
        format!("{separator}{}", parts[0])
    } else {
        parts[0].to_owned()
    };
    let tail = parts[parts.len() - 2..].join(&separator.to_string());
    format!("{head}{separator}{ELLIPSIS}{separator}{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::NoticeLevel;

    fn notice(message: &str) -> Notice {
        Notice {
            level: NoticeLevel::Info,
            message: message.to_owned(),
        }
    }

    #[test]
    fn req_editor_156_a_message_with_letters_beyond_ascii_is_shown_whole() {
        let message = "See “Connect the game” in “Your first project” or /Users/me/a/b/c/d";
        let shown = shown_text(message, None);
        assert_eq!(
            shown,
            "See “Connect the game” in “Your first project” or /Users/…/c/d"
        );
    }

    #[test]
    fn req_editor_156_the_lines_of_a_running_task_are_not_shown() {
        let lines = [
            notice("Writing the component types: cargo"),
            notice("game:    Compiling naga v31.0.1"),
        ];
        let picked = pick(lines.iter(), true).expect("a message");
        assert_eq!(picked.message, "Writing the component types: cargo");
        let picked = pick(lines.iter(), false).expect("a message");
        assert!(
            picked.is_program_output(),
            "once no task runs, the game's lines show"
        );
        assert_eq!(pick([notice("game: a")].iter(), true), None);
    }

    #[test]
    fn req_editor_156_paths_are_shown_from_the_project_or_cut_in_their_middle() {
        let root = "/Users/me/Games/Demo";
        let opened =
            "Opened scene: Courtyard (/Users/me/Games/Demo/Content/Scenes/Courtyard.vscene)";
        assert_eq!(
            shown_text(opened, Some(root)),
            "Opened scene: Courtyard (Content/Scenes/Courtyard.vscene)"
        );
        let compiling =
            "game:    Compiling vibe-text v0.1.0 (/Users/me/src/engine/crates/vibe-text)";
        assert_eq!(
            shown_text(compiling, Some(root)),
            "game: Compiling vibe-text v0.1.0 (/Users/…/crates/vibe-text)"
        );
        let windows = r"Saved C:\Users\me\Documents\Games\level.vscene";
        assert_eq!(shown_text(windows, None), r"Saved C:\…\Games\level.vscene");
        assert_eq!(
            shown_text("Built into /tmp/Build", None),
            "Built into /tmp/Build"
        );
        assert_eq!(shown_text("a/b and 1/2 stay", None), "a/b and 1/2 stay");
        assert_eq!(shown_text("first line\nsecond", None), "first line");
    }
}
