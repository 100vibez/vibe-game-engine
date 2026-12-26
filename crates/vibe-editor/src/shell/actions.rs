//! The actions of the menu bar and the keyboard shortcuts.
//!
//! A menu item and its shortcut are the same [`Action`], so they are enabled by the same
//! rule and do the same thing.

use std::path::Path;
use std::time::Duration;

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::session::move_asset::is_asset;
use crate::session::{EditorSession, Notice, NoticeLevel};

use super::layout::LayoutPreset;
use super::undo_place::UndoPlace;
use super::{layout, EditorShell, Pane};

/// Something the user can ask for from a menu or with a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    NewProject,
    OpenProject,
    SaveProject,
    /// Build the project into its folder `Build`.
    Build,
    /// Run the game of the build.
    RunBuild,
    NewScene,
    /// A new scene without the sun, sky and camera that [`Action::NewScene`] gives it.
    NewEmptyScene,
    OpenScene,
    SaveScene,
    SaveSceneAs,
    CloseScene,
    Exit,
    Undo,
    Redo,
    /// Take back every change of the scene made during the last Play (REQ-EDITOR-262).
    UndoPlayChanges,
    Copy,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    /// Show the Project Settings window.
    ProjectSettings,
    CreateEmpty,
    /// Enter play mode.
    Play,
    /// Pause while playing, resume while paused.
    PauseOrResume,
    /// Leave play mode.
    Stop,
    /// Spawn the scene of the game in the Viewport again (REQ-EDITOR-268).
    RestartScene,
    /// Show the pane if it is hidden, and hide it if it is shown.
    TogglePane(Pane),
    ResetLayout,
    /// Arrange the panes as the preset says.
    SetLayout(LayoutPreset),
    About,
    /// Turn autosave on when it is off, and off when it is on.
    ToggleAutosave,
    /// Let autosave wait this many minutes between two rounds.
    SetAutosaveMinutes(u32),
}

const COMMAND_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const COMMAND_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);

/// Every shortcut and its action. A shortcut with Shift or Alt comes before the same key
/// without it, because egui lets a shortcut match when more modifiers are held. Quit's key
/// is macOS's ([`Action::is_of_this_system`]).
const SHORTCUTS: [(Modifiers, Key, Action); 23] = [
    (COMMAND_ALT, Key::S, Action::SaveProject),
    (COMMAND_SHIFT, Key::N, Action::NewProject),
    (COMMAND_SHIFT, Key::O, Action::OpenProject),
    (COMMAND_SHIFT, Key::S, Action::SaveSceneAs),
    (COMMAND_SHIFT, Key::Z, Action::Redo),
    (Modifiers::COMMAND, Key::N, Action::NewScene),
    (Modifiers::COMMAND, Key::O, Action::OpenScene),
    (Modifiers::COMMAND, Key::S, Action::SaveScene),
    (Modifiers::COMMAND, Key::W, Action::CloseScene),
    (Modifiers::COMMAND, Key::Q, Action::Exit),
    (Modifiers::COMMAND, Key::Z, Action::Undo),
    (Modifiers::COMMAND, Key::Y, Action::Redo),
    (Modifiers::COMMAND, Key::C, Action::Copy),
    (Modifiers::COMMAND, Key::V, Action::Paste),
    (Modifiers::COMMAND, Key::D, Action::Duplicate),
    (Modifiers::COMMAND, Key::A, Action::SelectAll),
    (COMMAND_SHIFT, Key::F5, Action::RestartScene),
    (Modifiers::SHIFT, Key::F5, Action::Stop),
    (Modifiers::NONE, Key::F5, Action::Play),
    (Modifiers::NONE, Key::F6, Action::PauseOrResume),
    (Modifiers::NONE, Key::Delete, Action::Delete),
    (Modifiers::NONE, Key::Backspace, Action::Delete),
    (
        Modifiers::NONE,
        Key::Backtick,
        Action::TogglePane(Pane::Console),
    ),
];

impl Action {
    /// The shortcut shown next to the action in its menu: the first one in the list.
    pub(super) fn shortcut(self) -> Option<KeyboardShortcut> {
        let shown = match self {
            Action::Redo => Some((Modifiers::COMMAND, Key::Y)),
            _ => None,
        };
        shown
            .or_else(|| {
                let mut all = SHORTCUTS.iter().filter(|(_, _, action)| *action == self);
                all.next().map(|&(modifiers, key, _)| (modifiers, key))
            })
            .map(|(modifiers, key)| KeyboardShortcut::new(modifiers, key))
    }

    /// Whether the shortcut of the action is used on the system of `ctx`: Cmd+Q quits on
    /// macOS only; elsewhere the system closes the window with a key of its own
    /// (REQ-EDITOR-255).
    pub(super) fn is_of_this_system(self, ctx: &egui::Context) -> bool {
        self != Action::Exit || is_mac(ctx)
    }

