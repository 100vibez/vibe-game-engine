//! Joins the lines of one diagnostic of the compiler, of Cargo or of a panic into one
//! entry of the Console (REQ-EDITOR-089).
//!
//! The compiler writes a diagnostic as a header and the lines that belong to it, and ends
//! it with a blank line:
//!
//! ```text
//! error[E0425]: cannot find value `speed` in this scope
//!   --> src/main.rs:42:9
//!    |
//! 42 |     let x = speed * 2.0;
//!    |             ^^^^^ not found in this scope
//!    = help: ...
//! ```
//!
//! A header starts with `error` or `warning`, followed by `[` or `:`; a panic of a game
//! starts with `thread '…' panicked at`. The lines that belong to it are the place
//! (`-->`, `:::`), the lines of code and their marks (` |`, `42 |`), the notes (`= note`),
//! the sub-diagnostics (`note:`, `help:`), and after a panic its message. Anything else,
//! such as a status line of Cargo, ends the diagnostic.

/// Gathers the lines of the error output of a program into entries: each diagnostic as
/// one entry of several lines, and every other line as an entry of its own.
#[derive(Debug, Default, Clone)]
pub struct DiagnosticJoiner {
    /// The lines of the diagnostic that is not yet complete.
    pending: Vec<String>,
    /// Whether the next line is the message of a panic.
    after_panic: bool,
}

impl DiagnosticJoiner {
    /// Reads the next line, and gives the entries that are complete: the lines of each
    /// joined with `\n`. A blank line that ends a diagnostic is not an entry.
    pub fn push(&mut self, line: &str) -> Vec<String> {
        let mut done = Vec::new();
        if !self.pending.is_empty() {
            if line.trim().is_empty() {
                done.extend(self.flush());
                return done;
            }
            if std::mem::take(&mut self.after_panic) || belongs_to_diagnostic(line) {
                self.pending.push(line.to_owned());
                return done;
            }
            done.extend(self.flush());
        }
        if starts_diagnostic(line) {
            self.pending.push(line.to_owned());
            self.after_panic = is_panic(line);
        } else {
            done.push(line.to_owned());
        }
        done
    }

    /// The diagnostic that is not yet complete, as an entry, when no more lines follow for
    /// now or the program ended.
    pub fn flush(&mut self) -> Option<String> {
        self.after_panic = false;
        if self.pending.is_empty() {
            return None;
        }
        Some(std::mem::take(&mut self.pending).join("\n"))
    }
}

/// Whether `line` is the header of a diagnostic of the compiler or of Cargo, or of a panic.
#[must_use]
pub fn starts_diagnostic(line: &str) -> bool {
    let header = |word: &str| {
        line.strip_prefix(word)
            .is_some_and(|rest| rest.starts_with('[') || rest.starts_with(':'))
    };
    header("error") || header("warning") || is_panic(line)
}

/// Whether `line` says that a thread panicked.
fn is_panic(line: &str) -> bool {
    line.starts_with("thread '") && line.contains("' panicked at ")
}

/// Whether `line` belongs to the diagnostic before it.
fn belongs_to_diagnostic(line: &str) -> bool {
    const SUB: [&str; 4] = ["note:", "help:", "note[", "suggestion:"];
    if SUB.iter().any(|sub| line.starts_with(sub)) {
        return true;
    }
    let text = line.trim_start();
    if ["-->", "|", "=", "...", ":::"]
        .iter()
        .any(|mark| text.starts_with(mark))
    {
        return true;
    }
    // A line of code: its number and a bar.
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    digits > 0 && text[digits..].trim_start().starts_with('|')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(lines: &[&str]) -> Vec<String> {
        let mut joiner = DiagnosticJoiner::default();
        let mut entries: Vec<String> = lines.iter().flat_map(|l| joiner.push(l)).collect();
        entries.extend(joiner.flush());
        entries
    }

    #[test]
    fn req_editor_089_an_error_and_its_lines_are_one_entry() {
        let got = entries(&[
            "   Compiling vibe-demo v0.1.0",
            "error[E0425]: cannot find value `speed` in this scope",
            "  --> demo/game/src/main.rs:11:18",
            "   |",
            "11 |     let x = speed * 2.0;",
            "   |             ^^^^^ not found in this scope",
            "",
            "error: could not compile `vibe-demo` (bin \"vibe-demo\") due to 1 previous error",
        ]);
        assert_eq!(got.len(), 3, "{got:#?}");
        assert_eq!(got[0], "   Compiling vibe-demo v0.1.0");
        assert!(got[1].starts_with("error[E0425]: cannot find value"));
        assert!(got[1].ends_with("^^^^^ not found in this scope"));
        assert_eq!(got[1].lines().count(), 5);
        assert!(got[2].starts_with("error: could not compile"));
    }

    #[test]
    fn req_editor_089_a_warning_keeps_its_notes_and_help() {
        let got = entries(&[
            "warning: unused variable: `x`",
            " --> src/main.rs:2:9",
            "  |",
            "2 |     let x = 5;",
            "  |         ^ help: if this is intentional, prefix it with an underscore",
            "  |",
            "  = note: `#[warn(unused_variables)]` on by default",
            "help: remove it",
            "",
            "warning: `game` (bin \"game\") generated 1 warning",
            "    Finished `dev` profile [unoptimized] target(s) in 1.2s",
        ]);
        assert_eq!(got.len(), 3, "{got:#?}");
        assert_eq!(got[0].lines().count(), 8);
        assert!(got[1].starts_with("warning: `game`"));
        assert!(got[2].trim_start().starts_with("Finished"));
    }

    #[test]
    fn req_editor_089_a_panic_keeps_its_message_and_note() {
        let got = entries(&[
            "thread 'main' panicked at src/main.rs:12:5:",
            "no scene named Yard",
            "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
            "[2026-12-14T10:00:00Z INFO  game] bye",
        ]);
        assert_eq!(got.len(), 2, "{got:#?}");
        assert_eq!(got[0].lines().count(), 3);
        assert!(got[1].contains("bye"));
    }

    #[test]
    fn req_editor_089_other_lines_stay_lines_of_their_own() {
        let got = entries(&["hello", "", "  | not after a diagnostic", "errors: 3"]);
        assert_eq!(
            got,
            ["hello", "", "  | not after a diagnostic", "errors: 3"]
        );
        assert!(starts_diagnostic("warning[E0001]: x"));
        assert!(!starts_diagnostic("warnings are off"));
        assert!(!starts_diagnostic("  error: indented"));
    }

    #[test]
    fn req_editor_089_a_header_after_a_header_starts_a_new_entry() {
        let got = entries(&["error: one", "error: two", "  --> b.rs:1:1"]);
        assert_eq!(got, ["error: one", "error: two\n  --> b.rs:1:1"]);
    }
}
