//! Renaming and moving a file of the Assets pane (REQ-EDITOR-276): the dialog that asks for the
//! new name, and the one that lists what names the file by its path before it moves.

use std::path::{Path, PathBuf};

use egui::RichText;

use crate::session::move_asset::names::check_file_name;
use crate::session::move_asset::{MovePlan, PathUser, UserPlace};
use crate::shell::assets::MoveRequest;
use crate::shell::theme::{self, tokens, ButtonKind};
use crate::shell::{icons, EditorShell};

const RENAME: &str = "Rename";
const MOVE: &str = "Move";
const CANCEL: &str = "Cancel";
/// The height of the list, in points: a longer one scrolls.
const LIST_HEIGHT: f32 = 168.0;

/// The dialog that is open.
pub(super) enum MoveDialog {
    /// Asks for the new name of a file.
    Name(NameDialog),
    /// Asks whether to move, since something names the file by its path.
    Users {
        plan: MovePlan,
        /// Rename or Move, as the person asked.
        verb: &'static str,
    },
}

/// What is typed as the new name.
pub(super) struct NameDialog {
    file: PathBuf,
    /// The name without its ending, which stays.
    stem: String,
    ending: String,
    /// Why the file cannot have the name that was asked for last.
    refused: Option<String>,
    had_focus: bool,
}

impl NameDialog {
    fn new(file: PathBuf) -> Self {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let (stem, ending) = match name.rsplit_once('.') {
            Some((stem, ending)) => (stem.to_owned(), format!(".{ending}")),
            None => (name.into_owned(), String::new()),
        };
        Self {
            file,
            stem,
            ending,
            refused: None,
            had_focus: false,
        }
    }

    fn name(&self) -> String {
        format!("{}{}", self.stem, self.ending)
    }

    /// Why the name cannot be, as far as the name alone says it. Nothing typed is no mistake yet.
    fn problem(&self) -> Option<String> {
        if self.stem.is_empty() {
            return None;
        }
        let old = self.file.file_name().unwrap_or_default().to_string_lossy();
        let broken = check_file_name(&old, &self.name()).err();
        broken.map(|error| error.to_string())
    }
}

/// What the person chose.
enum Answer {
    Rename,
    Move,
    Cancel,
}

fn show(ctx: &egui::Context, dialog: &mut MoveDialog) -> Option<Answer> {
    let mut answer = None;
    let modal = egui::Modal::new(egui::Id::unique("move_asset"))
        .frame(theme::dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_6;
            answer = match dialog {
                MoveDialog::Name(name) => ask_name(ui, name),
                MoveDialog::Users { plan, verb } => ask_users(ui, plan, verb),
            };
        });
    if answer.is_none() && modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    answer
}

fn ask_name(ui: &mut egui::Ui, dialog: &mut NameDialog) -> Option<Answer> {
    let old = dialog.file.file_name().unwrap_or_default();
    let title = format!("Rename {}", old.to_string_lossy());
    theme::dialog_title(ui, icons::FILE, tokens::TEXT_SECONDARY, &title);
    ui.add_space(tokens::SPACE_2);
    let id = egui::Id::unique("move_asset_name");
    let response = ui.horizontal(|ui| {
        let ending = RichText::new(&dialog.ending).color(tokens::TEXT_SECONDARY);
        let ending = egui::Label::new(ending).selectable(false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(ending);
            theme::TextField::new(&mut dialog.stem).id(id).show(ui)
        })
        .inner
    });
    let response = response.inner.accessible_name("New name");
    if !std::mem::replace(&mut dialog.had_focus, true) {
        response.request_focus();
        select_all(ui, id, dialog.stem.chars().count());
    }
    if response.changed() {
        dialog.refused = None;
    }
    let problem = dialog.problem();
    // Its line is there without a problem too, so that the buttons stay where they are.
    let shown = problem.as_ref().or(dialog.refused.as_ref());
    let words = shown.map_or(" ", String::as_str);
    ui.colored_label(tokens::STATE_ERROR, words);
    let right = [
        (RENAME, ButtonKind::Primary),
        (CANCEL, ButtonKind::Secondary),
    ];
    let clicked = theme::button_row(ui, &[], &right);
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if clicked == Some(CANCEL) {
        return Some(Answer::Cancel);
    }
    let is_asked = clicked == Some(RENAME) || entered;
    if entered {
        // The dialog can stay, with the reason.
        response.request_focus();
    }
    (is_asked && problem.is_none() && !dialog.stem.is_empty()).then_some(Answer::Rename)
}

/// Selects the whole name, so that typing replaces it.
fn select_all(ui: &egui::Ui, id: egui::Id, length: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let all = CCursorRange::two(CCursor::new(0), CCursor::new(length));
    state.cursor.set_char_range(Some(all));
    state.store(ui.ctx(), id);
}