    /// The name of the item that closes the editor: the system's (REQ-EDITOR-255).
    pub(super) fn exit_label(ctx: &egui::Context) -> &'static str {
        if is_mac(ctx) {
            "Quit Vibe Editor"
        } else {
            "Exit"
        }
    }

    /// Whether the shortcut of the action also works while the user types in a text field.
    /// The others would take keys that the text field needs.
    fn works_while_typing(self) -> bool {
        matches!(
            self,
            Action::NewProject
                | Action::OpenProject
                | Action::SaveProject
                | Action::Exit
                | Action::NewScene
                | Action::OpenScene
                | Action::SaveScene
                | Action::SaveSceneAs
                | Action::CloseScene
        )
    }
}

impl EditorShell {
    /// Whether `action` can be carried out now. A menu item that cannot is shown disabled,
    /// and its shortcut does nothing.
    pub(super) fn is_enabled(&self, action: Action) -> bool {
        let session = &self.session;
        let has_scene = session.active_document().is_some();
        let has_selection = !session.selection().is_empty();
        // In play mode the active scene stays; the scene can be changed while the game plays
        // in the Viewport (REQ-EDITOR-261).
        let editing = session.play_state().is_editing();
        let editable = session.scene_editable();
        match action {
            // A program of the game belongs to the project that is open.
            Action::NewProject | Action::OpenProject => editing && !session.game_running(),
            Action::NewScene | Action::NewEmptyScene | Action::OpenScene => editing,
            Action::SaveProject | Action::ProjectSettings => session.project.is_some(),
            Action::Build => {
                let named = session.project.as_ref();
                let named = named.is_some_and(|p| p.descriptor.game.is_some());
                named && editing && !session.game_running()
            }
            Action::RunBuild => session.has_build() && editing && !session.game_running(),
            Action::SaveScene | Action::SaveSceneAs | Action::SelectAll => has_scene,
            Action::CloseScene => has_scene && editing,
            Action::CreateEmpty => has_scene && editable,
            Action::Play => has_scene && editing && !session.game_running(),
            Action::PauseOrResume => !editing && !session.game_running(),
            Action::Stop => !editing || session.game_running(),
            Action::RestartScene => session.can_restart_scene(),
            Action::Undo => self.has_step(false),
            Action::Redo => self.has_step(true),
            Action::UndoPlayChanges => session.can_undo_play_changes(),
            Action::Copy => has_selection,
            Action::Duplicate => self.selected_asset().is_some() || (has_selection && editable),
            Action::Delete => {
                let has_asset = crate::trash::IS_SUPPORTED && self.selected_asset().is_some();
                has_asset || (has_selection && editable)
            }
            Action::Paste => has_scene && editable && !session.clipboard().is_empty(),
            Action::Exit
            | Action::TogglePane(_)
            | Action::ResetLayout
            | Action::SetLayout(_)
            | Action::About
            | Action::ToggleAutosave
            | Action::SetAutosaveMinutes(_) => true,
        }
    }

    /// Carries out `action` if it is enabled.
    pub(super) fn perform(&mut self, ctx: &egui::Context, action: Action) {
        if !self.is_enabled(action) {
            return;
        }
        match action {
            Action::NewProject => self.show_create_project(),
            Action::OpenProject => self.show_project_browser(),
            Action::SaveProject => self.save_project(),
            Action::Build => {
                self.session.build_project();
            }
            Action::RunBuild => {
                self.session.run_build();
            }
            Action::NewScene => self.session.new_daylight_scene(),
            Action::NewEmptyScene => self.session.new_scene(),
            Action::OpenScene => self.open_scene_file(),
            Action::SaveScene => self.save_active_scene(),
            Action::SaveSceneAs => self.save_active_scene_as(),
            Action::CloseScene => self.close_active_scene(),
            Action::Exit => self.request_exit(),
            _ => self.perform_edit(ctx, action),
        }
    }

    /// The asset that is selected. No entity is then: selecting one clears the other.
    fn selected_asset(&self) -> Option<&Path> {
        let selected = self.session.selected_asset_path.as_deref();
        selected.filter(|file| is_asset(file))
    }

    /// Duplicates the asset that is selected (REQ-EDITOR-301), or the entities.
    fn duplicate(&mut self) {
        match self.selected_asset().map(Path::to_owned) {
            Some(file) => {
                self.undo_place = UndoPlace::Files;
                self.session.duplicate_asset(&file);
            }
            None => {
                self.undo_place = UndoPlace::Scene;
                self.session.duplicate_selected();
            }
        }
    }

    /// Asks whether to delete the asset that is selected (REQ-EDITOR-302), or deletes the
    /// entities.
    fn delete(&mut self) {
        match self.selected_asset().map(Path::to_owned) {
            Some(file) => {
                self.undo_place = UndoPlace::Files;
                self.ask_delete(&file);
            }
            None => {
                self.undo_place = UndoPlace::Scene;
                self.session.delete_selected();
            }
        }
    }

