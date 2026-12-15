//! What the log says when shaders that were read again do not compile, or were made again.
//!
//! The error is found with naga, the compiler of the shaders that `wgpu` uses, in the whole
//! text of each module that the attempt made, and its place in that text is found in the
//! file that it came from: a module is files put one after the other.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use wgpu::naga;

use super::live::{Attempt, Folder};

/// What the pass draws with, after its shaders did not compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fallback {
    /// The copies of the shaders in the program: the pass was made for the first time.
    Program,
    /// What it had before the file changed.
    Kept,
}

/// A place in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Place {
    pub path: &'static str,
    /// 1-based.
    pub line: usize,
    /// 1-based, in bytes.
    pub column: usize,
    /// The text of the line.
    pub code: String,
}

/// The error of the compiler in a whole text: where it begins, in bytes, and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Diagnostic {
    pub offset: Option<usize>,
    pub message: String,
}

/// Says in the log that `what` could not be made from the changed files, and with what it
/// draws instead. The same error, for the same changes, is said once, although each pass that
/// reads the file finds it.
pub(super) fn failed(
    folder: &Folder,
    what: &str,
    error: &wgpu::Error,
    attempt: &Attempt,
    fallback: Fallback,
) {
    let found = attempt.modules.iter().find_map(|(label, source)| {
        let diagnostic = diagnose(source)?;
        let place = diagnostic
            .offset
            .and_then(|offset| locate(source, offset, &attempt.read));
        Some((label, diagnostic, place))
    });
    let reason = match &found {
        Some((_, diagnostic, Some(place))) => format!(
            "{}:{}:{}: {}\n    {}",
            folder.path().join(place.path).display(),
            place.line,
            place.column,
            diagnostic.message,
            place.code.trim_end()
        ),
        Some((label, diagnostic, None)) => format!("the shader '{label}': {}", diagnostic.message),
        None => error.to_string().trim().to_owned(),
    };
    static LAST: Mutex<Option<(u64, String)>> = Mutex::new(None);
    let said = (folder.changes(), reason.clone());
    let mut last = LAST.lock().expect("shader report lock poisoned");
    if last.as_ref() == Some(&said) {
        return;
    }
    *last = Some(said);
    let instead = match fallback {
        Fallback::Program => "draws with the shaders in the program",
        Fallback::Kept => "keeps the shaders that it had",
    };
    log::error!(
        "Shader error: {reason}\nThe pass '{what}' {instead} until the shader file changes again"
    );
}

/// Says in the log that `what` was made again from the changed files in `took`.
pub(super) fn made_again(what: &str, took: Duration, saved: Option<SystemTime>) {
    let since = saved.and_then(|saved| saved.elapsed().ok());
    let since = since.map_or_else(String::new, |since| {
        format!(", {} ms after the file was saved", since.as_millis())
    });
    log::info!(
        "The pass '{what}' was made again from the changed shaders in {:.1} ms{since}",
        took.as_secs_f64() * 1000.0
    );
}

/// The first error that naga finds in the shader `source`: in its text, or in what it says.
pub(super) fn diagnose(source: &str) -> Option<Diagnostic> {
    let module = match naga::front::wgsl::parse_str(source) {
        Ok(module) => module,
        Err(error) => {
            let mut message = error.message().to_owned();
            let label = error.labels().next().map(|(_, label)| label.to_owned());
            if let Some(label) = label.filter(|l| !l.is_empty() && !message.contains(l)) {
                message = format!("{message} ({label})");
            }
            let offset = error.location(source).map(|at| at.offset as usize);
            return Some(Diagnostic { offset, message });
        }
    };
    let flags = naga::valid::ValidationFlags::all();
    let mut validator = naga::valid::Validator::new(flags, naga::valid::Capabilities::all());
    let error = validator.validate(&module).err()?;
    let offset = error.location(source).map(|at| at.offset as usize);
    let mut message = error.as_inner().to_string();
    let mut cause = std::error::Error::source(error.as_inner());
    while let Some(inner) = cause {
        message = format!("{message}: {inner}");
        cause = inner.source();
    }
    Some(Diagnostic { offset, message })
}

/// The file of `read` whose text holds the byte `offset` of `source`, and the place in it.
pub(super) fn locate(
    source: &str,
    offset: usize,
    read: &BTreeMap<&'static str, (u64, Arc<str>)>,
) -> Option<Place> {
    read.iter()
        .filter(|(_, (_, text))| !text.is_empty())
        .find_map(|(path, (_, text))| {
            let (start, _) = source
                .match_indices(&**text)
                .find(|(start, _)| (*start..start + text.len()).contains(&offset))?;
            let before = &text[..offset - start];
            let line_start = before.rfind('\n').map_or(0, |at| at + 1);
            let code = text[line_start..].lines().next().unwrap_or_default();
            Some(Place {
                path,
                line: before.matches('\n').count() + 1,
                column: offset - start - line_start + 1,
                code: code.to_owned(),
            })
        })
}