fn ask_users(ui: &mut egui::Ui, plan: &MovePlan, verb: &'static str) -> Option<Answer> {
    let name = plan.from().file_name().unwrap_or_default();
    let title = format!("{verb} {}?", name.to_string_lossy());
    theme::dialog_title(ui, icons::WARNING, tokens::STATE_WARNING, &title);
    ui.add_space(tokens::SPACE_2);
    let is_unread = |user: &PathUser| matches!(user.place, UserPlace::Unreadable(_));
    ui.label(if plan.by_path().iter().all(is_unread) {
        "These cannot be read. They may name it by its path:"
    } else {
        "These name it by its path and will not find it afterwards:"
    });
    egui::Frame::new()
        .fill(tokens::BG_INPUT)
        .corner_radius(tokens::RADIUS_FIELD)
        .inner_margin(tokens::SPACE_8)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(LIST_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for user in plan.by_path() {
                        user_row(ui, user);
                    }
                });
        });
    let is_scene = |user: &PathUser| matches!(user.place, UserPlace::Entity(_));
    if plan.by_path().iter().any(is_scene) {
        let hint = "Open and save a scene first, and it names the file by its identity.";
        ui.label(RichText::new(hint).color(tokens::TEXT_SECONDARY));
    }
    let right = [(verb, ButtonKind::Primary), (CANCEL, ButtonKind::Secondary)];
    match theme::button_row(ui, &[], &right) {
        Some(CANCEL) => Some(Answer::Cancel),
        Some(_) => Some(Answer::Move),
        None => None,
    }
}

/// One line of the list: the file, and where in it.
fn user_row(ui: &mut egui::Ui, user: &PathUser) {
    let file = user.file.file_name().unwrap_or_default().to_string_lossy();
    let place = match &user.place {
        UserPlace::Entity(name) => format!("entity {name}"),
        UserPlace::Line(line) => format!("line {line}"),
        UserPlace::OtherField => "a field that is not known as an asset".to_owned(),
        UserPlace::Unreadable(_) => "cannot be read, and may name it".to_owned(),
    };
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
        ui.label(file);
        let place = RichText::new(place).color(tokens::TEXT_SECONDARY);
        ui.add(egui::Label::new(place).truncate());
    });
    let mut tip = user.file.display().to_string();
    if let UserPlace::Unreadable(reason) = &user.place {
        tip = format!("{tip}\n{reason}");
    }
    row.response.on_hover_text(tip);
}

impl EditorShell {
    /// Starts what was asked for in the Assets pane.
    pub(in crate::shell) fn take_move_request(&mut self) {
        match self.assets.take_move_request() {
            Some(MoveRequest::Rename(file)) => {
                if let Err(reason) = self.session.can_move_assets() {
                    self.session.tell_refused_move(&file, &reason);
                    return;
                }
                self.dialogs.moving = Some(MoveDialog::Name(NameDialog::new(file)));
            }
            Some(MoveRequest::Into(file, folder)) => {
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                if let Err(reason) = self.plan_and_move(&file, &folder, &name, MOVE) {
                    self.session.tell_refused_move(&file, &reason);
                }
            }
            None => {}
        }
    }

    /// Moves `file`, or asks first when something names it by its path. `Err` has the reason
    /// why it cannot move.
    fn plan_and_move(
        &mut self,
        file: &Path,
        folder: &Path,
        name: &str,
        verb: &'static str,
    ) -> Result<(), String> {
        let plan = self.session.plan_move(file, folder, name)?;
        self.dialogs.moving = None;
        match plan {
            Some(plan) if plan.by_path().is_empty() => self.carry_out_move(&plan),
            Some(plan) => self.dialogs.moving = Some(MoveDialog::Users { plan, verb }),
            None => {}
        }
        Ok(())
    }

    fn carry_out_move(&mut self, plan: &MovePlan) {
        // The session says why when it does not move.
        let _ = self.session.move_asset(plan);
        self.assets.read_again();
    }

    /// Draws the dialog of a move and carries out what the person chose.
    pub(super) fn move_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dialogs.moving else {
            return;
        };
        match (show(ctx, dialog), dialog) {
            (None, _) => {}
            (Some(Answer::Rename), MoveDialog::Name(name)) => {
                let (file, new) = (name.file.clone(), name.name());
                let folder = file.parent().unwrap_or(&file).to_owned();
                let refused = self.plan_and_move(&file, &folder, &new, RENAME).err();
                if let Some(MoveDialog::Name(name)) = &mut self.dialogs.moving {
                    name.refused = refused;
                }
            }
            (Some(Answer::Move), MoveDialog::Users { plan, .. }) => {
                let plan = plan.clone();
                self.dialogs.moving = None;
                self.carry_out_move(&plan);
            }
            (Some(_), _) => self.dialogs.moving = None,
        }
    }
}