    /// The actions of the Edit, Entity, Window and Help menus.
    fn perform_edit(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Undo => self.take_step(false),
            Action::Redo => self.take_step(true),
            Action::UndoPlayChanges => {
                self.undo_place = UndoPlace::Scene;
                self.session.undo_play_changes();
            }
            Action::Copy => copy_entities(&mut self.session, ctx),
            Action::Paste => {
                self.undo_place = UndoPlace::Scene;
                self.session.paste();
            }
            Action::Duplicate => self.duplicate(),
            Action::Delete => self.delete(),
            Action::SelectAll => {
                self.session.select_all();
            }
            Action::CreateEmpty => {
                self.undo_place = UndoPlace::Scene;
                self.session.create_entity("Empty");
            }
            Action::ToggleAutosave => {
                let on = !self.session.is_autosave_on();
                self.session.set_autosave(on);
            }
            Action::SetAutosaveMinutes(minutes) => {
                let interval = Duration::from_secs(u64::from(minutes) * 60);
                self.session.set_autosave_interval(interval);
            }
            Action::TogglePane(pane) => layout::toggle_pane(&mut self.tree, pane),
            Action::ResetLayout => self.reset_layout(),
            Action::SetLayout(preset) => self.tree = preset.tree(),
            Action::About => self.about(),
            Action::ProjectSettings => self.show_project_settings(),
            _ => self.perform_play(ctx, action),
        }
    }

    /// The play controls, as the buttons of the viewport's toolbar. Play gives the session
    /// the shortcut of Stop as the interface writes it, for its warning (REQ-EDITOR-277).
    fn perform_play(&mut self, ctx: &egui::Context, action: Action) {
        let session = &mut self.session;
        match action {
            Action::Play => {
                if let Some(stop) = Action::Stop.shortcut() {
                    session.set_stop_shortcut(ctx.format_shortcut(&stop));
                }
                session.play();
            }
            Action::PauseOrResume if session.play_state().is_paused() => {
                session.resume();
            }
            Action::PauseOrResume => {
                session.pause();
            }
            Action::Stop => {
                session.stop();
            }
            Action::RestartScene => {
                session.restart_scene();
            }
            _ => {}
        }
    }

    /// Help > About: writes the name and the version of the editor to the Console and
    /// shows the Console.
    fn about(&mut self) {
        let message = format!("Vibe Editor {}", env!("CARGO_PKG_VERSION"));
        let level = NoticeLevel::Info;
        self.console.extend([Notice { level, message }]);
        if !layout::is_pane_shown(&self.tree, Pane::Console) {
            layout::toggle_pane(&mut self.tree, Pane::Console);
        }
    }

    fn close_active_scene(&mut self) {
        let active = self.session.scenes.active_scene();
        if let Some(tab_id) = active.map(crate::scene::OpenScene::tab_id) {
            self.request_close_scene(tab_id);
        }
    }

    /// Carries out the actions whose shortcut was pressed in this frame.
    ///
    /// No shortcut works while a dialog is open. While the user types in a text field, only
    /// the shortcuts of the scene file actions work. Copy and Paste also arrive as the
    /// clipboard events that the window makes of Ctrl+C and Ctrl+V.
    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialogs.is_open() {
            return;
        }
        let typing = ctx.text_edit_focused();
        let mac = is_mac(ctx);
        let pressed = ctx.input_mut(|input| pressed_actions(input, typing, mac));
        for action in pressed {
            let play = [
                Action::Play,
                Action::Stop,
                Action::PauseOrResume,
                Action::RestartScene,
            ];
            if play.contains(&action) {
                // Which input played or stopped the game, for the log.
                log::info!("{action:?}: its shortcut was pressed");
            }
            self.perform(ctx, action);
        }
    }
}

/// The actions whose shortcut is in `input`, which are taken out of it, and those of its
/// clipboard events. While the user is `typing`, only the actions that work then.
fn pressed_actions(input: &mut egui::InputState, typing: bool, mac: bool) -> Vec<Action> {
    let mut pressed = Vec::new();
    for (modifiers, key, action) in SHORTCUTS {
        let elsewhere = action == Action::Exit && !mac;
        if elsewhere || (typing && !action.works_while_typing()) {
            continue;
        }
        if input.consume_shortcut(&KeyboardShortcut::new(modifiers, key)) {
            pressed.push(action);
        }
    }
    if !typing {
        pressed.extend(input.events.iter().filter_map(clipboard_action));
    }
    pressed
}

/// Whether the editor runs on macOS, as egui is told.
fn is_mac(ctx: &egui::Context) -> bool {
    ctx.os() == egui::os::OperatingSystem::Mac
}

/// The action of a clipboard event of the window.
fn clipboard_action(event: &egui::Event) -> Option<Action> {
    match event {
        egui::Event::Copy => Some(Action::Copy),
        egui::Event::Paste(_) => Some(Action::Paste),
        _ => None,
    }
}

/// Copies the selected entities, and puts their names on the system clipboard: the window
/// passes on a Paste only when the system clipboard holds something. Copy of the Edit menu,
/// of its shortcut and of the context menus all come here.
pub(super) fn copy_entities(session: &mut EditorSession, ctx: &egui::Context) {
    if session.copy_selected() == 0 {
        return;
    }
    let names: Vec<&str> = session
        .clipboard()
        .iter()
        .map(|entity| entity.name.as_str())
        .collect();
    ctx.copy_text(names.join("\n"));
}
