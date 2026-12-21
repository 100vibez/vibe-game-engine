//! The menus of the top bar, and the menu of its Settings button.
//!
//! Every item is an [`Action`], apart from the recent scenes: it is enabled by
//! [`EditorShell::is_enabled`], shows its shortcut, and is carried out by
//! [`EditorShell::perform`].

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::session::UNDO_PLAY_CHANGES;

use super::actions::Action;
use super::layout::LayoutPreset;
use super::{layout, EditorShell, Pane};

/// How many recent scenes the File menu lists.
const RECENT_SCENES_SHOWN: usize = 10;
/// How many recent projects the File menu lists.
const RECENT_PROJECTS_SHOWN: usize = 10;

/// The intervals of autosave that the Edit menu offers, in minutes.
const AUTOSAVE_MINUTES: [u32; 4] = [1, 5, 10, 30];

impl EditorShell {
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let bar = egui::MenuBar::new().style(super::top_bar::menu_bar_style);
        bar.ui(ui, |ui| {
            ui.menu_button("File", |ui| self.file_menu(ui));
            ui.menu_button("Edit", |ui| {
                self.item(ui, Action::Undo, "Undo");
                self.item(ui, Action::Redo, "Redo");
                self.item(ui, Action::UndoPlayChanges, UNDO_PLAY_CHANGES);
                ui.separator();
                self.item(ui, Action::Copy, "Copy");
                self.item(ui, Action::Paste, "Paste");
                self.item(ui, Action::Duplicate, "Duplicate");
                self.item(ui, Action::Delete, "Delete");
                ui.separator();
                self.item(ui, Action::SelectAll, "Select All");
                ui.separator();
                self.item(ui, Action::ProjectSettings, "Project Settings...");
                ui.separator();
                self.autosave_item(ui);
                self.autosave_interval_menu(ui);
            });
            ui.menu_button("Entity", |ui| {
                self.item(ui, Action::CreateEmpty, "Create Empty");
            });
            ui.menu_button("Window", |ui| self.window_menu(ui));
            ui.menu_button("Help", |ui| {
                self.item(ui, Action::About, "About Vibe Editor");
            });
        });
    }

    /// The menu of the Settings button of the top bar: the settings of the editor
    /// (REQ-EDITOR-104).
    pub(super) fn settings_menu(&mut self, ui: &mut egui::Ui) {
        self.item(ui, Action::ProjectSettings, "Project Settings...");
        ui.separator();
        self.autosave_item(ui);
        self.autosave_interval_menu(ui);
        ui.separator();
        self.play_in_window_item(ui);
        self.keep_edits_item(ui);
        self.build_in_background_item(ui);
    }

    /// Settings > Keep Edits Made During Play: shown selected while Stop keeps the changes of
    /// the scene made while the game played in the Viewport (REQ-EDITOR-262).
    fn keep_edits_item(&mut self, ui: &mut egui::Ui) {
        let on = self.session.preferences.play.keep_edits;
        let item = ui.add(egui::Button::selectable(on, "Keep Edits Made During Play"));
        let item = item.on_hover_text(
            "Stop keeps the changes of the scene made while the game played in the Viewport; \
             Edit > Undo Changes Made During Play takes them back. Off, Stop puts the scene \
             back as it was before Play",
        );
        if item.clicked() {
            self.session.set_keep_play_edits(!on);
        }
    }

    /// Settings > Play in a Window: shown selected while Play shows the game in a window of
    /// its own, not in the Viewport (REQ-EDITOR-250).
    fn play_in_window_item(&mut self, ui: &mut egui::Ui) {
        let on = self.session.preferences.play.in_window;
        let item = ui.add(egui::Button::selectable(on, "Play in a Window"));
        let item = item.on_hover_text(
            "Show the game in a window of its own, not in the Viewport, for a game that needs \
             one, such as one in full screen",
        );
        if item.clicked() {
            self.session.set_play_in_window(!on);
        }
    }

    /// Settings > Build in the Background: shown selected while the editor builds the game
    /// a second after its sources change (REQ-EDITOR-260).
    fn build_in_background_item(&mut self, ui: &mut egui::Ui) {
        let on = self.session.builds_in_background();
        let item = ui.add(egui::Button::selectable(on, "Build in the Background"));
        let item = item.on_hover_text(
            "Build the game a second after its code changes, at a low priority, so that Play \
             finds it built",
        );
        if item.clicked() {
            self.session.set_build_in_background(!on);
        }
    }

    /// The File menu: projects, the build, scenes and Quit (REQ-EDITOR-255).
    fn file_menu(&mut self, ui: &mut egui::Ui) {
        self.item(ui, Action::NewProject, "New Project...");
        self.item(ui, Action::OpenProject, "Open Project...");
        self.recent_projects_menu(ui);
        self.item(ui, Action::SaveProject, "Save Project");
        ui.separator();
        self.item(ui, Action::Build, "Build");
        self.item(ui, Action::RunBuild, "Run Build");
        ui.separator();
        self.item(ui, Action::NewScene, "New Scene");
        self.item(ui, Action::NewEmptyScene, "New Empty Scene");
        self.item(ui, Action::OpenScene, "Open Scene...");
        self.recent_scenes_menu(ui);
        self.item(ui, Action::SaveScene, "Save Scene");
        self.item(ui, Action::SaveSceneAs, "Save Scene As...");
        self.item(ui, Action::CloseScene, "Close Scene");
        ui.separator();
        self.item(ui, Action::Exit, Action::exit_label(ui.ctx()));
    }

    /// The projects opened last, newest first, by name with the folder in the tooltip. A
    /// click opens the project as the project browser does; a project whose folder is gone
    /// is disabled.
    fn recent_projects_menu(&mut self, ui: &mut egui::Ui) {
        let recent: Vec<(String, PathBuf)> = self
            .session
            .recent_projects
            .projects()
            .iter()
            .take(RECENT_PROJECTS_SHOWN)
            .map(|project| (project.name.clone(), project.path.clone()))
            .collect();
        let enabled = !recent.is_empty() && self.is_enabled(Action::OpenProject);
        ui.add_enabled_ui(enabled, |ui| {
            ui.menu_button("Open Recent Project", |ui| {
                self.recent_project_items(ui, recent);
            });
        });
    }

    /// The scene files opened or saved last, newest first. An item shows the file name, and
    /// the whole path when the pointer is over it.
    fn recent_scenes_menu(&mut self, ui: &mut egui::Ui) {
        let recent: Vec<PathBuf> = self.session.preferences.recent_files.get_recent().to_vec();
        let enabled = !recent.is_empty() && self.is_enabled(Action::OpenScene);
        ui.add_enabled_ui(enabled, |ui| {
            ui.menu_button("Open Recent Scene", |ui| {
                self.recent_scene_items(ui, &recent);
            });
        });
    }

    /// One item for each of `recent`, a name and a folder. A click opens the project.
    fn recent_project_items(&mut self, ui: &mut egui::Ui, recent: Vec<(String, PathBuf)>) {
        // Every item is drawn: `filter` runs for all of them before the last is taken.
        let clicked = |(name, path): &(String, PathBuf)| recent_project_item(ui, name, path);
        if let Some((_, path)) = recent.into_iter().filter(clicked).last() {
            self.open_recent_project(path);
        }
    }

    /// One item for each of the first scenes of `recent`. A click opens the scene.
    fn recent_scene_items(&mut self, ui: &mut egui::Ui, recent: &[PathBuf]) {
        for path in recent.iter().take(RECENT_SCENES_SHOWN) {
            let name = path.file_name().unwrap_or(path.as_os_str());
            let item = ui.button(name.to_string_lossy());
            if item.on_hover_text(path.display().to_string()).clicked() {
                self.session.open_scene(path);
            }
        }
    }

    /// The Window menu: one item per pane, shown selected while the pane is shown, the
    /// layout presets and Reset Layout.
    fn window_menu(&mut self, ui: &mut egui::Ui) {
        for pane in Pane::ALL {
            let action = Action::TogglePane(pane);
            let shown = layout::is_pane_shown(&self.tree, pane);
            let mut item = egui::Button::selectable(shown, pane.title());
            if let Some(shortcut) = action.shortcut() {
                item = item.shortcut_text(ui.ctx().format_shortcut(&shortcut));
            }
            let name = format!("Show {}", pane.title());
            if ui.add(item).accessible_name(name).clicked() {
                self.perform(ui.ctx(), action);
            }
        }
        ui.separator();
        self.viewport_state
            .chooser
            .window_item(ui, self.session.play_state().is_editing());
        ui.menu_button("Layout", |ui| {
            // Every item is drawn: `filter` runs for all of them before the last is taken.
            let clicked = |preset: &LayoutPreset| ui.button(preset.label()).clicked();
            let chosen = LayoutPreset::ALL.into_iter().filter(clicked).last();
            if let Some(preset) = chosen {
                self.perform(ui.ctx(), Action::SetLayout(preset));
            }
        });
        self.item(ui, Action::ResetLayout, "Reset Layout");
    }

    /// Edit > Autosave: shown selected while autosave is on.
    fn autosave_item(&mut self, ui: &mut egui::Ui) {
        let item = egui::Button::selectable(self.session.is_autosave_on(), "Autosave");
        let item = ui.add(item).on_hover_text(
            "Keep a copy of each changed scene next to its file, to recover it after a crash",
        );
        if item.clicked() {
            self.perform(ui.ctx(), Action::ToggleAutosave);
        }
    }

    /// Edit > Autosave Every: the interval of autosave. The choice that equals the interval
    /// is shown selected; an interval from the preferences file that is none of them
    /// selects nothing.
    fn autosave_interval_menu(&mut self, ui: &mut egui::Ui) {
        let interval = self.session.autosave_interval();
        ui.menu_button("Autosave Every", |ui| {
            // Every item is drawn: `filter` runs for all of them before the last is taken.
            let clicked = |minutes: &u32| interval_item(ui, *minutes, interval).clicked();
            let chosen = AUTOSAVE_MINUTES.into_iter().filter(clicked).last();
            if let Some(minutes) = chosen {
                self.perform(ui.ctx(), Action::SetAutosaveMinutes(minutes));
            }
        });
    }

    /// One menu item: disabled when the action cannot be carried out, with its shortcut.
    fn item(&mut self, ui: &mut egui::Ui, action: Action, label: &str) {
        let mut button = egui::Button::new(label);
        let shortcut = action
            .shortcut()
            .filter(|_| action.is_of_this_system(ui.ctx()));
        if let Some(shortcut) = shortcut {
            button = button.shortcut_text(ui.ctx().format_shortcut(&shortcut));
        }
        let item = ui.add_enabled(self.is_enabled(action), button);
        // Without it the item is named by its label and its shortcut together.
        if item.accessible_name(label).clicked() {
            self.perform(ui.ctx(), action);
        }
    }
}

/// The item of the recent project `name` in `path`, disabled when its folder is gone.
/// Returns whether it was clicked.
fn recent_project_item(ui: &mut egui::Ui, name: &str, path: &Path) -> bool {
    let folder = path.display().to_string();
    let item = ui.add_enabled(path.is_dir(), egui::Button::new(name));
    let item = item
        .on_hover_text(&folder)
        .on_disabled_hover_text(format!("Missing: {folder}"));
    item.clicked()
}

/// The item of an autosave interval of `minutes`, shown selected when it equals `interval`.
fn interval_item(ui: &mut egui::Ui, minutes: u32, interval: Duration) -> egui::Response {
    let label = if minutes == 1 {
        "1 minute".to_string()
    } else {
        format!("{minutes} minutes")
    };
    let selected = interval.as_secs() == u64::from(minutes) * 60;
    ui.add(egui::Button::selectable(selected, label))
}
