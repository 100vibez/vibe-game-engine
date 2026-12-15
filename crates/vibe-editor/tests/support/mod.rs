//! What the tests of the dialogs share: a file picker with prepared answers, and helpers
//! that drive the shell as a user does.

// The test modules that use this one use some of the helpers, none uses all.
#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub mod demo;
pub mod gpu_driver;
pub mod painter;
pub mod viewport;

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use tempfile::TempDir;
use vibe_editor::project::ProjectState;
use vibe_editor::session::EditorSession;
use vibe_editor::shell::{install_theme, EditorShell, FileRequest};

pub type Shell = Harness<'static, EditorShell>;

/// A file picker that answers with prepared paths and records the requests.
#[derive(Clone, Default)]
pub struct Picker {
    answers: Rc<RefCell<VecDeque<Option<PathBuf>>>>,
    requests: Rc<RefCell<Vec<FileRequest>>>,
}

impl Picker {
    /// Installs a picker in `shell` and returns it. A request with no prepared answer fails
    /// the test.
    pub fn install(shell: &mut EditorShell) -> Self {
        let picker = Self::default();
        let inner = picker.clone();
        shell.set_file_picker(Box::new(move |request: &FileRequest| {
            inner.requests.borrow_mut().push(request.clone());
            inner
                .answers
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| panic!("unexpected file dialog: {request:?}"))
        }));
        picker
    }

    /// The answer to the next request: a path, or `None` for Cancel.
    pub fn answer(&self, path: Option<&Path>) {
        self.answers
            .borrow_mut()
            .push_back(path.map(Path::to_path_buf));
    }

    pub fn requests(&self) -> Vec<FileRequest> {
        self.requests.borrow().clone()
    }
}

/// A session whose preferences live in `dir/config`.
pub fn session(dir: &TempDir) -> EditorSession {
    EditorSession::with_preferences_path(dir.path().join("config").join("preferences.json"))
}

/// Creates a project named `name` in `dir/<folder>` and returns its folder.
pub fn project(dir: &TempDir, folder: &str, name: &str) -> PathBuf {
    let root = dir.path().join(folder);
    ProjectState::create(&root, name).expect("project is created");
    root
}

/// How many frames `Harness::run` may draw before the interface must have settled: enough for
/// a toast that appears during a run to be measured and slide in while those above it move up
/// (REQ-EDITOR-152), while an interface that never stops repainting still fails.
const MAX_STEPS: u64 = 12;

pub fn harness_of(shell: EditorShell) -> Shell {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 720.0))
        .with_max_steps(MAX_STEPS)
        .with_context_setup(install_theme)
        .build_ui_state(|ui, shell: &mut EditorShell| shell.ui(ui), shell);
    harness.run();
    harness
}

/// A shell for `session` with a [`Picker`].
pub fn shell_with_picker(session: EditorSession) -> (Shell, Picker) {
    let mut shell = EditorShell::new(session);
    let picker = Picker::install(&mut shell);
    (harness_of(shell), picker)
}

/// Opens a menu of the menu bar and clicks one of its items.
pub fn click_menu(harness: &mut Shell, menu: &str, item: &str) {
    harness.get_by_label(menu).click();
    harness.run();
    harness.get_by_label(item).click();
    harness.run();
}

/// Clicks `item` of `menu` and draws one frame, in which the click is acted on. The next
/// frame of the editor would already look at a program that the item started, and a fast
/// program may have ended by then; a test that asks whether the program runs asks here.
pub fn click_menu_once(harness: &mut Shell, menu: &str, item: &str) {
    harness.get_by_label(menu).click();
    harness.run();
    harness.get_by_label(item).click();
    harness.step();
}

pub fn click(harness: &mut Shell, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

pub fn is_disabled(harness: &Shell, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

/// Whether the item `label` is selected, such as a page of the project browser or a row.
pub fn is_selected(harness: &Shell, label: &str) -> bool {
    let toggled = harness.get_by_label(label).accesskit_node().toggled();
    toggled == Some(egui::accesskit::Toggled::True)
}

pub fn project_name(harness: &Shell) -> Option<String> {
    let project = harness.state().session.project.as_ref();
    project.map(|project| project.name().to_string())
}

pub fn console_has(harness: &mut Shell, text: &str) -> bool {
    harness.get_by_label("Console").click();
    harness.run();
    harness.query_by_label_contains(text).is_some()
}

/// The text that the last frame put on the system clipboard, if any.
pub fn copied_text(harness: &Shell) -> Option<String> {
    let commands = &harness.output().platform_output.commands;
    commands.iter().find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}
